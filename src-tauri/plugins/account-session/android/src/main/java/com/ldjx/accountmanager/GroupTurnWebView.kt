package com.ldjx.accountmanager

import android.app.Activity
import android.content.MutableContextWrapper
import android.graphics.Bitmap
import android.os.Handler
import android.os.Looper
import android.view.View
import android.view.ViewGroup
import android.webkit.RenderProcessGoneDetail
import android.webkit.WebResourceRequest
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.webkit.ProxyConfig
import androidx.webkit.ProxyController
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature
import java.util.concurrent.atomic.AtomicBoolean

/**
 * Headless member WebViews for group-chat turns on Android.
 *
 * DESIGN (why this file exists)
 * ------------------------------
 * On desktop, a group turn drives a hidden Tauri WebView per member
 * (`execute_webview_member_turn`): navigate to the member's thread, inject the
 * group's send script, poll the page until the reply is done. On Android there
 * is no Tauri WebView per member: sessions live in `AccountWebActivity`, a
 * single visible Activity, and the plugin exposes no JS-evaluation bridge.
 * This object is that bridge.
 *
 * How a turn uses it (driven from Rust, `execute_mobile_webview_member_turn`):
 *   1. `ensure` — reuse a parked WebView for the member's profile
 *      (`RecentAccountPages.take`, same cache the visible session uses) or
 *      create a fresh one bound to the profile via
 *      `WebViewCompat.setProfile(view, uuid)` (same construction as
 *      `AccountWebActivity.bindSessionSpec`). The view is attached 1x1 px and
 *      INVISIBLE to the current activity's decor view: an attached WebView
 *      keeps its JS timers running, a detached one may be throttled. The
 *      member's proxy (if any) is applied via `ProxyController` before any
 *      navigation, mirroring `AccountWebActivity.applyAndroidProxyIfNeeded`.
 *   2. Rust navigates (`navigate`) and evaluates JS (`evaluate`) through this
 *      object, reusing the desktop's send/poll scripts verbatim.
 *   3. `release` — detach the view and park it back in `RecentAccountPages`
 *      (warm for the next turn and for the user's own View), or destroy it.
 *      A proxy override applied for the turn is cleared on release.
 *
 * THREADING: every function must be called on the main (UI) thread. Plugin
 * commands already run there via `activity.runOnUiThread`; the map is
 * therefore single-threaded by construction and needs no locking.
 *
 * ASSUMPTIONS THAT COULD NOT BE VERIFIED ON THE BUILD VM (no Android device):
 *   - A 1x1 INVISIBLE WebView attached to the decor view keeps JS timers and
 *     streaming (fetch/SSE) alive well enough for the provider SPA to answer.
 *     If the system throttles it, turns will time out in the poll loop and the
 *     Rust side reports "等待回复超时" (wait-for-reply timeout).
 *   - `WebViewCompat.setProfile` on a fresh `WebView(MutableContextWrapper)`
 *     behaves exactly as it does in `AccountWebActivity.bindSessionSpec`
 *     (same call order, same verification).
 *   - `evaluateJavascript` callbacks keep firing while the app is foregrounded
 *     on the group screen. If the app is backgrounded mid-turn the activity
 *     (and the WebView) may be destroyed and the turn fails; that is reported
 *     as an error, never silently swallowed.
 *   - `ProxyController.setProxyOverride` is process-wide. Clearing it on
 *     release may drop the proxy of a backgrounded visible session; that
 *     session re-applies its proxy on its next bind
 *     (`AccountWebActivity.bindSessionSpec`), so this self-heals.
 */
internal data class GroupTurnSpec(
    val providerId: String,
    val uuid: String,
    val entryUrl: String,
    val allowedHosts: List<String>,
    val proxyUrl: String?,
    val timezoneInitScript: String?,
)

internal object GroupTurnWebViews {
    private const val EVAL_WATCHDOG_MS = 10_000L

    private data class HeadlessSession(
        val view: WebView,
        var dead: Boolean = false,
        var proxyApplied: Boolean = false,
    )

    private val sessions = mutableMapOf<String, HeadlessSession>()
    private val uiHandler = Handler(Looper.getMainLooper())

    private fun toAndroidSpec(spec: GroupTurnSpec): AndroidAccountSessionSpec =
        AndroidAccountSessionSpec(
            providerId = spec.providerId,
            providerName = "",
            uuid = spec.uuid,
            alias = "",
            autoAlias = false,
            entryUrl = spec.entryUrl,
            allowedHosts = spec.allowedHosts,
            timezone = null,
            timezoneInitScript = spec.timezoneInitScript,
            proxyUrl = spec.proxyUrl,
            switchSeq = 0L,
            viewInstanceId = 0L,
            isColdStart = false,
        )

    /** Obtain (reuse or create) the headless WebView for [spec]. Result is the current URL. */
    fun ensure(activity: Activity, spec: GroupTurnSpec, cb: (Result<String>) -> Unit) {
        try {
            if (!WebViewFeature.isFeatureSupported(WebViewFeature.MULTI_PROFILE)) {
                cb(Result.failure(IllegalStateException("System WebView does not support MULTI_PROFILE")))
                return
            }
            var session = sessions[spec.uuid]
            var view = session?.view
            if (view == null) {
                val parked = RecentAccountPages.take(activity, toAndroidSpec(spec))
                view = parked ?: createHeadless(activity, spec)
                sessions[spec.uuid] = HeadlessSession(view)
            }
            // Always (re-)attach: the activity may have been recreated since
            // the view was created, leaving it parented to a detached decor.
            attachToDecor(activity, view)
            view.onResume()
            applyProxyIfNeeded(spec.proxyUrl, session?.proxyApplied == true) { applied ->
                sessions[spec.uuid]?.proxyApplied = applied
                cb(Result.success(view?.url ?: ""))
            }
        } catch (t: Throwable) {
            cb(Result.failure(t))
        }
    }

    fun navigate(uuid: String, url: String): Result<Unit> {
        val session = sessions[uuid]
            ?: return Result.failure(IllegalStateException("group webview not found"))
        if (session.dead) {
            return Result.failure(IllegalStateException("group webview render process is gone"))
        }
        session.view.loadUrl(url)
        return Result.success(Unit)
    }

    /** Evaluate [script] in the member's WebView. Result is the raw callback value
     * (a JSON-encoded string, exactly as `WebView.evaluateJavascript` reports it). */
    fun evaluate(uuid: String, script: String, cb: (Result<String>) -> Unit) {
        val session = sessions[uuid]
        if (session == null) {
            cb(Result.failure(IllegalStateException("group webview not found")))
            return
        }
        if (session.dead) {
            cb(Result.failure(IllegalStateException("group webview render process is gone")))
            return
        }
        val done = AtomicBoolean(false)
        val watchdog = Runnable {
            if (done.compareAndSet(false, true)) {
                cb(Result.failure(IllegalStateException("evaluateJavascript timed out")))
            }
        }
        uiHandler.postDelayed(watchdog, EVAL_WATCHDOG_MS)
        session.view.evaluateJavascript(script) { value ->
            if (done.compareAndSet(false, true)) {
                uiHandler.removeCallbacks(watchdog)
                cb(Result.success(value ?: "null"))
            }
        }
    }

    fun currentUrl(uuid: String): Result<String> {
        val session = sessions[uuid]
            ?: return Result.failure(IllegalStateException("group webview not found"))
        return Result.success(session.view.url ?: "")
    }

    /** Detach the WebView; park it for reuse when [park] is true, else destroy it. */
    fun release(spec: GroupTurnSpec, park: Boolean) {
        val session = sessions.remove(spec.uuid) ?: return
        val view = session.view
        runCatching { (view.parent as? ViewGroup)?.removeView(view) }
        if (session.proxyApplied) {
            clearProxyOverride()
        }
        if (park) {
            runCatching { RecentAccountPages.park(view, toAndroidSpec(spec)) }
        } else {
            runCatching { view.destroy() }
        }
    }

    private fun createHeadless(activity: Activity, spec: GroupTurnSpec): WebView {
        val created = WebView(MutableContextWrapper(activity.applicationContext))
        try {
            WebViewCompat.setProfile(created, spec.uuid)
            val actualProfile = WebViewCompat.getProfile(created).name
            if (actualProfile != spec.uuid) {
                created.destroy()
                throw IllegalStateException("Android WebView profile verification failed")
            }
            runCatching {
                val cm = WebViewCompat.getProfile(created).cookieManager
                cm.setAcceptCookie(true)
                cm.setAcceptThirdPartyCookies(created, true)
            }
            created.settings.apply {
                javaScriptEnabled = true
                domStorageEnabled = true
                databaseEnabled = true
                javaScriptCanOpenWindowsAutomatically = false
                allowFileAccess = false
                allowContentAccess = false
                mediaPlaybackRequiresUserGesture = false
                useWideViewPort = true
                loadWithOverviewMode = true
                mixedContentMode = WebSettings.MIXED_CONTENT_COMPATIBILITY_MODE
                val cleanUa = sanitizeAndroidUserAgent(userAgentString)
                if (cleanUa != userAgentString) {
                    userAgentString = cleanUa
                }
            }
            created.webViewClient = object : WebViewClient() {
                override fun onPageStarted(view: WebView, url: String?, favicon: Bitmap?) {
                    sessions[spec.uuid]?.dead = false
                    spec.timezoneInitScript?.takeIf { it.isNotBlank() }?.let { tzScript ->
                        view.evaluateJavascript(tzScript, null)
                    }
                }

                override fun onRenderProcessGone(
                    view: WebView,
                    detail: RenderProcessGoneDetail,
                ): Boolean {
                    sessions[spec.uuid]?.dead = true
                    return true
                }

                override fun shouldOverrideUrlLoading(
                    view: WebView,
                    request: WebResourceRequest,
                ): Boolean {
                    val scheme = request.url?.scheme?.lowercase() ?: ""
                    return scheme !in setOf("http", "https", "about", "blob", "data")
                }
            }
            return created
        } catch (t: Throwable) {
            runCatching { created.destroy() }
            throw t
        }
    }

    private fun attachToDecor(activity: Activity, view: WebView) {
        val decor = activity.window?.decorView as? ViewGroup ?: return
        if (view.parent !== decor) {
            (view.parent as? ViewGroup)?.removeView(view)
            decor.addView(view, ViewGroup.LayoutParams(1, 1))
        }
        view.visibility = View.INVISIBLE
    }

    private fun sanitizeAndroidUserAgent(raw: String): String {
        return raw
            .replace("; wv)", ")")
            .replace(Regex("""Version/\d+(?:\.\d+)*\s+"""), "")
    }

    private fun applyProxyIfNeeded(
        proxyUrl: String?,
        alreadyApplied: Boolean,
        onReady: (Boolean) -> Unit,
    ) {
        val cleaned = proxyUrl?.trim()?.trimEnd('/')?.takeIf { it.isNotEmpty() }
        if (cleaned == null) {
            if (alreadyApplied) {
                clearProxyOverride()
            }
            onReady(false)
            return
        }
        if (!WebViewFeature.isFeatureSupported(WebViewFeature.PROXY_OVERRIDE)) {
            onReady(false)
            return
        }
        val executor = java.util.concurrent.Executor { r -> uiHandler.post(r) }
        try {
            val cfg = ProxyConfig.Builder()
                .addProxyRule(cleaned)
                .addBypassRule("localhost")
                .addBypassRule("127.0.0.1")
                .addBypassRule("[::1]")
                .addBypassRule("tauri.localhost")
                .addBypassRule("*.localhost")
                .build()
            ProxyController.getInstance().setProxyOverride(cfg, executor) { onReady(true) }
        } catch (_: Throwable) {
            onReady(false)
        }
    }

    private fun clearProxyOverride() {
        if (!WebViewFeature.isFeatureSupported(WebViewFeature.PROXY_OVERRIDE)) return
        try {
            ProxyController.getInstance().clearProxyOverride({ it.run() }, {})
        } catch (_: Throwable) {
        }
    }
}
