package com.zelvior.zorrowlink.shizuku

import java.util.concurrent.Callable
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit

/** Runs in Shizuku's privileged user-service process, not in the app process. */
class ShellUserService : IShellService.Stub() {
    override fun destroy() { System.exit(0) }

    override fun exec(command: String, timeoutSec: Int): Array<String> =
        ShellCommand.execute(command, timeoutSec)
}

/** Shared by the privileged service and the unprivileged fallback. */
internal object ShellCommand {
    fun execute(command: String, timeoutSec: Int, shell: String = "/system/bin/sh"): Array<String> {
        require(timeoutSec > 0) { "timeoutSec must be positive" }
        val process = ProcessBuilder(shell, "-c", command).start()
        val workers = Executors.newFixedThreadPool(3)
        return try {
            val stdout = workers.submit(Callable { process.inputStream.bufferedReader().use { it.readText().trimEnd() } })
            val stderr = workers.submit(Callable { process.errorStream.bufferedReader().use { it.readText().trimEnd() } })
            val exit = workers.submit(Callable { process.waitFor() })
            val code = exit.get(timeoutSec.toLong(), TimeUnit.SECONDS)
            arrayOf(code.toString(), stdout.get(1, TimeUnit.SECONDS), stderr.get(1, TimeUnit.SECONDS))
        } finally {
            process.destroy()
            workers.shutdownNow()
        }
    }
}
