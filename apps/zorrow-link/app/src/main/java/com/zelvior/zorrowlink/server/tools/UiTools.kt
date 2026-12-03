package com.zelvior.zorrowlink.server.tools

import android.content.Context
import android.content.ClipData
import android.content.ClipboardManager
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.util.Base64
import java.io.ByteArrayOutputStream
import com.zelvior.zorrowlink.AppDependencies

object UiGetTreeTool : BaseTool(AppDependencies.context) {
    fun execute(compact: Boolean): String {
        val cmd = if (compact) "uiautomator dump /data/local/tmp/zorrow_ui.xml && cat /data/local/tmp/zorrow_ui.xml"
                  else "uiautomator dump /data/local/tmp/zorrow_full.xml && cat /data/local/tmp/zorrow_full.xml"
        val r = AppDependencies.shizuku.exec(cmd, 5)
        if (!r.success) return "UI dump failed: ${r.stderr}"
        return parseXml(r.stdout, compact)
    }

    private fun parseXml(xml: String, compact: Boolean): String {
        val sb = StringBuilder()
        var idx = 0
        val nodeRe = """<node[^>]*""".toRegex()
        for (m in nodeRe.findAll(xml)) {
            val seg = xml.substring(m.range.last).take(600)
            val attrs = mutableMapOf<String, String>()
            for (a in """(\w+)="([^"]*)"""".toRegex().findAll(seg)) attrs[a.groupValues[1]] = a.groupValues[2]
            val b = attrs["bounds"]?.removePrefix("[")?.removeSuffix("]")?.split("\\]\\[")?.map { it.toIntOrNull() ?: 0 } ?: emptyList()
            if (b.size != 4) continue
            val cx = (b[0] + b[2]) / 2; val cy = (b[1] + b[3]) / 2
            if (!compact && attrs["clickable"] != "true" && attrs["editable"] != "true" &&
                attrs["className"]?.contains("Button") != true &&
                attrs["text"]?.isEmpty() == false) continue
            sb.append("{i:$idx,t:\"${attrs["text"]?.replace("\"","\\\"")?: ""}\",cx:$cx,cy:$cy,clk:${attrs["clickable"]=="true"}}, ")
            idx++
        }
        return "Found $idx elements:\n[${sb.toString().trimEnd(',', ' ')}]"
    }
}

object UiTapTool : BaseTool(AppDependencies.context) {
    fun execute(x: Int, y: Int): String {
        val r = AppDependencies.shizuku.exec("input tap $x $y", 3)
        return if (r.success) "Tapped ($x,$y) in ${r.elapsedMs}ms" else "Tap failed: ${r.stderr}"
    }
}

object UiSwipeTool : BaseTool(AppDependencies.context) {
    fun execute(x1: Int, y1: Int, x2: Int, y2: Int, durationMs: Int = 300): String {
        val r = AppDependencies.shizuku.exec("input swipe $x1 $y1 $x2 $y2 $durationMs", 3)
        return if (r.success) "Swiped in ${r.elapsedMs}ms" else "Swipe failed: ${r.stderr}"
    }
}

object UiInputTextTool : BaseTool(AppDependencies.context) {
    fun execute(text: String, pressEnter: Boolean = false): String {
        val esc = text.replace("'", "'\\''")
        var cmd = "input text \"$esc\""
        if (pressEnter) cmd += " && input keyevent 66"
        val r = AppDependencies.shizuku.exec(cmd, 3)
        return if (r.success) "Typed '${text.take(50)}'${if (pressEnter) " + Enter" else ""}" else "Input failed: ${r.stderr}"
    }
}

object UiKeyEventTool : BaseTool(AppDependencies.context) {
    fun execute(keycode: Int): String {
        val r = AppDependencies.shizuku.exec("input keyevent $keycode", 3)
        return if (r.success) "Key event $keycode sent" else "Failed: ${r.stderr}"
    }
}

object UiScreenshotTool : BaseTool(AppDependencies.context) {
    fun execute(scale: Double = 0.5, quality: Int = 70): String {
        val tmp = "/sdcard/Download/zorrow_screenshot.png"
        val r = AppDependencies.shizuku.exec("screencap -p $tmp", 5)
        if (!r.success) return "Screenshot failed: ${r.stderr}"
        val bmp = BitmapFactory.decodeFile(tmp) ?: return "Decode failed"
        val nw = (bmp.width * scale).toInt(); val nh = (bmp.height * scale).toInt()
        val scaled = Bitmap.createScaledBitmap(bmp, nw, nh, true)
        val baos = ByteArrayOutputStream()
        scaled.compress(Bitmap.CompressFormat.JPEG, quality, baos)
        bmp.recycle(); scaled.recycle()
        return Base64.encodeToString(baos.toByteArray(), Base64.NO_WRAP)
    }
}

object ClipboardGetTool : BaseTool(AppDependencies.context) {
    fun execute(): String {
        val cm = AppDependencies.context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
        val clip = cm.primaryClip
        return if (clip != null && clip.itemCount > 0) clip.getItemAt(0).text?.toString() ?: "(empty)" else "(clipboard empty)"
    }
}

object ClipboardSetTool : BaseTool(AppDependencies.context) {
    fun execute(text: String): String {
        val cm = AppDependencies.context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
        cm.setPrimaryClip(ClipData.newPlainText("zorrow", text))
        return "Clipboard set (${text.length} chars)"
    }
}

object NotificationsGetTool : BaseTool(AppDependencies.context) {
    fun execute(limit: Int): String {
        val r = AppDependencies.shizuku.exec("dumpsys notification --noredact | head -$limit", 5)
        if (!r.success) return "Notifications error: ${r.stderr}"
        val out = mutableListOf<String>()
        var pkg = ""; var title = ""; var body = ""
        for (line in r.stdout.lines()) {
            when {
                line.contains("pkg=") -> pkg = line.substringAfter("pkg=").substringBefore(" ")
                line.contains("titleText=") -> title = line.substringAfter("titleText=").trim('\"')
                line.contains("text=") && !line.contains("textStyle") -> body = line.substringAfter("text=").trim('\"')
            }
            if (line.contains("tickerText=") || (pkg.isNotEmpty() && title.isNotEmpty() && body.isNotEmpty())) {
                if (pkg.isNotEmpty()) out.add("$pkg: $title — $body")
                pkg = ""; title = ""; body = ""
            }
        }
        return "Active notifications (${out.size}/$limit):\n" + out.take(15).joinToString("\n")
    }
}

object AppListTool : BaseTool(AppDependencies.context) {
    fun execute(includeSystem: Boolean): String {
        val r = AppDependencies.shizuku.exec("pm list packages ${if (includeSystem) "" else "-d"}", 10)
        return if (r.success) r.stdout else "Failed: ${r.stderr}"
    }
}

object AppLaunchTool : BaseTool(AppDependencies.context) {
    fun execute(packageName: String): String {
        val r = AppDependencies.shizuku.exec("monkey -p $packageName -c android.intent.category.LAUNCHER 1", 5)
        return if (r.success) "Launched $packageName" else "Launch failed: ${r.stderr}"
    }
}

object WebRenderTool : BaseTool(AppDependencies.context) {
    fun execute(args: org.json.JSONObject): String {
        val url = args.getString("url")
        val waitMs = args.optLong("waitMs", 2000)
        val jsScript = if (args.has("jsScript")) args.getString("jsScript") else null
        val capture = args.optBoolean("captureScreenshot", false)
        val ua = if (args.has("userAgent")) args.getString("userAgent") else null
        return try {
            AppDependencies.engine.renderPage(url, waitMs, jsScript, capture, ua).toString(2)
        } catch (e: Exception) { "Render failed: ${e.message}" }
    }
}

object ShellExecTool : BaseTool(AppDependencies.context) {
    fun execute(args: org.json.JSONObject): String {
        if (!com.zelvior.zorrowlink.settings.PreferencesHelper.isShellAllowed())
            return "ERROR: shell_exec disabled. Enable in settings."
        val cmd = args.getString("command")
        val timeout = args.optInt("timeoutSec", 10)
        val r = AppDependencies.shizuku.exec(cmd, timeout)
        return if (r.success) "ok ${r.elapsedMs}ms\n${r.stdout}${if (r.stderr.isNotEmpty()) "\nSTDERR: ${r.stderr}" else ""}"
        else "FAILED ${r.elapsedMs}ms\n${r.stderr}"
    }
}
