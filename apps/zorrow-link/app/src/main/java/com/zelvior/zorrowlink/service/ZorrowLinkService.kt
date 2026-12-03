package com.zelvior.zorrowlink.service

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Intent
import android.os.Build
import android.os.IBinder
import android.os.PowerManager
import android.util.Log
import androidx.core.app.NotificationCompat
import com.zelvior.zorrowlink.MainActivity
import com.zelvior.zorrowlink.R
import com.zelvior.zorrowlink.engine.HeadlessBrowserEngine
import com.zelvior.zorrowlink.server.McpServer
import com.zelvior.zorrowlink.settings.PreferencesHelper

class ZorrowLinkService : Service() {
    companion object {
        private const val TAG = "ZorrowLinkSvc"
        private const val CHANNEL_ID = "zorrow_link_channel"
        private const val NOTIF_ID = 1001
        @Volatile var instance: ZorrowLinkService? = null
        private var wakeLock: PowerManager.WakeLock? = null

        fun releaseWakeLock() = wakeLock?.let { if (it.isHeld) it.release() }
        fun acquireWakeLock(ctx: android.content.Context) {
            val pm = ctx.getSystemService(POWER_SERVICE) as PowerManager
            val wl = pm.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "ZorrowLink:exec")
            wl.acquire(30_000L)
            wakeLock = wl
        }
        const val ACTION_STOP = "com.zorrowlink.action.STOP"
    }

    override fun onCreate() {
        super.onCreate()
        instance = this
        createChannel()
        startForeground(NOTIF_ID, buildNotif(false))
        Log.i(TAG, "Service created")
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent?.action == ACTION_STOP) { stopSelf(); return START_NOT_STICKY }
        McpServer.instance.startServer()
        Log.i(TAG, "Service started on port ${PreferencesHelper.getServerPort()}")
        Thread { while (!Thread.currentThread().isInterrupted) { Thread.sleep(3000); updateNotif() } }.apply { isDaemon = true; start() }.also {}
        return START_STICKY
    }

    override fun onDestroy() {
        McpServer.instance.stop()
        HeadlessBrowserEngine.instance.destroy()
        instance = null
        super.onDestroy()
    }

    override fun onBind(intent: Intent?): IBinder? = null

    private fun createChannel() {
        if (Build.VERSION.SDK_INT < 26) return
        NotificationChannel(CHANNEL_ID, "Zorrow Link", NotificationManager.IMPORTANCE_LOW).also { ch ->
            ch.description = "Shows MCP server status"
            getSystemService(NotificationManager::class.java).createNotificationChannel(ch)
        }
    }

    private fun buildNotif(running: Boolean): Notification {
        val port = PreferencesHelper.getServerPort()
        val clients = McpServer.instance.clientCount
        val stopPI = PendingIntent.getService(this, 0,
            Intent(this, ZorrowLinkService::class.java).setAction(ACTION_STOP),
            PendingIntent.FLAG_UPDATE_CURRENT or if (Build.VERSION.SDK_INT >= 31) PendingIntent.FLAG_IMMUTABLE else 0)
        val mainPI = PendingIntent.getActivity(this, 0,
            Intent(this, MainActivity::class.java),
            PendingIntent.FLAG_UPDATE_CURRENT or if (Build.VERSION.SDK_INT >= 31) PendingIntent.FLAG_IMMUTABLE else 0)
        return NotificationCompat.Builder(this, CHANNEL_ID)
            .setContentTitle(if (running) "Zorrow Link · Running" else "Zorrow Link · Stopped")
            .setContentText(if (running) "Port $port · $clients clients" else "Tap to open")
            .setSmallIcon(R.drawable.ic_notification)
            .setContentIntent(mainPI)
            .setOngoing(running)
            .addAction(android.R.drawable.ic_menu_close_clear_cancel, "Stop", stopPI)
            .build()
    }

    private fun updateNotif() {
        if (instance == null) return
        getSystemService(NotificationManager::class.java).notify(NOTIF_ID, buildNotif(true))
    }
}
