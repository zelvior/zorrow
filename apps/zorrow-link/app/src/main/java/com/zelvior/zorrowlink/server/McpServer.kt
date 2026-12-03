package com.zelvior.zorrowlink.server

import android.content.Context
import android.util.Log
import com.zelvior.zorrowlink.server.tools.*
import fi.iki.elonen.NanoHTTPD.Response.Status.*
import java.util.concurrent.LinkedBlockingQueue
import fi.iki.elonen.NanoHTTPD
import org.json.JSONArray
import org.json.JSONObject
import java.io.PrintWriter
import java.net.ServerSocket
import java.net.Socket
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import kotlin.random.Random
import com.zelvior.zorrowlink.settings.PreferencesHelper

class McpServer(private val context: Context) : NanoHTTPD(PreferencesHelper.getServerPort()) {
    companion object {
        private const val TAG = "McpServer"
        @Volatile private var sInstance: McpServer? = null
        val instance: McpServer get() = sInstance ?: throw IllegalStateException("Not initialized")
        fun init(ctx: Context) { if (sInstance == null) sInstance = McpServer(ctx.applicationContext) }
    }

    private val sessionId = generateSessionId()
    private val messageEndpoint = "/messages?sessionId=$sessionId"
    private val logEntries = ArrayList<String>()
    private val MAX_LOG = 50
    private val eventQueue = LinkedBlockingQueue<Pair<String, String>>()
    private val sseClients = ArrayList<SseClient>()

    private val sseThread = Thread({ runSseLoop() }, "zorrow-sse").apply { isDaemon = true }
    private val writerThread = Thread({ runWriterLoop() }, "zorrow-sse-writer").apply { isDaemon = true }

    class SseClient(val socket: Socket, val pw: PrintWriter)

    fun startServer(): Boolean {
        return try {
            super.start()
            Log.i(TAG, "Started on port $listeningPort")
            sseThread.start()
            writerThread.start()
            true
        } catch (e: Exception) {
            Log.e(TAG, "Failed to start", e)
            false
        }
    }

    override fun stop() {
        synchronized(sseClients) { sseClients.forEach { it.socket.close() }; sseClients.clear() }
        synchronized(eventQueue) { eventQueue.clear() }
        try { sseThread.interrupt(); writerThread.interrupt() } catch (_: Exception) {}
        try { super.stop() } catch (_: Exception) {}
    }

    /** Listens for incoming SSE connections on a separate ServerSocket sharing the same port. */
    private fun runSseLoop() {
        var ss: ServerSocket? = null
        try {
            ss = ServerSocket(listeningPort)
            ss.soTimeout = 0
            while (!Thread.currentThread().isInterrupted) {
                val sock = try { ss.accept() } catch (e: Exception) { continue }
                val reader = sock.getInputStream().bufferedReader(java.nio.charset.Charsets.UTF_8)
                val line = reader.readLine()
                if (line != null && line.startsWith("GET /sse")) {
                    while (reader.readLine()?.isNotBlank() == true) {} // drain headers
                    synchronized(sseClients) {
                        sseClients.add(SseClient(sock, PrintWriter(sock.getOutputStream(), true)))
                        addLog("SSE connected from ${sock.remoteSocketAddress}")
                    }
                } else { sock.close() }
            }
        } catch (e: Exception) { if (!Thread.currentThread().isInterrupted) Log.w(TAG, "SSE loop ended", e) }
        finally { try { ss?.close() } catch (_: Exception) {} }
    }

    /** Drains events to active clients. */
    private fun runWriterLoop() {
        while (!Thread.currentThread().isInterrupted) {
            val entry = try { eventQueue.take() } catch (_: InterruptedException) {
                Thread.currentThread().interrupt()
                return
            }
            if (entry != null) {
                val body = "event: ${entry.first}\ndata: ${entry.second}\n\n"
                synchronized(sseClients) {
                    sseClients.removeAll { c ->
                        try { c.pw.write(body); c.pw.flush(); false }
                        catch (_: Exception) { c.socket.close(); true }
                    }
                    updateClientCount()
                }
            }
        }
    }

    fun broadcast(name: String, data: String) {
        eventQueue.put(name to data)
    }

    override fun serve(session: IHTTPSession): Response {
        val path = session.uri.split("?").firstOrNull() ?: ""
        return when {
            path in listOf("/messages", "/mcp") -> handleMessages(session)
            path == "/health" -> newChunkedResponse(OK, "text/plain", java.io.ByteArrayInputStream("OK".toByteArray()))
            else -> newFixedLengthResponse(NOT_FOUND, "application/json", """{"error":"not found"}""")
        }
    }

    private fun handleMessages(session: IHTTPSession): Response {
        val auth = session.headers["authorization"] ?: ""
        if (!auth.startsWith("Bearer ") || auth.substring(7) != PreferencesHelper.getToken()) {
            return newFixedLengthResponse(FORBIDDEN, "application/json",
                """{"jsonrpc":"2.0","id":null,"error":{"code":-32001,"message":"Unauthorized"}}""")
        }
        val result = try {
            val files = HashMap<String, String>()
            session.parseBody(files)
            val body = files["postdata"] ?: "{}"
            addLog("POST <- ${body.take(150)}")
            val req = JSONObject(body)
            val id = req.opt("id")
            when {
                req.optString("method") == "initialize" -> jsonRpcOk(id, initializeResult())
                req.optString("method") == "notifications/initialized" -> jsonRpcOk(id)
                req.optString("method") == "tools/list" -> jsonRpcOk(id, toolsListResult())
                req.optString("method") == "tools/call" -> toolCallResult(req.optJSONObject("params"), id)
                req.optString("method") == "ping" -> jsonRpcOk(id)
                else -> jsonRpcError(id, -32601, "Method not found: ${req.optString("method", "")}")
            }
        } catch (e: Exception) {
            Log.e(TAG, "Error", e)
            jsonRpcError(null, -32600, e.message ?: "Invalid request")
        }
        return newFixedLengthResponse(OK, "application/json", result.toString())
    }

    private fun initializeResult() = JSONObject().apply {
        put("protocolVersion", "2024-11-05")
        put("capabilities", JSONObject().apply { put("tools", JSONObject()); put("resources", JSONObject()); put("prompts", JSONObject()) })
        put("serverInfo", JSONObject().apply { put("name", "zorrow-link"); put("version", "0.1.0") })
    }

    private fun toolsListResult() = JSONObject().put("tools", JSONArray().apply {
        put(toolDef("device_status", "Get device info (OS, ABI, battery, RAM)", null))
        put(toolDef("ui_get_tree", "Dump UI hierarchy as compact JSON tree", schemaBool("compact")))
        put(toolDef("ui_tap", "Tap screen at coordinates", schemaCoords()))
        put(toolDef("ui_swipe", "Swipe between points", schemaSwipe()))
        put(toolDef("ui_input_text", "Type text into focused field", schemaText(false)))
        put(toolDef("ui_keyevent", "Send key event code (3=Home,4=Back,26=Power)", schemaInt("keycode")))
        put(toolDef("ui_screenshot", "Capture screen as base64 JPEG", schemaScreenshot()))
        put(toolDef("app_list", "List installed apps", schemaBool("includeSystem")))
        put(toolDef("app_launch", "Launch app by package name", schemaString("packageName")))
        put(toolDef("clipboard_get", "Read clipboard content", null))
        put(toolDef("clipboard_set", "Write to clipboard", schemaText(true)))
        put(toolDef("notifications_get", "Read active notifications", schemaInt("limit")))
        put(toolDef("web_render", "Render URL in headless WebView", schemaWebRender()))
        put(toolDef("shell_exec", "Execute shell command (requires permission)", schemaShell()))
    })

    private fun toolDef(name: String, desc: String, params: JSONObject?) = JSONObject().also {
        it.put("name", name); it.put("description", desc); params?.let { p -> it.put("inputSchema", p) }
    }

    private fun schemaBool(n: String) = JSONObject().apply {
        put("type", "object"); put("properties", JSONObject().put(n, JSONObject().put("type", "boolean"))); put("required", JSONArray().put(n))
    }
    private fun schemaCoords() = JSONObject().apply {
        put("type", "object"); put("properties", JSONObject().apply { put("x", JSONObject().put("type", "integer")); put("y", JSONObject().put("type", "integer")) }); put("required", JSONArray().apply { put("x"); put("y") })
    }
    private fun schemaSwipe() = JSONObject().apply {
        put("type", "object"); put("properties", JSONObject().apply {
            put("x1", JSONObject().put("type", "integer")); put("y1", JSONObject().put("type", "integer"))
            put("x2", JSONObject().put("type", "integer")); put("y2", JSONObject().put("type", "integer"))
            put("durationMs", JSONObject().put("type", "integer").put("default", 300))
        }); put("required", JSONArray().apply { put("x1"); put("y1"); put("x2"); put("y2") })
    }
    private fun schemaText(required: Boolean = false) = JSONObject().apply {
        put("type", "object"); put("properties", JSONObject().put("text", JSONObject().put("type", "string")))
        if (required) put("required", JSONArray().put("text"))
    }
    private fun schemaInt(n: String) = JSONObject().apply {
        put("type", "object"); put("properties", JSONObject().put(n, JSONObject().put("type", "integer"))); put("required", JSONArray().put(n))
    }
    private fun schemaString(n: String) = JSONObject().apply {
        put("type", "object"); put("properties", JSONObject().put(n, JSONObject().put("type", "string"))); put("required", JSONArray().put(n))
    }
    private fun schemaScreenshot() = JSONObject().apply {
        put("type", "object"); put("properties", JSONObject().apply {
            put("scale", JSONObject().put("type", "number").put("default", 0.5))
            put("quality", JSONObject().put("type", "integer").put("default", 70))
        })
    }
    private fun schemaWebRender() = JSONObject().apply {
        put("type", "object"); put("properties", JSONObject().apply {
            put("url", JSONObject().put("type", "string"))
            put("waitMs", JSONObject().put("type", "integer").put("default", 2000))
            put("jsScript", JSONObject().put("type", "string"))
            put("captureScreenshot", JSONObject().put("type", "boolean").put("default", false))
            put("userAgent", JSONObject().put("type", "string"))
        }); put("required", JSONArray().put("url"))
    }
    private fun schemaShell() = JSONObject().apply {
        put("type", "object"); put("properties", JSONObject().apply {
            put("command", JSONObject().put("type", "string"))
            put("timeoutSec", JSONObject().put("type", "integer").put("default", 10))
        }); put("required", JSONArray().put("command"))
    }

    private fun toolCallResult(params: JSONObject?, id: Any?): JSONObject {
        if (params == null) return jsonRpcError(id, -32602, "Missing params")
        val name = params.optString("name")
        val args = params.optJSONObject("arguments") ?: JSONObject()
        return try {
            val content = executeTool(name, args)
            jsonRpcOk(id, JSONObject().put("content", content))
        } catch (e: Exception) {
            Log.e(TAG, "Tool error: $name", e)
            jsonRpcOk(id, JSONObject().put("isError", true).put("content",
                JSONArray().put(toolsText("Error: ${e.message}"))))
        }
    }

    private fun executeTool(name: String, args: JSONObject): JSONArray {
        val c = JSONArray()
        when (name) {
            "device_status" -> c.put(toolsText(DeviceStatusTool.execute()))
            "ui_get_tree" -> c.put(toolsText(UiGetTreeTool.execute(args.optBoolean("compact", true))))
            "ui_tap" -> c.put(toolsText(UiTapTool.execute(args.getInt("x"), args.getInt("y"))))
            "ui_swipe" -> c.put(toolsText(UiSwipeTool.execute(args.getInt("x1"), args.getInt("y1"), args.getInt("x2"), args.getInt("y2"), args.optInt("durationMs", 300))))
            "ui_input_text" -> c.put(toolsText(UiInputTextTool.execute(args.getString("text"), args.optBoolean("pressEnter", false))))
            "ui_keyevent" -> c.put(toolsText(UiKeyEventTool.execute(args.getInt("keycode"))))
            "ui_screenshot" -> c.put(toolsImage(UiScreenshotTool.execute(args.optDouble("scale", 0.5), args.optInt("quality", 70))))
            "app_list" -> c.put(toolsText(AppListTool.execute(args.optBoolean("includeSystem", false))))
            "app_launch" -> c.put(toolsText(AppLaunchTool.execute(args.getString("packageName"))))
            "clipboard_get" -> c.put(toolsText(ClipboardGetTool.execute()))
            "clipboard_set" -> c.put(toolsText(ClipboardSetTool.execute(args.getString("text"))))
            "notifications_get" -> c.put(toolsText(NotificationsGetTool.execute(args.optInt("limit", 15))))
            "web_render" -> c.put(toolsText(WebRenderTool.execute(args)))
            "shell_exec" -> c.put(toolsText(ShellExecTool.execute(args)))
            else -> throw IllegalArgumentException("Unknown tool: $name")
        }
        return c
    }

    private fun toolsText(t: String) = JSONObject().put("type", "text").put("text", t)
    private fun toolsImage(b: String) = JSONObject().put("type", "image").put("data", b).put("mimeType", "image/jpeg")
    private fun jsonRpcOk(id: Any?, result: Any? = JSONObject()) = JSONObject().put("jsonrpc", "2.0").put("id", id ?: JSONObject.NULL).put("result", result)
    private fun jsonRpcError(id: Any?, code: Int, msg: String) = JSONObject().apply { put("jsonrpc", "2.0"); put("id", id ?: JSONObject.NULL); put("error", JSONObject().put("code", code).put("message", msg)) }

    fun addLog(msg: String) {
        synchronized(logEntries) {
            logEntries.add("${SimpleDateFormat("HH:mm:ss", Locale.US).format(Date())} $msg")
            if (logEntries.size > MAX_LOG) logEntries.removeAt(0)
        }
    }
    val logs: List<String> get() = synchronized(logEntries) { ArrayList(logEntries) }
    val sessionIdStr: String get() = sessionId
    val clientCount: Int get() = synchronized(sseClients) { sseClients.count { !it.socket.isClosed && it.socket.isConnected } }
    val token: String get() = PreferencesHelper.getToken()
    private fun updateClientCount() { addLog("Clients: $clientCount") }
    private fun generateSessionId() = ByteArray(16).also { Random.nextBytes(it) }.joinToString("") { "%02x".format(it) }
}
