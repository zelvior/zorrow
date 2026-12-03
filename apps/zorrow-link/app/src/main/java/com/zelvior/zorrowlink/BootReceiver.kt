package com.zelvior.zorrowlink

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import com.zelvior.zorrowlink.service.ZorrowLinkService
import com.zelvior.zorrowlink.settings.PreferencesHelper

class BootReceiver : BroadcastReceiver() {
    override fun onReceive(ctx: Context, intent: Intent) {
        if (intent.action in listOf(Intent.ACTION_BOOT_COMPLETED, "android.intent.action.QUICKBOOT_POWERON")) {
            if (PreferencesHelper.isAutoStartEnabled()) ctx.startService(Intent(ctx, ZorrowLinkService::class.java))
        }
    }
}
