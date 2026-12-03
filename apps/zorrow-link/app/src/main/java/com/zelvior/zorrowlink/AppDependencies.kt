package com.zelvior.zorrowlink

import android.content.Context
import com.zelvior.zorrowlink.engine.HeadlessBrowserEngine
import com.zelvior.zorrowlink.server.McpServer
import com.zelvior.zorrowlink.settings.PreferencesHelper
import com.zelvior.zorrowlink.service.ZorrowLinkService
import com.zelvior.zorrowlink.shizuku.ShizukuExecutor

object AppDependencies {
    @Volatile private var ctx: Context? = null

    fun init(c: Context) { ctx = c.applicationContext }
    val context: Context get() = ctx ?: throw IllegalStateException("Not initialized")
    val prefs: PreferencesHelper get() = PreferencesHelper.instance
    val shizuku: ShizukuExecutor get() = ShizukuExecutor.instance
    val mcp: McpServer get() = McpServer.instance
    val engine: HeadlessBrowserEngine get() = HeadlessBrowserEngine.instance
}
