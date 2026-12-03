package com.zelvior.zorrowlink.server.tools

import android.os.Build
import com.zelvior.zorrowlink.AppDependencies

object DeviceStatusTool : BaseTool(AppDependencies.context) {
    fun execute(): String = buildString {
        appendLine("=== Zorrow Link — Device Status ===")
        appendLine("Android: ${Build.VERSION.RELEASE} (SDK ${Build.VERSION.SDK_INT})")
        appendLine("ABI: ${Build.SUPPORTED_ABIS.joinToString(", ")}")
        appendLine("Brand/Model: ${Build.BRAND} ${Build.MODEL}")
        appendLine("Shizuku: ${AppDependencies.shizuku.state}")
        appendLine("Battery: %d%%".format(batteryLevel()))
        appendLine("Screen: %sx%s%s".format(screenWidth(), screenHeight(), if (isScreenOn()) " ON" else " OFF"))
        appendLine("Keyguard: ${if (isKeyguardLocked()) "locked" else "unlocked"}")
        appendLine("RAM: %.1fMB / %.1fMB free".format(memFreeKB().toFloat() / 1024, memTotalKB().toFloat() / 1024))
        appendLine("MCP Port: ${AppDependencies.prefs.getServerPort()}")
        appendLine("Bind mode: ${AppDependencies.prefs.getBindMode()}")
    }
}
