package com.zelvior.zorrowlink.engine

import android.app.Application
import android.graphics.Bitmap
import android.os.Handler
import android.os.Looper
import android.util.Base64
import android.util.Log
import android.view.ViewGroup
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import org.json.JSONObject
import java.io.ByteArrayOutputStream
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicReference

class HeadlessBrowserEngine private constructor(private val app: Application) {
    companion object {
        private const val TAG = "HeadlessEngine"
        @Volatile private var sInstance: HeadlessBrowserEngine? = null
        val instance: HeadlessBrowserEngine get() = sInstance ?: throw IllegalStateException("Not initialized")
        fun init(ctx: Application) {
            if (sInstance == null) {
                synchronized(HeadlessBrowserEngine::class.java) {
                    if (sInstance == null) sInstance = HeadlessBrowserEngine(ctx)
                }
            }
        }
    }

    private val handler = Handler(Looper.getMainLooper())
    private var webView: WebView? = null

    init {
        if (Looper.myLooper() == Looper.getMainLooper()) createWebView()
        else handler.post { createWebView() }
    }

    private fun createWebView() {
        webView = WebView(app).apply {
            layoutParams = ViewGroup.LayoutParams(1, 1)
            settings.apply {
                javaScriptEnabled = true
                domStorageEnabled = true
                cacheMode = WebSettings.LOAD_NO_CACHE
                userAgentString = "Mozilla/5.0 (Linux; Android 13) AppleWebKit/537.36 Chrome/120.0.0.0 Mobile Safari/537.36"
            }
            webViewClient = object : WebViewClient() {
                override fun onPageFinished(view: WebView?, url: String?) { super.onPageFinished(view, url) }
                override fun onReceivedError(view: WebView?, req: WebResourceRequest?, err: WebResourceError?) {
                    if (req?.isForMainFrame == true) Log.e(TAG, "Load error: ${err?.description}")
                }
            }
        }
    }

    fun renderPage(url: String, waitMs: Long = 2000, jsScript: String? = null, captureScreenshot: Boolean = false, customUa: String? = null): JSONObject {
        val result = JSONObject()
        val latch = CountDownLatch(1)
        val screenRef = AtomicReference<Bitmap?>(null)

        handler.post {
            val wv = webView ?: run { result.put("error", "WebView not ready"); latch.countDown(); return@post }
            if (customUa != null) wv.settings.userAgentString = customUa
            wv.clearHistory()
            wv.loadUrl(url)

            wv.webViewClient = object : WebViewClient() {
                override fun onPageFinished(view: WebView?, loadedUrl: String?) {
                    super.onPageFinished(view, loadedUrl)
                    jsScript?.let { view?.evaluateJavascript(sanitizeJs(it), {}) }
                    if (captureScreenshot) {
                        view?.buildDrawingCache()
                        screenRef.set(view?.drawingCache?.copy(Bitmap.Config.RGB_565, false))
                    }
                    latch.countDown()
                }
                override fun onReceivedError(view: WebView?, request: WebResourceRequest?, error: WebResourceError?) {
                    if (request?.isForMainFrame == true) { result.put("error", "Load failed: ${error?.description}"); latch.countDown() }
                }
            }
            // Fallback timeout
            handler.postDelayed({ if (latch.count > 0L) latch.countDown() }, waitMs + 2000)
        }

        latch.await(waitMs + 3000, TimeUnit.MILLISECONDS)
        if (result.has("error")) return result

        val dataLatch = CountDownLatch(1)
        val dataRef = AtomicReference<String?>(null)
        handler.post {
            webView?.evaluateJavascript("""(function(){return JSON.stringify({title:document.title,bodyText:(document.body?document.body.innerText:'').substring(0,5000),html:(document.documentElement?document.documentElement.outerHTML:'').substring(0,10000)});})()""") { s -> dataRef.set(s?.trim('"')); dataLatch.countDown() }
        }
        dataLatch.await(1000, TimeUnit.MILLISECONDS)

        try {
            dataRef.get()?.let { parsed ->
                val jo = JSONObject(parsed)
                result.put("title", jo.opt("title"))
                result.put("bodyText", jo.opt("bodyText"))
                result.put("html", jo.opt("html"))
            }
        } catch (e: Exception) { result.put("parseError", e.message) }

        if (captureScreenshot) {
            screenRef.get()?.let { bmp ->
                val baos = ByteArrayOutputStream()
                bmp.compress(Bitmap.CompressFormat.JPEG, 70, baos)
                result.put("screenshot", Base64.encodeToString(baos.toByteArray(), Base64.NO_WRAP))
                result.put("screenshotMime", "image/jpeg")
                bmp.recycle()
            }
        }
        return result
    }

    fun destroy() {
        handler.post { webView?.let { it.stopLoading(); it.removeJavascriptInterface("SearchIdleNotifier"); it.destroy(); webView = null } }
    }

    // Only allow a safe subset: no eval/Function/import/etc., max length
    private fun sanitizeJs(script: String): String {
        val banned = listOf("eval", "Function", "constructor", "import", "require", "process", "globalThis")
        val lowered = script.toLowerCase()
        for (b in banned) if (lowered.contains(b)) return "// blocked: $b"
        return if (script.length <= 2000) script else script.substring(0, 2000) + "// truncated"
    }
}
