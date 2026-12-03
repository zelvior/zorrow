package com.zelvior.zorrowlink.shizuku

import org.junit.Assert.*
import org.junit.Test
import java.util.concurrent.TimeoutException

class ShellCommandTest {
    @Test fun preservesShellSyntaxAndExitStatus() {
        val result = ShellCommand.execute("printf '%s' 'hello world'; printf error >&2; exit 7", 5, "/bin/sh")
        assertArrayEquals(arrayOf("7", "hello world", "error"), result)
    }

    @Test fun drainsBothOutputStreams() {
        val result = ShellCommand.execute("i=0; while [ \"\$i\" -lt 5000 ]; do echo out; echo err >&2; i=\$((i+1)); done", 10, "/bin/sh")
        assertEquals("0", result[0])
        assertEquals(5000, result[1].lines().size)
        assertEquals(5000, result[2].lines().size)
    }

    @Test(expected = TimeoutException::class) fun respectsRequestedTimeout() {
        ShellCommand.execute("exec sleep 10", 1, "/bin/sh")
    }
}
