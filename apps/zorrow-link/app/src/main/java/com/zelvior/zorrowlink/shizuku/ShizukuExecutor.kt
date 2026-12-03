package com.zelvior.zorrowlink.shizuku

import android.content.ComponentName
import android.content.Context
import android.content.ServiceConnection
import android.content.pm.PackageManager
import android.os.IBinder
import rikka.shizuku.Shizuku

class ShizukuExecutor private constructor(context: Context) {
    companion object {
        private const val PERMISSION_REQUEST = 7
        @Volatile private var sInstance: ShizukuExecutor? = null
        val instance: ShizukuExecutor get() = sInstance ?: throw IllegalStateException("Not initialized")
        fun init(ctx: Context) {
            if (sInstance == null) {
                synchronized(ShizukuExecutor::class.java) {
                    if (sInstance == null) sInstance = ShizukuExecutor(ctx.applicationContext)
                }
            }
        }
    }

    enum class State { DISCONNECTED, CONNECTED, DEAD }
    @Volatile var state: State = State.DISCONNECTED
        private set
    @Volatile private var shellService: IShellService? = null
    private var binding = false
    private val serviceArgs = Shizuku.UserServiceArgs(ComponentName(context, ShellUserService::class.java))
        .daemon(false).processNameSuffix("shell").version(1)
    private val connection = object : ServiceConnection {
        override fun onServiceConnected(name: ComponentName, binder: IBinder) {
            shellService = IShellService.Stub.asInterface(binder)
            state = State.CONNECTED
        }
        override fun onServiceDisconnected(name: ComponentName) {
            shellService = null
            binding = false
            state = State.DISCONNECTED
        }
    }
    private val binderReceived = Shizuku.OnBinderReceivedListener { updateState() }
    private val binderDead = Shizuku.OnBinderDeadListener {
        shellService = null
        binding = false
        state = State.DEAD
    }
    private val permissionResult = Shizuku.OnRequestPermissionResultListener { requestCode, _ ->
        if (requestCode == PERMISSION_REQUEST) updateState()
    }

    init {
        Shizuku.addBinderReceivedListenerSticky(binderReceived)
        Shizuku.addBinderDeadListener(binderDead)
        Shizuku.addRequestPermissionResultListener(permissionResult)
    }

    fun exec(command: String, timeoutSec: Int = 10): ExecResult {
        val start = System.currentTimeMillis()
        return try {
            require(timeoutSec > 0) { "timeoutSec must be positive" }
            val service = shellService
            val result = if (service != null) service.exec(command, timeoutSec)
                else ShellCommand.execute(command, timeoutSec)
            ExecResult(result[0] == "0", result[1], result[2], System.currentTimeMillis() - start)
        } catch (e: Exception) {
            ExecResult(false, "", "Error: ${e.message ?: e.javaClass.simpleName}", System.currentTimeMillis() - start)
        }
    }

    fun grantPermission() {
        if (Shizuku.pingBinder()) Shizuku.requestPermission(PERMISSION_REQUEST)
    }

    private fun updateState() {
        if (!Shizuku.pingBinder() || Shizuku.checkSelfPermission() != PackageManager.PERMISSION_GRANTED) {
            state = State.DISCONNECTED
            return
        }
        if (!binding) {
            binding = true
            try {
                Shizuku.bindUserService(serviceArgs, connection)
            } catch (_: Exception) {
                binding = false
                state = State.DISCONNECTED
            }
        }
    }

    fun destroy() {
        Shizuku.removeBinderReceivedListener(binderReceived)
        Shizuku.removeBinderDeadListener(binderDead)
        Shizuku.removeRequestPermissionResultListener(permissionResult)
        try {
            if (binding && Shizuku.pingBinder()) Shizuku.unbindUserService(serviceArgs, connection, true)
        } finally {
            binding = false
            shellService = null
            state = State.DISCONNECTED
        }
    }

    data class ExecResult(val success: Boolean, val stdout: String, val stderr: String, val elapsedMs: Long)
}
