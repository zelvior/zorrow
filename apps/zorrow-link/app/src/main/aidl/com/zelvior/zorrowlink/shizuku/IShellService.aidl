package com.zelvior.zorrowlink.shizuku;

interface IShellService {
    // Shizuku's user-service destroy transaction.
    void destroy() = 16777114;
    String[] exec(String command, int timeoutSec) = 1;
}
