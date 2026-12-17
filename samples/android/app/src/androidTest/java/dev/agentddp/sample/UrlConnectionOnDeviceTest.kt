package dev.agentddp.sample

import androidx.test.ext.junit.runners.AndroidJUnit4
import dev.agentddp.AgentDdpNetwork
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Test
import org.junit.runner.RunWith
import java.net.HttpURLConnection
import java.net.InetAddress
import java.net.ServerSocket
import java.net.URL
import kotlin.concurrent.thread

/**
 * `AgentDdpNetwork.wrap` on Android's own `HttpURLConnection`, where it differs from the JDK's that the library's unit
 * tests run on: asking for the error stream sends the request, and each `getInputStream` gives a new stream.
 */
@RunWith(AndroidJUnit4::class)
class UrlConnectionOnDeviceTest {
    @Test
    fun theErrorStreamAskedForFirstListsTheRequestAndItsBody() {
        val listed = answering("404 Not Found", "nope") { connection ->
            assertEquals("nope", (connection.errorStream ?: connection.inputStream).use { it.readBytes().decodeToString() })
        }
        assertEquals(404, listed.getInt("status"))
        assertEquals("nope", listed.getString("responseBody"))
        assertEquals("tests", listed.getJSONObject("requestHeaders").getString("X-Client"))
    }

    @Test
    fun theErrorStreamOfAGoodAnswerLeavesTheBodyToTheApp() {
        val listed = answering("200 OK", "fine") { connection ->
            assertEquals("fine", (connection.errorStream ?: connection.inputStream).readBytes().decodeToString())
            assertEquals(-1, connection.inputStream.read())
        }
        assertEquals(200, listed.getInt("status"))
        assertEquals("fine", listed.getString("responseBody"))
        assertEquals(4, listed.getInt("responseBytes"))
    }

    @Test
    fun anOutputStreamItRefusesIsNotAFailedRequest() {
        val listed = answering("200 OK", "fine") { connection ->
            runCatching { connection.outputStream }
            assertEquals(200, connection.responseCode)
        }
        assertEquals(200, listed.getInt("status"))
        assertFalse(listed.has("error"))
        assertEquals("tests", listed.getJSONObject("requestHeaders").getString("X-Client"))
    }

    /** Android's JSON parser keeps a null after a trailing comma, and writes each `/` as `\/`. */
    @Test
    fun aBodyOnlyAndroidReadsThisWayIsStillMasked() {
        AgentDdpNetwork.redact("ab/cd==")
        val listed = answering("200 OK", """{"items":[1,2,],"auth":"ab/cd=="}""") { connection ->
            connection.inputStream.use { it.readBytes() }
        }
        AgentDdpNetwork.redact()
        assertEquals("""{"items":[1,2,null],"auth":"[redacted]"}""", listed.getString("responseBody"))
    }

    private fun answering(status: String, body: String, use: (HttpURLConnection) -> Unit): JSONObject {
        ServerSocket(0, 1, InetAddress.getByName("127.0.0.1")).use { server ->
            thread(isDaemon = true) {
                runCatching {
                    server.accept().use { client ->
                        val lines = client.getInputStream().bufferedReader()
                        while (!lines.readLine().isNullOrEmpty()) Unit
                        client.getOutputStream().write("HTTP/1.1 $status\r\nContent-Length: ${body.length}\r\nConnection: close\r\n\r\n$body".toByteArray())
                    }
                }
            }
            val url = "http://127.0.0.1:${server.localPort}/"
            val connection = AgentDdpNetwork.wrap(URL(url).openConnection() as HttpURLConnection)
            connection.setRequestProperty("X-Client", "tests")
            use(connection)
            return kept(url)
        }
    }

    /** The one entry ddp keeps for this URL, as `ddp net get` reads it. The log is internal to the library. */
    private fun kept(url: String): JSONObject {
        val type = Class.forName("dev.agentddp.NetworkLog")
        val log = type.getField("INSTANCE").get(null)
        @Suppress("UNCHECKED_CAST")
        val summaries = type.getMethod("summaries").invoke(log) as List<JSONObject>
        val id = summaries.single { it.getString("url") == url }.getString("id")
        return type.getMethod("entry", String::class.java).invoke(log, id) as JSONObject
    }
}
