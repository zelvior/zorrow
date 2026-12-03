package com.zelvior.zorrowlink.shizuku

import android.os.Build
import android.util.Log
import dev.rikka.shizuku.Shizuku
import java.util.concurrent.CancellationException
import java.util.concurrent.ExecutionException
import java.util.concurrent.ExecutorService
import java.util.concurrent.Executors
import java.util.concurrent.Future
import java.util.concurrent.TimeUnit
import java.util.concurrent.TimeoutException

class ShizukuExecutor private constructor() {
    companion object {
        private const val TAG = "ShizukuExecutor"
        @Volatile private var sInstance: ShizukuExecutor? = null
        val instance: ShizukuExecutor get() = sInstance ?: throw IllegalStateException("Not initialized")
        fun init(ctx: android.content.Context) {
            if (sInstance == null) {
                synchronized(ShizukuExecutor::class.java) {
                    if (sInstance == null) sInstance = ShizukuExecutor()
                }
            }
        }
    }

    enum class State { DISCONNECTED, CONNECTED, DEAD }
    var state: State = State.DISCONNECTED private set

    private val executor = Executors.newCachedThreadPool()

    init {
        Shizuku.addBinderReceivedListenerSticky { updateState() }
        Shizuku.addBinderDeadListener {
            state = if (Build.VERSION.SDK_INT >= 28) State.DEAD else State.DISCONNECTED
        }
    }

    fun exec(command: String, timeoutSec: Int = 10): ExecResult {
        val start = System.currentTimeMillis()
        return try {
            if (state == State.CONNECTED) execViaShizuku(command, start)
            else execFallback(command, start)
        } catch (e: Exception) {
            ExecResult(false, "", "Error: ${e.message}", System.currentTimeMillis() - start)
        }
    }

    private fun <T> runWithTimeout(block: () -> T, timeoutSec: Int): T {
        val future: Future<T> = executor.submit { block() }
        return try {
            future.get(timeoutSec.toLong(), TimeUnit.SECONDS)
        } catch (e: ExecutionException) { throw e.cause ?: e }
        catch (e: TimeoutException) { future.cancel(true); throw RuntimeException("Timed out after ${timeoutSec}s") }
        catch (e: CancellationException) { throw RuntimeException("Cancelled") }
    }

    private fun execViaShizuku(command: String, start: Long): ExecResult {
        return runWithTimeout({
            val args = command.split("\\s+".toRegex()).filter { it.isNotEmpty() }
            val r = Shizuku.execCommand(args, 0)
            ExecResult(r.exitCode == 0, String(r.stdout).trimEnd(), String(r.stderr).trimEnd(), System.currentTimeMillis() - start)
        }, 10)
    }

    private fun execFallback(command: String, start: Long): ExecResult {
        return runWithTimeout({
            val p = Runtime.getRuntime().exec(arrayOf("/system/bin/sh", "-c", command))
            val stdout = p.inputStream.bufferedReader().readText().trimEnd()
            val stderr = p.errorStream.bufferedReader().readText().trimEnd()
            p.waitFor()
            ExecResult(true, stdout, stderr, System.currentTimeMillis() - start)
        }, 10)
    }

    fun grantPermission(): Int {
        return if (Build.VERSION.SDK_INT >= 29) Shizuku.requestPermission(Build.VERSION.SDK_INT)
        else Shizuku.requestPermission(7)
    }

    private fun updateState() {
        state = if (Shizuku.checkSelfPermission() == 0 || Shizuku.isPrepared()) State.CONNECTED else State.DISCONNECTED
    }

    fun destroy() { executor.shutdown() }
    data class ExecResult(val success: Boolean, val stdout: String, val stderr: String, val elapsedMs: Long)
}
