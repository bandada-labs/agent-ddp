package dev.agentddp

import okhttp3.Call
import okhttp3.Connection
import okhttp3.EventListener
import okhttp3.Handshake
import okhttp3.Headers.Companion.toHeaders
import okhttp3.Interceptor
import okhttp3.OkHttpClient
import okhttp3.MediaType.Companion.toMediaTypeOrNull
import okhttp3.Protocol
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import okhttp3.Response
import okhttp3.ResponseBody.Companion.toResponseBody
import okhttp3.internal.connection.RealCall
import okio.Buffer
import org.json.JSONArray
import org.json.JSONObject
import org.json.JSONTokener
import java.io.IOException
import java.net.HttpURLConnection
import java.net.InetSocketAddress
import java.net.Proxy
import java.util.Collections
import java.util.WeakHashMap
import java.util.UUID
import javax.net.ssl.HttpsURLConnection

/**
 * What the app's Debug network decorator calls so `ddp net` can list requests. The app opts in from its
 * Debug composition root: add [AgentDdpInterceptor] to its OkHttp client, [wrap] each `HttpURLConnection` it opens,
 * or call [log] from its own port decorator. Everything is redacted before it is kept.
 */
object AgentDdpNetwork {
    /** Literal values (the app's dev secret, a test token) to replace with "[redacted]" wherever they show up. */
    fun redact(vararg values: String) = NetworkLog.redact(values.toList())

    /**
     * OkHttp's own phase events for `ddp net get` (`timing`): add it to the Debug client with
     * `eventListenerFactory(AgentDdpNetwork.timing)`, next to [AgentDdpInterceptor].
     */
    val timing: EventListener.Factory get() = CallTiming

    fun log(
        method: String, url: String, requestHeaders: Map<String, String>, requestBody: ByteArray?,
        status: Int?, responseHeaders: Map<String, String>, responseBody: ByteArray?, responseBytes: Long,
        error: String?, startedAtMillis: Long, durationMillis: Long,
    ) {
        NetworkLog.add(method, url, requestHeaders, requestBody, status, responseHeaders, responseBody,
            responseBytes, error, startedAtMillis, durationMillis)
    }

    /**
     * For an app on `HttpURLConnection`: `AgentDdpNetwork.wrap(url.openConnection() as HttpURLConnection)` gives the
     * same connection back, listed in `ddp net` once its answer or its failure is known. The app's own reads and
     * writes pass through unchanged; ddp never reads a body by itself. These requests are listed, not paused:
     * `net mock` and `net fail` reach OkHttp through [AgentDdpInterceptor] only.
     */
    fun wrap(connection: HttpURLConnection): HttpURLConnection = when (connection) {
        is ListedConnection, is ListedSecureConnection -> connection
        is HttpsURLConnection -> ListedSecureConnection(connection)
        else -> ListedConnection(connection)
    }
}

/**
 * OkHttp interceptor for the app's Debug client. Add it with `addInterceptor`, not `addNetworkInterceptor`: a client
 * can answer a request without sending it. Reads at most 16 KB of each response body, without consuming it.
 */
class AgentDdpInterceptor : Interceptor {
    override fun intercept(chain: Interceptor.Chain): Response {
        val request = chain.request()
        (chain.call() as? RealCall)?.let { AppClient.latest = it.client }
        val startedAt = System.currentTimeMillis()
        val asked = Fetch.Sent(request.url.toString(), request.method, request.headers.toMultimap().mapValues { it.value.joinToString() },
            request.body?.takeUnless { it.isOneShot() || it.isDuplex() }?.let { body -> Buffer().also(body::writeTo).readByteArray() })
        val decision = Fetch.pause(asked)
        val sent = (decision as? Fetch.Decision.Proceed)?.request ?: asked
        val response = try {
            when (decision) {
                is Fetch.Decision.Proceed -> chain.proceed(if (sent === asked) request else changed(request, asked, sent))
                is Fetch.Decision.Fulfill -> fulfilled(request, decision)
                is Fetch.Decision.Fail -> throw decision.error
            }
        } catch (error: Exception) {
            NetworkLog.add(sent.method, sent.url, sent.headers, sent.body, null, emptyMap(),
                null, 0, error.toString(), startedAt, System.currentTimeMillis() - startedAt, CallTiming.take(chain.call()))
            throw error
        }
        val peeked = response.peekBody(Redactor.BODY_LIMIT + 1L).bytes()
        NetworkLog.add(sent.method, sent.url, sent.headers, sent.body, response.code,
            response.headers.toMultimap().mapValues { it.value.joinToString() }, peeked,
            response.body?.contentLength()?.takeIf { it >= 0 } ?: peeked.size.toLong().takeIf { it <= Redactor.BODY_LIMIT }, null,
            startedAt, System.currentTimeMillis() - startedAt, CallTiming.take(chain.call()))
        return response
    }

    /** OkHttp rejects some changes (a GET with a body); the app sees that as a failed request, never a crash. */
    private fun changed(request: Request, asked: Fetch.Sent, sent: Fetch.Sent): Request = try {
        val body = if (sent.body === asked.body) request.body else sent.body?.toRequestBody(request.body?.contentType())
        request.newBuilder().url(sent.url).headers(sent.headers.toHeaders()).method(sent.method, body).build()
    } catch (invalid: IllegalArgumentException) {
        throw IOException(invalid.message, invalid)
    }

    private fun fulfilled(request: Request, answer: Fetch.Decision.Fulfill): Response {
        val contentType = answer.headers.entries.firstOrNull { it.key.equals("content-type", ignoreCase = true) }?.value
        return Response.Builder().request(request).protocol(Protocol.HTTP_1_1).code(answer.status).message("")
            .headers(answer.headers.toHeaders()).body(answer.body.toResponseBody(contentType?.toMediaTypeOrNull())).build()
    }
}

/**
 * `net.send`: a request sent with the app's own OkHttp client, so its interceptors add what they add (a token, a base
 * header) and [AgentDdpInterceptor] logs it and can pause it. Before the app sends a request, a plain client.
 */
// ponytail: the last client that sent a request wins. Name clients when an app has several that matter.
internal object AppClient {
    @Volatile var latest: OkHttpClient? = null

    fun send(params: JSONObject): JSONObject {
        val client = latest ?: OkHttpClient.Builder().addInterceptor(AgentDdpInterceptor()).build()
        val headers = params.optJSONObject("headers")?.let { given -> given.keys().asSequence().associateWith(given::getString) }.orEmpty()
        val contentType = headers.entries.firstOrNull { it.key.equals("content-type", ignoreCase = true) }?.value?.toMediaTypeOrNull()
        val body = if (params.has("body")) params.getString("body").toRequestBody(contentType) else null
        val request = try {
            Request.Builder().url(params.getString("url")).headers(headers.toHeaders()).method(params.optString("method", "GET"), body).build()
        } catch (invalid: IllegalArgumentException) {
            throw IllegalArgumentException("Bad request: ${invalid.message}", invalid)
        }
        client.newCall(request).execute().use { response ->
            val redactor = NetworkLog.redactor
            return JSONObject().put("status", response.code)
                .put("headers", JSONObject(redactor.headers(response.headers.toMultimap().mapValues { it.value.joinToString() })))
                .put("body", redactor.body(response.peekBody(Redactor.BODY_LIMIT + 1L).bytes()) ?: "")
        }
    }
}

internal object NetworkLog {
    private const val KEPT = 200
    private val entries = ArrayDeque<JSONObject>()
    private val watchers = mutableMapOf<UUID, (JSONObject) -> Boolean>()
    private var nextNumber = 1
    @Volatile var redactor = Redactor(emptyList())
        private set

    fun redact(values: List<String>) { redactor = Redactor(values) }

    fun add(
        method: String, url: String, requestHeaders: Map<String, String>, requestBody: ByteArray?,
        status: Int?, responseHeaders: Map<String, String>, responseBody: ByteArray?,
        /** Null when the answer did not say how long its body is. */
        responseBytes: Long?,
        error: String?, startedAtMillis: Long, durationMillis: Long, extra: JSONObject? = null,
        // For a caller that kept only the start of a long request body.
        requestBytes: Long = requestBody?.size?.toLong() ?: 0,
    ): String {
        val redactor = redactor
        val entry = JSONObject().put("type", "request").put("method", method).put("url", redactor.url(url))
            .put("startedAt", startedAtMillis).put("ms", durationMillis)
            .put("requestHeaders", JSONObject(redactor.headers(requestHeaders)))
            .put("requestBytes", requestBytes).put("responseBytes", responseBytes)
            .put("responseHeaders", JSONObject(redactor.headers(responseHeaders)))
        redactor.body(requestBody, requestBytes)?.let { entry.put("requestBody", it) }
        redactor.body(responseBody, responseBytes)?.let { entry.put("responseBody", it) }
        status?.let { entry.put("status", it) }
        error?.let { entry.put("error", redactor.text(it)) }
        extra?.keys()?.forEach { entry.put(it, extra.get(it)) }
        val current = synchronized(this) {
            entry.put("id", "n${nextNumber++}")
            entries.addLast(entry)
            while (entries.size > KEPT) entries.removeFirst()
            watchers.toMap()
        }
        val summary = summary(entry)
        current.filterValues { !it(summary) }.keys.forEach(::stopWatching)
        return entry.getString("id")
    }

    /**
     * The response body of an entry listed before the app read it (`HttpURLConnection`: ddp reads no body by itself).
     * `responseBytes` only when the whole body went by. The entry is replaced, never changed in place: a reader may
     * hold the old one.
     */
    fun amend(id: String, responseBody: ByteArray?, responseBytes: Long?) = synchronized(this) {
        val index = entries.indexOfFirst { it.optString("id") == id }
        if (index < 0) return@synchronized
        val amended = JSONObject(entries[index].toString())
        redactor.body(responseBody, responseBytes)?.let { amended.put("responseBody", it) }
        responseBytes?.let { amended.put("responseBytes", it) }
        entries[index] = amended
    }

    fun summaries(): List<JSONObject> = synchronized(this) { entries.map(::summary) }

    fun entry(id: String): JSONObject? = synchronized(this) { entries.firstOrNull { it.optString("id") == id } }

    fun watch(watcher: (JSONObject) -> Boolean): UUID = UUID.randomUUID().also { synchronized(this) { watchers[it] = watcher } }

    fun stopWatching(key: UUID) = synchronized(this) { watchers.remove(key) }

    private fun summary(entry: JSONObject) = JSONObject().apply {
        listOf("type", "id", "method", "url", "status", "ms", "responseBytes", "error", "startedAt")
            .filter(entry::has).forEach { put(it, entry.get(it)) }
    }
}

/**
 * Removes secrets before a request is kept: header and query names and JSON keys that look secret,
 * plus literal values the app registers (its dev secret). Bodies are cut at 16 KB.
 */
internal class Redactor(private val values: List<String>) {
    companion object {
        const val BODY_LIMIT = 16 * 1024
        const val MASK = "[redacted]"
        /** Fewer characters than this at a cut are as likely the start of any other word. */
        private const val SHOWN_OF_CUT_VALUE = 3
        private const val UNREADABLE = "[redacted from here: not valid JSON]"
        /** What servers put before JSON: a byte order mark, or a prefix that keeps a script tag from running it. */
        private val beforeJson = Regex("""^[\uFEFF\s]*(?:\)\]\}',?|while\s*\(1\);|for\s*\(;;\);)?\s*(?=[{\[])""")
        /** What JSON has outside its strings. A literal cut by the end of the text counts. */
        private val literals = Regex("""[{}\[\],:\s]+|-?[0-9][0-9.eE+-]*(?![\w'"])|(?:true|false|null)(?![\w'"])|(?:-|t|tr|tru|f|fa|fal|fals|n|nu|nul)$""")
        private val secretName = Regex("secret|token|key|password|attest|authorization|cookie", RegexOption.IGNORE_CASE)
        fun isSecret(name: String) = secretName.containsMatchIn(name)
    }

    /** The values the app registered, as they are and as JSON may write them (Android's escapes each `/`). */
    private val forms = values.filter { it.isNotEmpty() }.flatMap { value ->
        val escaped = value.replace("\\", "\\\\").replace("\"", "\\\"")
        listOf(value, escaped, value.replace("/", "\\/"), escaped.replace("/", "\\/"))
    }.distinct()

    fun text(text: String) = forms.fold(text) { result, form -> result.replace(form, MASK) }

    fun headers(headers: Map<String, String>) = headers.mapValues { (name, value) -> if (isSecret(name)) MASK else text(value) }

    fun url(url: String): String {
        val query = url.substringAfter('?', "").takeIf { it.isNotEmpty() } ?: return text(url)
        val cleaned = query.split('&').joinToString("&") { pair ->
            val name = pair.substringBefore('=')
            if (isSecret(name)) "$name=$MASK" else pair
        }
        return text(url.substringBefore('?') + "?" + cleaned)
    }

    /** [bytes] is the body or its start, [size] how long the whole is; not known, over [BODY_LIMIT] bytes are a start. */
    fun body(bytes: ByteArray?, size: Long? = null): String? {
        if (bytes == null || bytes.isEmpty()) return null
        val decoded = bytes.toString(Charsets.UTF_8)
        val isCut = if (size != null) size > bytes.size else bytes.size > BODY_LIMIT
        // The cut can fall inside a character, or inside a value that is not to be shown.
        val string = if (isCut) withoutCutValue(decoded.trimEnd('�')) else decoded
        if (string.contains('�')) return "<${bytes.size} bytes, not text>"
        val start = beforeJson.find(string)?.range?.last?.plus(1) ?: 0
        val json = runCatching {
            val tokener = JSONTokener(string.substring(start))
            // With more after it (a JSON value per line), the first value is not the body.
            tokener.nextValue().takeIf { tokener.nextClean() == '\u0000' }
        }.getOrNull()
        val cleaned = when {
            json is JSONObject || json is JSONArray -> redactJson(json).toString()
            // Cut, or not quite JSON: it does not parse, and its secrets are still not to be shown.
            string.getOrNull(start).let { it == '{' || it == '[' } -> redactJsonText(string.substring(start))
            else -> string
        }
        return cut(text(cleaned), isCut)
    }

    private fun withoutCutValue(text: String): String = forms.fold(text) { result, form ->
        val cutAt = (form.length - 1 downTo SHOWN_OF_CUT_VALUE + 1).firstOrNull { result.endsWith(form.take(it)) }
        if (cutAt == null) result else result.dropLast(cutAt) + MASK
    }

    /**
     * JSON text that does not parse, with the value after each secret name masked, up to where the text ends. Where it
     * stops being JSON (a quote too many, a name without quotes) nothing says any more what is a name and what a
     * value, so the rest is masked whole.
     */
    private fun redactJsonText(json: String): String {
        val result = StringBuilder()
        var at = 0
        while (at < json.length) {
            if (json[at] != '"') {
                val literal = literals.matchAt(json, at)?.value ?: return result.append(UNREADABLE).toString()
                result.append(literal)
                at += literal.length
                continue
            }
            val nameEnd = endOfString(json, at)
            val colon = skipSpace(json, nameEnd)
            val name = json.substring(at + 1, nameEnd).let { raw -> runCatching { JSONTokener("\"$raw").nextValue() as String }.getOrDefault(raw) }
            if (json.getOrNull(colon) == ':' && isSecret(name)) {
                result.append(json, at, nameEnd).append(json, nameEnd, colon + 1).append('"').append(MASK).append('"')
                at = endOfValue(json, skipSpace(json, colon + 1))
            } else {
                // A string that the next character does not end as JSON would: its quote was inside a value.
                if (!endsWell(json, nameEnd, ":,}]")) return result.append(UNREADABLE).toString()
                result.append(json, at, nameEnd)
                at = nameEnd
            }
            if (!endsWell(json, at, ":,}]")) return result.append(UNREADABLE).toString()
        }
        return result.toString()
    }

    private fun endsWell(json: String, from: Int, next: String): Boolean = json.getOrNull(skipSpace(json, from)).let { it == null || it in next }

    private fun skipSpace(json: String, from: Int): Int = (from until json.length).firstOrNull { !json[it].isWhitespace() } ?: json.length

    /** After the closing quote of the string that opens at [from], or the end of the text. */
    private fun endOfString(json: String, from: Int): Int {
        var at = from + 1
        while (at < json.length && json[at] != '"') at += if (json[at] == '\\') 2 else 1
        return minOf(at + 1, json.length)
    }

    private fun endOfValue(json: String, from: Int): Int {
        var depth = 0
        var at = from
        while (at < json.length) {
            when (json[at]) {
                '"' -> {
                    at = endOfString(json, at)
                    if (depth == 0) return at
                    continue
                }
                '{', '[' -> depth += 1
                '}', ']' -> {
                    if (depth == 0) return at
                    depth -= 1
                    if (depth == 0) return at + 1
                }
                ',' -> if (depth == 0) return at
            }
            at += 1
        }
        return json.length
    }

    private fun redactJson(value: Any?): Any? = when (value) {
        is JSONObject -> JSONObject().also { result ->
            value.keys().forEach { key -> result.put(key, if (isSecret(key)) MASK else redactJson(value.get(key))) }
        }
        is JSONArray -> JSONArray((0 until value.length()).map { redactJson(value.opt(it)) })
        is String -> text(value)
        else -> value
    }

    private fun cut(text: String, isCut: Boolean) =
        if (text.length <= BODY_LIMIT && !isCut) text else text.take(BODY_LIMIT) + "... [cut at 16 KB]"
}

/**
 * One call's phases from OkHttp's events, read by [AgentDdpInterceptor] when it logs the call. The interceptor runs
 * before the body is read, so there is no download phase.
 */
// ponytail: a call that sent more than one request (a redirect, a retry) gives no timing. Per-hop phases if needed.
internal object CallTiming : EventListener.Factory {
    private val calls: MutableMap<Call, Phases> = Collections.synchronizedMap(WeakHashMap())

    override fun create(call: Call): EventListener = Phases().also { calls[call] = it }

    fun take(call: Call): JSONObject? = calls.remove(call)?.fields()

    class Phases : EventListener() {
        private val at = HashMap<String, Long>()
        private var requests = 0
        private var protocol: String? = null

        private fun mark(name: String) = synchronized(this) { at[name] = System.nanoTime() }

        override fun dnsStart(call: Call, domainName: String) = mark("dnsStart")
        override fun dnsEnd(call: Call, domainName: String, inetAddressList: List<java.net.InetAddress>) = mark("dnsEnd")
        override fun connectStart(call: Call, inetSocketAddress: InetSocketAddress, proxy: Proxy) = mark("connectStart")
        override fun secureConnectStart(call: Call) = mark("tlsStart")
        override fun secureConnectEnd(call: Call, handshake: Handshake?) = mark("tlsEnd")
        override fun connectEnd(call: Call, inetSocketAddress: InetSocketAddress, proxy: Proxy, protocol: okhttp3.Protocol?) =
            mark("connectEnd")
        override fun requestHeadersStart(call: Call) = synchronized(this) { requests += 1 }
        override fun requestHeadersEnd(call: Call, request: Request) = mark("requestEnd")
        override fun requestBodyEnd(call: Call, byteCount: Long) = mark("requestEnd")
        override fun responseHeadersStart(call: Call) = mark("responseStart")
        override fun connectionAcquired(call: Call, connection: Connection) = synchronized(this) {
            protocol = connection.protocol().toString()
        }

        /** The phases in ms that OkHttp reported, its protocol and whether the connection was reused. */
        fun fields(): JSONObject? = synchronized(this) {
            if (requests != 1) return null
            fun milliseconds(start: String, end: String): Long? {
                val from = at[start] ?: return null
                val to = at[end] ?: return null
                return (to - from) / 1_000_000
            }
            // As on iOS: connect stops where TLS starts.
            val phases = mapOf(
                "dns" to milliseconds("dnsStart", "dnsEnd"),
                "connect" to milliseconds("connectStart", if ("tlsStart" in at) "tlsStart" else "connectEnd"),
                "tls" to milliseconds("tlsStart", "tlsEnd"),
                "wait" to milliseconds("requestEnd", "responseStart"),
            )
            JSONObject().put("timing", JSONObject(phases.filterValues { it != null }))
                .put("reused", "connectStart" !in at).put("protocol", protocol)
        }
    }
}
