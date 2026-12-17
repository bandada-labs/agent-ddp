package dev.agentddp

import org.json.JSONObject
import org.junit.AfterClass
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.BeforeClass
import org.junit.Test
import java.io.FileNotFoundException
import java.io.IOException
import java.net.HttpURLConnection
import java.net.ServerSocket
import java.net.Socket
import java.net.URL
import javax.net.ssl.HttpsURLConnection
import kotlin.concurrent.thread

/** [AgentDdpNetwork.wrap] against a real `HttpURLConnection` and a small local server. OkHttp is not on this classpath. */
class UrlConnectionTest {
    @Test
    fun aRequestIsListedWithItsStatusAndTheBodyOnceTheAppReadIt() {
        val connection = open("/ok?token=abc")
        connection.setRequestProperty("X-Api-Key", "abc")
        connection.setRequestProperty("X-Client", "tests")
        assertEquals(200, connection.responseCode)
        val listed = entry("/ok")
        assertEquals(200, listed.getInt("status"))
        assertEquals("GET", listed.getString("method"))
        assertTrue(listed.getString("url").endsWith("/ok?token=[redacted]"))
        assertEquals("[redacted]", listed.getJSONObject("requestHeaders").getString("X-Api-Key"))
        assertEquals("tests", listed.getJSONObject("requestHeaders").getString("X-Client"))
        assertEquals("application/json", listed.getJSONObject("responseHeaders").getString("Content-Type"))
        assertFalse("ddp reads no body by itself", listed.has("responseBody"))

        assertEquals(OK_BODY, connection.inputStream.use { it.readBytes().decodeToString() })
        val read = entry("/ok")
        assertEquals(listed.getString("id"), read.getString("id"))
        val body = JSONObject(read.getString("responseBody"))
        assertEquals("[redacted]", body.getString("token"))
        assertEquals(3, body.getInt("items"))
        assertEquals(OK_BODY.length.toLong(), read.getLong("responseBytes"))
        assertEquals(1, entries("/ok").size)
    }

    @Test
    fun theRequestBodyTheAppWroteIsKept() {
        val connection = open("/echo")
        connection.requestMethod = "POST"
        connection.doOutput = true
        connection.outputStream.use { it.write("""{"name":"milk","password":"p"}""".toByteArray()) }
        assertEquals("POST", connection.inputStream.use { it.readBytes().decodeToString() }.substringBefore(' '))
        val listed = entry("/echo")
        assertEquals("POST", listed.getString("method"))
        val body = JSONObject(listed.getString("requestBody"))
        assertEquals("milk", body.getString("name"))
        assertEquals("[redacted]", body.getString("password"))
        assertEquals(30L, listed.getLong("requestBytes"))
    }

    @Test
    fun aStatusTheBodyStreamThrowsOnIsAnAnswerNotAFailure() {
        val connection = open("/missing")
        try {
            connection.inputStream
            fail("HttpURLConnection throws on a 404's body")
        } catch (expected: FileNotFoundException) {
            // The platform's own behavior, passed on.
        }
        val listed = entry("/missing")
        assertEquals(404, listed.getInt("status"))
        assertFalse(listed.has("error"))
        assertEquals("nope", connection.errorStream.use { it.readBytes().decodeToString() })
        assertEquals("nope", entry("/missing").getString("responseBody"))
    }

    @Test
    fun aRequestThatFailsIsListedWithItsErrorAndNoStatus() {
        val closedPort = ServerSocket(0).use { it.localPort }
        val connection = AgentDdpNetwork.wrap(URL("http://127.0.0.1:$closedPort/refused").openConnection() as HttpURLConnection)
        try {
            connection.connect()
            fail("nothing listens there")
        } catch (expected: IOException) {
            // Passed on to the app.
        }
        val listed = entry("/refused")
        assertFalse(listed.has("status"))
        assertTrue(listed.getString("error"), listed.getString("error").contains("ConnectException"))
        assertEquals(1, entries("/refused").size)
    }

    @Test
    fun aFailureAHeaderGetterHidIsStillListedAsOne() {
        val closedPort = ServerSocket(0).use { it.localPort }
        val connection = AgentDdpNetwork.wrap(URL("http://127.0.0.1:$closedPort/hidden").openConnection() as HttpURLConnection)
        assertNull(connection.getHeaderField("Content-Type"))
        val listed = entry("/hidden")
        assertFalse(listed.has("status"))
        assertTrue(listed.has("error"))
    }

    @Test
    fun aLongBodyIsCutAndABodyClosedEarlyIsNotKept() {
        val whole = open("/long")
        assertEquals(LONG_BODY_BYTES, whole.inputStream.use { it.readBytes().size })
        val read = entry("/long")
        assertTrue(read.getString("responseBody").endsWith("... [cut at 16 KB]"))
        assertEquals(LONG_BODY_BYTES.toLong(), read.getLong("responseBytes"))

        val early = open("/early")
        early.inputStream.use { assertEquals('x'.code, it.read()) }
        assertFalse(entry("/early").has("responseBody"))
    }

    @Test
    fun aSecretInABodyCutAt16KBIsMasked() {
        val long = "x".repeat(LONG_BODY_BYTES)
        val connection = open("/long-json")
        connection.requestMethod = "POST"
        connection.doOutput = true
        connection.outputStream.use { it.write("""{"password":"REQUEST-SECRET","note":"$long"}""".toByteArray()) }
        connection.inputStream.use { it.readBytes() }
        val listed = entry("/long-json")
        for (field in listOf("requestBody", "responseBody")) {
            val body = listed.getString(field)
            assertFalse(body.take(80), body.contains("SECRET"))
            assertTrue(body.take(80), body.contains("[redacted]") && body.contains("xxx"))
        }
    }

    @Test
    fun textThatIsAlmostJsonHasItsSecretsMasked() {
        fun shown(json: String) = Redactor(emptyList()).body(json.toByteArray())
        assertEquals("""{"a":1,"token":"[redacted]","b":[2""", shown("""{"a":1,"token": "s\"x","b":[2"""))
        assertEquals("""{"keys":"[redacted]", "b":3""", shown("""{"keys":{"x":["}","s"]}, "b":3"""))
        assertEquals("""[{"password":"[redacted]"""", shown("""[{"password":"cut he"""))
        assertEquals("""{"secret":"[redacted]",""", shown("""{"secret":12345,"""))
        assertEquals("""{"say":"the token: x","n":1""", shown("""{"say":"the token: x","n":1"""))
        assertEquals("not json: token", shown("not json: token"))
        assertEquals("""{"a":[1,-2.5e3,true,null],"b":tr""", shown("""{"a":[1,-2.5e3,true,null],"b":tr"""))
        // A mark or a prefix before the JSON.
        assertEquals("""{"token":"[redacted]",""", shown("\uFEFF{\"token\":\"s\","))
        assertEquals("""{"token":"[redacted]",""", shown(")]}',\n{\"token\":\"s\","))
        assertEquals("""{"token":"[redacted]"}""", shown("\uFEFF{\"token\":\"s\"}"))
        // Where it stops being JSON the rest is masked whole.
        for (broken in listOf(
            """{"note":"5" tall","token":"SECRET"}""", """{"password":"ab"SECRET","x":1""", """{"a":1,'token':'SECRET',"b":""",
            """{"a":1,token:"SECRET","b":""", """{"a":"x\""", """{"a":1 SECRET""", """{"token":SECRET SECRET,"b":[""",
        )) {
            val masked = shown(broken)!!
            assertFalse("$broken became $masked", masked.contains("SECRET"))
        }
    }

    @Test
    fun aWholeBodyThatItsMaskMakesFitIsNotCalledCut() {
        val body = """{"password":"${"s".repeat(17_000)}","amount":1}""".toByteArray()
        val shown = JSONObject(Redactor(emptyList()).body(body, body.size.toLong())!!)
        assertEquals("[redacted]", shown.getString("password"))
        assertEquals(1, shown.getInt("amount"))
    }

    @Test
    fun aRegisteredValueIsMaskedEscapedAndWhereTheCutSplitsIt() {
        val redactor = Redactor(listOf("ab/cd==", "a\"quote"))
        assertEquals("""{"a":"[redacted]",""", redactor.body("""{"a":"ab\/cd==",""".toByteArray()))
        assertEquals("[redacted]", JSONObject(redactor.body("""{"a":"a\"quote"}""".toByteArray())!!).getString("a"))
        assertEquals("""{"a":"[redacted]",""", redactor.body("""{"a":"a\"quote",""".toByteArray()))
        assertEquals("""{"[redacted]":"[redacted]","a":""", Redactor(listOf("password")).body("""{"password":"hunter2","a":""".toByteArray()))
        assertEquals("plain [redacted]... [cut at 16 KB]", redactor.body("plain ab/cd=".toByteArray(), 99))
    }

    @Test
    fun oneJsonValuePerLineShowsEveryLine() =
        assertEquals("{\"a\":1}\n{\"token\":\"[redacted]\"}", Redactor(emptyList()).body("{\"a\":1}\n{\"token\":\"s\"}".toByteArray()))

    @Test
    fun aBodyCutShortSaysSoWhenItsMaskMakesItFit() {
        val body = """{"token":"${"s".repeat(600)}","x":"${"y".repeat(20_000)}""".toByteArray().copyOf(Redactor.BODY_LIMIT + 1)
        assertTrue(Redactor(emptyList()).body(body)!!.endsWith("... [cut at 16 KB]"))
    }

    @Test
    fun aCutInsideACharacterIsStillText() {
        val shown = Redactor(emptyList()).body("ñ".repeat(10_000).toByteArray().copyOf(Redactor.BODY_LIMIT + 1))!!
        assertTrue(shown.take(40), shown.startsWith("ñññ") && !shown.contains('�'))
    }

    @Test
    fun aCallTheConnectionRefusesIsNotAFailedRequest() {
        val connection = open("/misuse")
        try {
            connection.outputStream
            fail("doOutput is false")
        } catch (expected: java.net.ProtocolException) {
            // The app's mistake, passed on; it may still send the request.
        }
        assertEquals(404, connection.responseCode)
        val listed = entries("/misuse").single()
        assertEquals(404, listed.getInt("status"))
        assertFalse(listed.has("error"))
    }

    @Test
    fun anHttpsConnectionStaysOneAndAWrappedOneIsNotWrappedAgain() {
        val secure = AgentDdpNetwork.wrap(URL("https://127.0.0.1:1/").openConnection() as HttpURLConnection)
        assertTrue(secure is HttpsURLConnection)
        assertSame(secure, AgentDdpNetwork.wrap(secure))
        val plain = open("/ok")
        assertFalse(plain is HttpsURLConnection)
        assertSame(plain, AgentDdpNetwork.wrap(plain))
    }

    private fun open(path: String) = AgentDdpNetwork.wrap(URL("http://127.0.0.1:${server.localPort}$path").openConnection() as HttpURLConnection)

    private fun entries(path: String): List<JSONObject> =
        NetworkLog.summaries().filter { it.getString("url").contains(":${server.localPort}$path") || it.getString("url").endsWith(path) }

    private fun entry(path: String): JSONObject = NetworkLog.entry(entries(path).last().getString("id"))!!

    companion object {
        private const val OK_BODY = """{"token":"abc","items":3}"""
        private const val LONG_BODY_BYTES = 20_000
        private lateinit var server: ServerSocket

        @BeforeClass @JvmStatic
        fun startServer() {
            server = ServerSocket(0)
            thread(isDaemon = true) {
                while (true) {
                    val client = try { server.accept() } catch (closed: IOException) { return@thread }
                    thread(isDaemon = true) { client.use(::answer) }
                }
            }
        }

        @AfterClass @JvmStatic
        fun stopServer() = server.close()

        /** One request per connection: the request line, the headers, a body by its Content-Length. */
        private fun answer(client: Socket) {
            val input = client.getInputStream().buffered()
            fun line() = generateSequence { input.read().takeIf { it >= 0 && it != '\n'.code } }.map(Int::toChar).joinToString("").trim()
            val requestLine = line()
            val headers = generateSequence { line().takeIf(String::isNotEmpty) }.toList()
            val length = headers.firstOrNull { it.startsWith("Content-Length", ignoreCase = true) }?.substringAfter(':')?.trim()?.toInt() ?: 0
            repeat(length) { input.read() }
            val path = requestLine.split(' ').getOrElse(1) { "" }.substringBefore('?')
            val (status, type, body) = when (path) {
                "/ok" -> Triple("200 OK", "application/json", OK_BODY)
                "/echo" -> Triple("200 OK", "text/plain", requestLine)
                "/long-json" -> Triple("200 OK", "application/json", """{"token":"RESPONSE-SECRET","note":"${"x".repeat(LONG_BODY_BYTES)}"}""")
                "/long", "/early" -> Triple("200 OK", "text/plain", "x".repeat(LONG_BODY_BYTES))
                else -> Triple("404 Not Found", "text/plain", "nope")
            }
            runCatching {
                client.getOutputStream().apply {
                    write("HTTP/1.1 $status\r\nContent-Type: $type\r\nContent-Length: ${body.length}\r\nConnection: close\r\n\r\n$body".toByteArray())
                    flush()
                }
            }
        }
    }
}
