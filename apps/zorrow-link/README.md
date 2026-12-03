# Zorrow Link

Android companion app (API 24–34) providing an MCP server (port **8765**) with 14 tools — UI automation, shell access, clipboard, notifications, and headless web rendering — backed by [Shizuku](https://shizuku.rikka.app/) when available.

## Quick start

```bash
./gradlew assembleDebug   # produces app/build/outputs/apk/debug/app-debug.apk
adb install app/build/outputs/apk/debug/app-debug.apk
```

The Android SDK/NDK must be installed and `$ANDROID_HOME` set. Gradle is expected in `./gradlew` (wrapper included). A physical device or emulator is required.

## Architecture

- **ZorrowLinkService** — foreground service (`START_STICKY`) running the MCP server and WebView engine.
- **McpServer** — NanoHTTPD on port 8765. SSE via a separate `ServerSocket`; JSON-RPC 2.0 on POST `/messages`.
- **HeadlessBrowserEngine** — off-screen 1×1 `WebView` on the main looper; `evaluateJavascript` + `CountDownLatch`.
- **ShizukuExecutor** — singleton that queries Shizuku binder on thread-start; falls back to `Runtime.exec`.
- **MainActivity** — single-card dashboard: Shizuku status, server controls, safety switches, live log feed.

## Permissions

All declared in `AndroidManifest.xml`. The app requests battery-optimization exemption from the user via the Safety card button. Shell tool requires explicit opt-in via `switchShellAllowed`.

## Debugging

Open `adb logcat com.zelvior.zorrowlink` to see the three tagged channels: `McpServer`, `ShizukuExecutor`, `HeadlessEngine`, `ZorrowLinkSvc`.
