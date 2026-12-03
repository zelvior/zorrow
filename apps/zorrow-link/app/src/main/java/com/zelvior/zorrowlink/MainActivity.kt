package com.zelvior.zorrowlink

import android.content.ClipData
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.Settings
import android.text.method.ScrollingMovementMethod
import android.view.View
import android.widget.Toast
import androidx.appcompat.app.AlertDialog
import androidx.appcompat.app.AppCompatActivity
import com.google.android.material.snackbar.Snackbar
import com.google.zxing.BarcodeFormat
import com.google.zxing.qrcode.QRCodeWriter
import com.zelvior.zorrowlink.databinding.ActivityMainBinding
import com.zelvior.zorrowlink.server.McpServer
import com.zelvior.zorrowlink.service.ZorrowLinkService
import com.zelvior.zorrowlink.settings.PreferencesHelper
import com.zelvior.zorrowlink.shizuku.ShizukuExecutor
import java.util.Base64
import java.net.InetAddress
import java.net.NetworkInterface

class MainActivity : AppCompatActivity() {
    private lateinit var binding: ActivityMainBinding
    private var serviceRunning = false

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        binding = ActivityMainBinding.inflate(layoutInflater)
        setContentView(binding.root)
        intent.data?.takeIf { it.scheme == "zorrowlink" }?.let { handlePairing(it) }
        setupViews()
        refreshStatus()
    }

    override fun onResume() {
        super.onResume()
        refreshStatus()
        (binding.logRecycler.adapter as? LogAdapter)?.scrollToBottom()
    }

    private fun setupViews() {
        binding.logRecycler.layoutManager = androidx.recyclerview.widget.LinearLayoutManager(this)
        binding.logRecycler.adapter = LogAdapter(binding.logRecycler, emptyList())
        binding.logRecycler.itemAnimator = null

        binding.btnShizuku.setOnClickListener {
            ShizukuExecutor.instance.grantPermission()
            refreshStatus()
        }

        binding.btnStartStop.setOnClickListener { toggleService() }

        binding.switchBindMode.setOnCheckedChangeListener { _, checked ->
            PreferencesHelper.setBindMode(if (checked) "lan" else "localhost")
            Toast.makeText(this, if (checked) "LAN mode" else "Localhost only", Toast.LENGTH_SHORT).show()
        }

        binding.btnCopyToken.setOnClickListener { copyToken() }
        binding.btnRegenToken.setOnClickListener { PreferencesHelper.generateToken(); refreshStatus() }
        binding.btnShowQr.setOnClickListener { showQrDialog() }
        binding.btnBattery.setOnClickListener { requestBatteryIgnore() }

        binding.switchPauseTaps.isChecked = PreferencesHelper.shouldPauseTapsWhileActive()
        binding.switchPauseTaps.setOnCheckedChangeListener { _, v -> PreferencesHelper.setPauseTapsWhileActive(v) }
        binding.switchShellAllowed.isChecked = PreferencesHelper.isShellAllowed()
        binding.switchShellAllowed.setOnCheckedChangeListener { _, v -> PreferencesHelper.setShellAllowed(v) }
    }

    private fun toggleService() {
        if (serviceRunning) {
            stopService(Intent(this, ZorrowLinkService::class.java))
            serviceRunning = false
            binding.btnStartStop.setText(R.string.action_stop)
            binding.statusBadge.text = getString(R.string.status_offline)
            binding.statusBadge.setBackgroundColor(getColor(android.R.color.holo_red_dark))
        } else {
            val ok = McpServer.instance.startServer()
            if (ok) {
                startService(Intent(this, ZorrowLinkService::class.java))
                serviceRunning = true
                binding.btnStartStop.setText(R.string.action_start)
                binding.statusBadge.text = getString(R.string.status_online)
                binding.statusBadge.setBackgroundColor(getColor(android.R.color.holo_green_dark))
            } else {
                Snackbar.make(binding.root, "Failed to start MCP server", Snackbar.LENGTH_LONG).show()
            }
        }
        refreshStatus()
    }

    private fun refreshStatus() {
        val shState = ShizukuExecutor.instance.state
        binding.tvShizukuState.text = when (shState) {
            ShizukuExecutor.State.CONNECTED -> "Connected"
            ShizukuExecutor.State.DEAD -> "Dead"
            else -> "Disconnected"
        }
        binding.tvShizukuState.setTextColor(
            when (shState) { ShizukuExecutor.State.CONNECTED -> getColor(android.R.color.holo_green_dark); else -> getColor(android.R.color.holo_red_dark) }
        )
        val port = PreferencesHelper.getServerPort()
        val ip = localIp ?: "127.0.0.1"
        val bindMode = if (PreferencesHelper.getBindMode() == "lan") "LAN" else "ADB"
        binding.tvAddr.text = "$ip:$port ($bindMode)"
        binding.tvSessionId.text = McpServer.instance.sessionIdStr.take(12) + "…"
        (binding.logRecycler.adapter as? LogAdapter)?.update(McpServer.instance.logs)
        binding.tvLogCount.text = "(${McpServer.instance.logs.size})"
    }

    private val localIp: String? get() = try {
        NetworkInterface.getNetworkInterfaces()
            .asSequence()
            .flatMap { it.inetAddresses.asSequence() }
            .filter { !it.isLoopbackAddress && it is InetAddress }
            .mapNotNull { it.hostAddress }
            .firstOrNull { it.contains(':') == false }
    } catch (_: Exception) { null }

    private fun copyToken() {
        val cm = getSystemService(Context.CLIPBOARD_SERVICE) as android.content.ClipboardManager
        cm.setPrimaryClip(ClipData.newPlainText("Zorrow token", PreferencesHelper.getToken()))
        Toast.makeText(this, "Copied", Toast.LENGTH_SHORT).show()
    }

    private fun showQrDialog() {
        val port = PreferencesHelper.getServerPort()
        val host = if (PreferencesHelper.getBindMode() == "lan") (localIp ?: "127.0.0.1") else "127.0.0.1"
        val payload = """{"name":"zorrow-link","url":"http://$host:$port/mcp","token":"${PreferencesHelper.getToken()}"}"""
        AlertDialog.Builder(this)
            .setTitle("Pairing QR Code")
            .setMessage("Scan to pair:\n\n```\n$payload\n```")
            .setPositiveButton("Close", null)
            .show()
    }

    private fun requestBatteryIgnore() {
        if (Build.VERSION.SDK_INT >= 23) {
            startActivity(Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS).apply {
                data = Uri.parse("package:$packageName")
            })
        } else {
            Toast.makeText(this, "Not available on API ${Build.VERSION.SDK_INT}", Toast.LENGTH_SHORT).show()
        }
    }

    private fun handlePairing(uri: Uri) {
        val token = uri.getQueryParameter("token")
        if (!token.isNullOrEmpty()) {
            PreferencesHelper.generateToken()
            Toast.makeText(this, "Paired — new session started", Toast.LENGTH_SHORT).show()
        }
    }
}
