package com.zelvior.zorrowlink.settings

import android.content.Context
import android.content.SharedPreferences
import java.security.SecureRandom

object PreferencesHelper {
    const val PREFS_NAME = "zorrow_link_prefs"
    const val KEY_TOKEN = "bearer_token"
    const val KEY_BIND_MODE = "bind_mode"
    const val KEY_SHELL_ALLOWED = "shell_allowed"
    const val KEY_PAUSE_TAPS = "pause_taps_while_active"
    const val KEY_AUTO_START = "auto_start_on_boot"
    const val DEFAULT_PORT = 8765

    @Volatile lateinit var instance: PreferencesHelper
    private lateinit var prefs: SharedPreferences

    fun init(ctx: Context) {
        prefs = ctx.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
        instance = this
        if (prefs.getString(KEY_TOKEN, null) == null) generateToken()
    }

    fun generateToken(): String {
        val bytes = ByteArray(24)
        SecureRandom().nextBytes(bytes)
        val token = bytes.joinToString("") { "%02x".format(it) }
        prefs.edit().putString(KEY_TOKEN, token).apply()
        return token
    }

    fun getToken(): String = prefs.getString(KEY_TOKEN, "")!!
    fun getBindMode(): String = prefs.getString(KEY_BIND_MODE, "localhost") ?: "localhost"
    fun setBindMode(mode: String) = prefs.edit().putString(KEY_BIND_MODE, mode).apply()
    fun isShellAllowed(): Boolean = prefs.getBoolean(KEY_SHELL_ALLOWED, false)
    fun setShellAllowed(on: Boolean) = prefs.edit().putBoolean(KEY_SHELL_ALLOWED, on).apply()
    fun shouldPauseTapsWhileActive(): Boolean = prefs.getBoolean(KEY_PAUSE_TAPS, true)
    fun setPauseTapsWhileActive(on: Boolean) = prefs.edit().putBoolean(KEY_PAUSE_TAPS, on).apply()
    fun isAutoStartEnabled(): Boolean = prefs.getBoolean(KEY_AUTO_START, false)
    fun setAutoStartEnabled(on: Boolean) = prefs.edit().putBoolean(KEY_AUTO_START, on).apply()
    fun getServerPort(): Int = prefs.getInt("server_port", DEFAULT_PORT)
    fun setServerPort(port: Int) = prefs.edit().putInt("server_port", port).apply()
}
