package com.ldjx.accountmanager

import android.app.Activity
import android.os.Build
import java.io.File
import java.io.FileOutputStream
import java.util.concurrent.TimeUnit

/**
 * In-app sing-box runtime support (Android).
 *
 * The sing-box core is bundled as an asset (`sing-box-<abi>`, placed there
 * by scripts/sync-android-resources.mjs) and extracted to the app's private
 * files dir on first use, where it is executable. The Rust runtime spawns
 * it exactly like the desktop sidecar (`sing-box run -c <config>`), with
 * only localhost `mixed` inbounds — no TUN, no VpnService, no system
 * traffic. WireGuard runs through sing-box's userspace implementation, so
 * no privilege is needed.
 */
internal object SingBoxRuntime {
  private val abiAssetNames = mapOf(
    "arm64-v8a" to "sing-box-arm64",
    "armeabi-v7a" to "sing-box-armv7",
    "x86_64" to "sing-box-amd64",
    "x86" to "sing-box-386",
  )

  fun ensureBinary(activity: Activity): Result<String> {
    val assetName = Build.SUPPORTED_ABIS.firstNotNullOfOrNull { abiAssetNames[it] }
      ?: return Result.failure(
        IllegalStateException(
          "Unsupported device ABI: ${Build.SUPPORTED_ABIS.joinToString()}"
        )
      )
    val dest = File(activity.filesDir, "sing-box")
    if (dest.isFile && dest.canExecute()) {
      return Result.success(dest.absolutePath)
    }
    return try {
      activity.assets.open(assetName).use { input ->
        FileOutputStream(dest).use { output ->
          input.copyTo(output)
        }
      }
      if (!dest.setExecutable(true, false) || !dest.canExecute()) {
        dest.delete()
        return Result.failure(
          IllegalStateException("Failed to mark sing-box executable")
        )
      }
      // Smoke test: a binary for the wrong ABI (or a broken extract) fails
      // here with a clear error instead of later at spawn time.
      val proc = ProcessBuilder(dest.absolutePath, "version")
        .redirectErrorStream(true)
        .start()
      val finished = proc.waitFor(10, TimeUnit.SECONDS)
      if (!finished || proc.exitValue() != 0) {
        proc.destroy()
        dest.delete()
        return Result.failure(
          IllegalStateException("sing-box core does not run on this device")
        )
      }
      Result.success(dest.absolutePath)
    } catch (t: Throwable) {
      runCatching { dest.delete() }
      Result.failure(
        IllegalStateException(
          "Failed to install sing-box core ($assetName): ${t.message}"
        )
      )
    }
  }
}
