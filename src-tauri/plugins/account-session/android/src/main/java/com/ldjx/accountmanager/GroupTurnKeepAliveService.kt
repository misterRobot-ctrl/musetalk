package com.ldjx.accountmanager

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder
import androidx.core.app.NotificationCompat
import androidx.core.content.ContextCompat
import java.util.concurrent.atomic.AtomicInteger

/**
 * Foreground service that keeps the app process alive while a group turn
 * is in flight on Android.
 *
 * WHY THIS EXISTS
 * --------------
 * A mobile group turn drives a headless WebView for minutes (navigate,
 * inject the send script, poll until the reply is done). The WebView object
 * itself lives in a process-wide singleton (`GroupTurnWebViews`), but the
 * whole turn dies with the *process*: when the user leaves the app
 * mid-turn, Android may kill the backgrounded process for memory, and the
 * turn is later marked "上次应用退出时未完成生成" (generation not
 * completed because the app exited). A foreground service raises the
 * process to foreground importance, so the system does not reclaim it
 * while work is in flight.
 *
 * SCOPE (deliberately narrow)
 * ----------------------------
 * - The service runs ONLY while at least one group turn is in flight
 *   (refcounted: parallel member turns share one service instance).
 *   It stops itself as soon as the last turn finishes. There is no
 *   always-on background mode and no settings toggle: when the app is
 *   idle, normal Android background behavior applies.
 * - It is honest and visible: a persistent notification is shown the
 *   whole time it runs, with a "Berhenti" action that stops the
 *   keep-alive (the turn then continues unprotected, exactly as before
 *   this service existed).
 * - It does NOT keep the app alive for anything else (no VPN, no sync):
 *   the sing-box child process only survives as a side effect while the
 *   service runs for a turn.
 * - `START_NOT_STICKY`: if the system kills the service, it must NOT be
 *   resurrected — the turn state lives in the Rust process, and a
 *   resurrected service without its turn would be a zombie.
 *
 * PLATFORM NOTES (could not be verified on the build VM — no Android
 * device; the GitHub Actions Android job is the real compile check):
 * - `foregroundServiceType="dataSync"` is declared in the manifest and
 *   requires the `FOREGROUND_SERVICE_DATA_SYNC` permission on API 34+
 *   (targetSdk is 34+ via the Tauri Android template). Both are normal
 *   install-time permissions; no runtime prompt is needed.
 * - A foreground service's own notification is exempt from the
 *   `POST_NOTIFICATIONS` runtime permission, so none is requested.
 * - Starting from the background is restricted on API 31+:
 *   `acquire` catches the rejection and the turn proceeds unprotected
 *   (same as before), never crashing.
 * - The service is started from the foreground (turns begin from a user
 *   action in the app), so the normal path is unaffected by that rule.
 */
class GroupTurnKeepAliveService : Service() {

    companion object {
        private const val ACTION_STOP = "com.ldjx.accountmanager.ACTION_STOP_GROUP_TURN_KEEP_ALIVE"
        private const val CHANNEL_ID = "muse_talk_group_turn_keep_alive"
        private const val NOTIFICATION_ID = 1001

        /** Number of group turns currently in flight. */
        private val activeTurns = AtomicInteger(0)

        /**
         * Mark one more group turn in flight; start the service when the
         * first turn begins. Returns false when the service could not be
         * started (e.g. background-start restriction) — the caller must
         * then run the turn unprotected instead of failing it.
         */
        fun acquire(context: Context): Boolean {
            val prev = activeTurns.getAndIncrement()
            if (prev > 0) return true
            return try {
                val intent = Intent(context.applicationContext, GroupTurnKeepAliveService::class.java)
                ContextCompat.startForegroundService(context.applicationContext, intent)
                true
            } catch (_: Throwable) {
                activeTurns.decrementAndGet()
                false
            }
        }

        /**
         * Mark one group turn finished; stop the service when the last one
         * ends. Safe to call even when nothing was acquired. Returns true
         * when the service is still running afterwards.
         */
        fun release(context: Context): Boolean {
            val prev = activeTurns.getAndUpdate { if (it > 0) it - 1 else 0 }
            if (prev <= 1) {
                runCatching {
                    context.applicationContext.stopService(
                        Intent(context.applicationContext, GroupTurnKeepAliveService::class.java),
                    )
                }
                return false
            }
            return true
        }
    }

    override fun onCreate() {
        super.onCreate()
        createChannel()
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent?.action == ACTION_STOP) {
            activeTurns.set(0)
            stopSelf()
            return START_NOT_STICKY
        }
        val notification = buildNotification()
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            startForeground(
                NOTIFICATION_ID,
                notification,
                ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC,
            )
        } else {
            @Suppress("DEPRECATION")
            startForeground(NOTIFICATION_ID, notification)
        }
        return START_NOT_STICKY
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onDestroy() {
        activeTurns.set(0)
        super.onDestroy()
    }

    private fun createChannel() {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) return
        val manager = getSystemService(NotificationManager::class.java) ?: return
        if (manager.getNotificationChannel(CHANNEL_ID) != null) return
        val channel = NotificationChannel(
            CHANNEL_ID,
            // The fork's UI is Indonesian; the notification is for its user.
            "Muse Talk tetap aktif",
            NotificationManager.IMPORTANCE_LOW,
        ).apply {
            description = "Muse Talk tetap berjalan saat menjawab di grup chat"
            setShowBadge(false)
        }
        manager.createNotificationChannel(channel)
    }

    private fun buildNotification(): Notification {
        val launchIntent = packageManager.getLaunchIntentForPackage(packageName)?.apply {
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP)
        }
        val contentIntent = launchIntent?.let {
            PendingIntent.getActivity(
                this,
                0,
                it,
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
            )
        }
        val stopIntent = PendingIntent.getService(
            this,
            0,
            Intent(this, GroupTurnKeepAliveService::class.java).setAction(ACTION_STOP),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        val smallIcon = applicationInfo.icon.takeIf { it != 0 }
            ?: android.R.drawable.ic_dialog_info
        return NotificationCompat.Builder(this, CHANNEL_ID)
            .setSmallIcon(smallIcon)
            .setContentTitle("Muse Talk")
            .setContentText("Sedang menjawab di grup chat…")
            .setOngoing(true)
            .setShowWhen(false)
            .setContentIntent(contentIntent)
            .addAction(0, "Berhenti", stopIntent)
            .build()
    }
}
