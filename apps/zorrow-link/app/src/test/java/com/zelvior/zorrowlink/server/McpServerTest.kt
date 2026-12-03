package com.zelvior.zorrowlink.server

import android.app.Application
import com.zelvior.zorrowlink.settings.PreferencesHelper
import fi.iki.elonen.NanoHTTPD
import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import java.lang.reflect.Proxy

@RunWith(RobolectricTestRunner::class)
@Config(application = Application::class, sdk = [28])
class McpServerTest {
    private lateinit var server: McpServer

    @Before fun setUp() {
        val context = RuntimeEnvironment.getApplication()
        PreferencesHelper.init(context)
        server = McpServer(context)
    }

    private fun request(body: String, authorized: Boolean = true): NanoHTTPD.Response {
        val session = Proxy.newProxyInstance(
            NanoHTTPD.IHTTPSession::class.java.classLoader,
            arrayOf(NanoHTTPD.IHTTPSession::class.java)
        ) { _, method, args ->
            when (method.name) {
                "getUri" -> "/messages"
                "getHeaders" -> if (authorized) mapOf("authorization" to "Bearer ${PreferencesHelper.getToken()}") else emptyMap<String, String>()
                "parseBody" -> {
                    @Suppress("UNCHECKED_CAST")
                    val files = args!![0] as MutableMap<String, String>
                    files["postdata"] = body
                    null
                }
                else -> throw UnsupportedOperationException(method.name)
            }
        } as NanoHTTPD.IHTTPSession
        return server.serve(session)
    }

    private fun json(body: String): JSONObject {
        val response = request(body)
        assertEquals(NanoHTTPD.Response.Status.OK, response.status)
        assertEquals("application/json", response.mimeType)
        return JSONObject(response.data.bufferedReader().use { it.readText() })
    }

    @Test fun initializeReturnsHttpJson() {
        val result = json("""{"id":1,"method":"initialize"}""")
        assertEquals(1, result.getInt("id"))
        assertEquals("2.0", result.getString("jsonrpc"))
        assertEquals("zorrow-link", result.getJSONObject("result").getJSONObject("serverInfo").getString("name"))
    }

    @Test fun toolsListContainsValidArrays() {
        val tools = json("""{"id":2,"method":"tools/list"}""").getJSONObject("result").getJSONArray("tools")
        assertEquals(14, tools.length())
        val tap = (0 until tools.length()).map { tools.getJSONObject(it) }.first { it.getString("name") == "ui_tap" }
        assertEquals("[\"x\",\"y\"]", tap.getJSONObject("inputSchema").getJSONArray("required").toString())
    }

    @Test fun pingAndErrorsReturnHttpJson() {
        assertTrue(json("""{"id":3,"method":"ping"}""").getJSONObject("result").length() == 0)
        assertEquals(-32601, json("""{"id":4,"method":"missing"}""").getJSONObject("error").getInt("code"))
        val invalid = json("not json")
        assertEquals(-32600, invalid.getJSONObject("error").getInt("code"))
        assertTrue(invalid.has("id") && invalid.isNull("id"))
    }

    @Test fun toolFailureUsesMcpContentEnvelope() {
        val result = json("""{"id":5,"method":"tools/call","params":{"name":"missing"}}""").getJSONObject("result")
        assertTrue(result.getBoolean("isError"))
        assertEquals("text", result.getJSONArray("content").getJSONObject(0).getString("type"))
    }

    @Test fun requiresBearerToken() {
        assertEquals(NanoHTTPD.Response.Status.FORBIDDEN, request("{}", false).status)
    }
}
