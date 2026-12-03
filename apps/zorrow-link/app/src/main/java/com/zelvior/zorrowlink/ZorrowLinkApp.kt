package com.zelvior.zorrowlink

import android.app.Application
import com.zelvior.zorrowlink.engine.HeadlessBrowserEngine
import com.zelvior.zorrowlink.server.McpServer
import com.zelvior.zorrowlink.settings.PreferencesHelper
import com.zelvior.zorrowlink.shizuku.ShizukuExecutor

class ZorrowLinkApp : Application() {
    override fun onCreate() {
        super.onCreate()
        AppDependencies.init(this)
        PreferencesHelper.init(this)
        ShizukuExecutor.init(this)
        McpServer.init(this)
        HeadlessBrowserEngine.init(this)
    }
}
