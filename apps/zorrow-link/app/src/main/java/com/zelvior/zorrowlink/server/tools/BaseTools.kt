package com.zelvior.zorrowlink.server.tools

import android.content.Context
import android.os.Build
import android.os.Debug
import android.os.PowerManager
import android.view.WindowManager
import com.zelvior.zorrowlink.AppDependencies

open class BaseTool(val ctx: Context = AppDependencies.context) {
    protected fun memFreeKB(): Long {
        val am = ctx.getSystemService(Context.ACTIVITY_SERVICE) as android.app.ActivityManager
        return if (Build.VERSION.SDK_INT >= 26) {
            Debug.MemoryInfo().also { am.getProcessMemoryInfo(longArrayOf(android.os.Process.myPid())) }.availMem / 1024
        } else {
            val info = Debug.MemoryInfo()
            am.getMemoryInfo(info)
            val m = java.util.regex.Pattern.compile("(?i)Avail:\\s+(\\d+)\\s+KB").matcher(info.toString())
            if (m.find()) m.group(1).toLong() else 0L
        }
    }

    protected fun memTotalKB(): Long {
        return try {
            java.io.BufferedReader(java.io.InputStreamReader(java.io.FileInputStream("/proc/meminfo"))).use { br ->
                br.readLine()?.let { line ->
                    val m = java.util.regex.Pattern.compile("(?i)MemTotal:\\s+(\\d+)").matcher(line)
                    if (m.find()) m.group(1).toLong() else 0L
                } ?: 0L
            }
        } catch (_: Exception) { 0L }
    }

    protected fun batteryLevel(): Int {
        return try {
            val b = ctx.registerReceiver(null, android.content.IntentFilter(android.content.Intent.ACTION_BATTERY_CHANGED))
            val level = b?.getIntExtra(android.os.BatteryManager.EXTRA_LEVEL, -1) ?: -1
            val scale = b?.getIntExtra(android.os.BatteryManager.EXTRA_SCALE, -1) ?: -1
            if (level >= 0 && scale > 0) (level * 100 / scale).toInt() else -1
        } catch (_: Exception) { -1 }
    }

    protected fun isScreenOn(): Boolean {
        val pm = ctx.getSystemService(Context.POWER_SERVICE) as PowerManager
        return if (Build.VERSION.SDK_INT >= 20) pm.isInteractive else pm.isScreenOn
    }

    protected fun isKeyguardLocked(): Boolean {
        val km = ctx.getSystemService(Context.KEYGUARD_SERVICE) as android.app.KeyguardManager
        return if (Build.VERSION.SDK_INT >= 23) km.isDeviceLocked else km.isKeyguardLocked
    }

    protected fun screenWidth(): Int {
        val wm = ctx.getSystemService(Context.WINDOW_SERVICE) as WindowManager
        return if (Build.VERSION.SDK_INT >= 17) {
            val dm = android.graphics.DisplayMetrics()
            wm.defaultDisplay.getRealMetrics(dm)
            dm.widthPixels
        } else @Suppress("DEPRECATION") { wm.defaultDisplay.width }
    }

    protected fun screenHeight(): Int {
        val wm = ctx.getSystemService(Context.WINDOW_SERVICE) as WindowManager
        return if (Build.VERSION.SDK_INT >= 17) {
            val dm = android.graphics.DisplayMetrics()
            wm.defaultDisplay.getRealMetrics(dm)
            dm.heightPixels
        } else @Suppress("DEPRECATION") { wm.defaultDisplay.height }
    }
}
