package dev.agentddp

import java.io.ByteArrayOutputStream
import java.io.FilterInputStream
import java.io.FilterOutputStream
import java.io.IOException
import java.io.InputStream
import java.io.OutputStream
import java.net.HttpURLConnection
import java.net.ProtocolException
import java.net.URL
import java.security.Permission
import java.security.Principal
import java.security.cert.Certificate
import java.util.IdentityHashMap
import javax.net.ssl.HostnameVerifier
import javax.net.ssl.HttpsURLConnection
import javax.net.ssl.SSLSocketFactory

/**
 * What [AgentDdpNetwork.wrap] returns for a plain `http:` connection. Every call goes to the app's own connection;
 * the ones that send the request or read its answer also tell the [ConnectionRecorder]. Getters the platform builds
 * on `getHeaderField(name)` (content length, type, dates) are left to it, so they pass through here too.
 */
// The same delegates as in ListedSecureConnection: the two have no common parent to hold them, since a caller may
// cast an `https:` connection to HttpsURLConnection.
internal class ListedConnection(private val connection: HttpURLConnection) : HttpURLConnection(connection.url) {
    private val recorder = ConnectionRecorder(connection)

    override fun connect() = recorder.sending { connection.connect() }
    override fun disconnect() = connection.disconnect()
    override fun usingProxy() = connection.usingProxy()
    override fun getURL(): URL = connection.url
    override fun getPermission(): Permission? = connection.permission
    override fun toString() = connection.toString()

    override fun getOutputStream(): OutputStream = recorder.sent(recorder.sending { connection.outputStream })
    override fun getInputStream(): InputStream = recorder.received(recorder.answering { connection.inputStream })
    // On Android this sends the request when nothing has yet, unlike the JDK's own.
    override fun getErrorStream(): InputStream? = recorder.answering { connection.errorStream }?.let(recorder::received)
    override fun getResponseCode() = recorder.answering { connection.responseCode }
    override fun getResponseMessage(): String? = recorder.answering { connection.responseMessage }
    override fun getHeaderField(name: String?): String? = recorder.answering { connection.getHeaderField(name) }
    override fun getHeaderField(index: Int): String? = recorder.answering { connection.getHeaderField(index) }
    override fun getHeaderFieldKey(index: Int): String? = recorder.answering { connection.getHeaderFieldKey(index) }
    override fun getHeaderFields(): Map<String, List<String>> = recorder.answering { connection.headerFields }

    override fun setRequestMethod(method: String?) { connection.requestMethod = method }
    override fun getRequestMethod(): String = connection.requestMethod
    override fun setRequestProperty(name: String?, value: String?) = connection.setRequestProperty(name, value)
    override fun addRequestProperty(name: String?, value: String?) = connection.addRequestProperty(name, value)
    override fun getRequestProperty(name: String?): String? = connection.getRequestProperty(name)
    override fun getRequestProperties(): Map<String, List<String>> = connection.requestProperties
    override fun setFixedLengthStreamingMode(length: Int) = connection.setFixedLengthStreamingMode(length)
    override fun setFixedLengthStreamingMode(length: Long) = connection.setFixedLengthStreamingMode(length)
    override fun setChunkedStreamingMode(length: Int) = connection.setChunkedStreamingMode(length)
    override fun setInstanceFollowRedirects(follow: Boolean) { connection.instanceFollowRedirects = follow }
    override fun getInstanceFollowRedirects() = connection.instanceFollowRedirects
    override fun setConnectTimeout(milliseconds: Int) { connection.connectTimeout = milliseconds }
    override fun getConnectTimeout() = connection.connectTimeout
    override fun setReadTimeout(milliseconds: Int) { connection.readTimeout = milliseconds }
    override fun getReadTimeout() = connection.readTimeout
    override fun setDoInput(input: Boolean) { connection.doInput = input }
    override fun getDoInput() = connection.doInput
    override fun setDoOutput(output: Boolean) { connection.doOutput = output }
    override fun getDoOutput() = connection.doOutput
    override fun setUseCaches(caches: Boolean) { connection.useCaches = caches }
    override fun getUseCaches() = connection.useCaches
    override fun setAllowUserInteraction(allowed: Boolean) { connection.allowUserInteraction = allowed }
    override fun getAllowUserInteraction() = connection.allowUserInteraction
    override fun setIfModifiedSince(time: Long) { connection.ifModifiedSince = time }
    override fun getIfModifiedSince() = connection.ifModifiedSince
}

/** What [AgentDdpNetwork.wrap] returns for an `https:` connection: [ListedConnection], and its TLS side. */
internal class ListedSecureConnection(private val connection: HttpsURLConnection) : HttpsURLConnection(connection.url) {
    private val recorder = ConnectionRecorder(connection)

    override fun connect() = recorder.sending { connection.connect() }
    override fun disconnect() = connection.disconnect()
    override fun usingProxy() = connection.usingProxy()
    override fun getURL(): URL = connection.url
    override fun getPermission(): Permission? = connection.permission
    override fun toString() = connection.toString()

    override fun getOutputStream(): OutputStream = recorder.sent(recorder.sending { connection.outputStream })
    override fun getInputStream(): InputStream = recorder.received(recorder.answering { connection.inputStream })
    // On Android this sends the request when nothing has yet, unlike the JDK's own.
    override fun getErrorStream(): InputStream? = recorder.answering { connection.errorStream }?.let(recorder::received)
    override fun getResponseCode() = recorder.answering { connection.responseCode }
    override fun getResponseMessage(): String? = recorder.answering { connection.responseMessage }
    override fun getHeaderField(name: String?): String? = recorder.answering { connection.getHeaderField(name) }
    override fun getHeaderField(index: Int): String? = recorder.answering { connection.getHeaderField(index) }
    override fun getHeaderFieldKey(index: Int): String? = recorder.answering { connection.getHeaderFieldKey(index) }
    override fun getHeaderFields(): Map<String, List<String>> = recorder.answering { connection.headerFields }

    override fun setRequestMethod(method: String?) { connection.requestMethod = method }
    override fun getRequestMethod(): String = connection.requestMethod
    override fun setRequestProperty(name: String?, value: String?) = connection.setRequestProperty(name, value)
    override fun addRequestProperty(name: String?, value: String?) = connection.addRequestProperty(name, value)
    override fun getRequestProperty(name: String?): String? = connection.getRequestProperty(name)
    override fun getRequestProperties(): Map<String, List<String>> = connection.requestProperties
    override fun setFixedLengthStreamingMode(length: Int) = connection.setFixedLengthStreamingMode(length)
    override fun setFixedLengthStreamingMode(length: Long) = connection.setFixedLengthStreamingMode(length)
    override fun setChunkedStreamingMode(length: Int) = connection.setChunkedStreamingMode(length)
    override fun setInstanceFollowRedirects(follow: Boolean) { connection.instanceFollowRedirects = follow }
    override fun getInstanceFollowRedirects() = connection.instanceFollowRedirects
    override fun setConnectTimeout(milliseconds: Int) { connection.connectTimeout = milliseconds }
    override fun getConnectTimeout() = connection.connectTimeout
    override fun setReadTimeout(milliseconds: Int) { connection.readTimeout = milliseconds }
    override fun getReadTimeout() = connection.readTimeout
    override fun setDoInput(input: Boolean) { connection.doInput = input }
    override fun getDoInput() = connection.doInput
    override fun setDoOutput(output: Boolean) { connection.doOutput = output }
    override fun getDoOutput() = connection.doOutput
    override fun setUseCaches(caches: Boolean) { connection.useCaches = caches }
    override fun getUseCaches() = connection.useCaches
    override fun setAllowUserInteraction(allowed: Boolean) { connection.allowUserInteraction = allowed }
    override fun getAllowUserInteraction() = connection.allowUserInteraction
    override fun setIfModifiedSince(time: Long) { connection.ifModifiedSince = time }
    override fun getIfModifiedSince() = connection.ifModifiedSince
    override fun getCipherSuite(): String? = connection.cipherSuite
    override fun getLocalCertificates(): Array<Certificate>? = connection.localCertificates
    override fun getServerCertificates(): Array<Certificate>? = connection.serverCertificates
    override fun getPeerPrincipal(): Principal? = connection.peerPrincipal
    override fun getLocalPrincipal(): Principal? = connection.localPrincipal
    override fun setHostnameVerifier(verifier: HostnameVerifier?) { connection.hostnameVerifier = verifier }
    override fun getHostnameVerifier(): HostnameVerifier? = connection.hostnameVerifier
    override fun setSSLSocketFactory(factory: SSLSocketFactory?) { connection.sslSocketFactory = factory }
    override fun getSSLSocketFactory(): SSLSocketFactory? = connection.sslSocketFactory
}

/**
 * Lists one `HttpURLConnection` request in `ddp net`. The entry is added when the status is known, or when the
 * request fails; the response body is added to it when the app has read it, since ddp reads no body by itself.
 * `ms` is the time to the status. Runs on the app's own network thread.
 */
// ponytail: a request the app starts and then drops without asking for its answer is not listed.
internal class ConnectionRecorder(private val connection: HttpURLConnection) {
    private val asked = connection.url.toString()
    private var startedAt = 0L
    private var requestHeaders = emptyMap<String, String>()
    private val sentBody = KeptBytes()
    private var listed = false
    private var entry: String? = null
    private val readBody = KeptBytes()
    private val streams = IdentityHashMap<Any, Any>()

    /** A call that may send the request and reads no answer: `connect`, opening the request body. */
    fun <T> sending(call: () -> T): T {
        val isFirst = starting()
        return try {
            call()
        } catch (misuse: ProtocolException) {
            // The call was wrong (a body on a GET), and no failed request. Where it did not connect, the app may still
            // add headers; Android connects first, and its headers cannot be read again.
            if (isFirst && runCatching { connection.requestProperties }.isSuccess) synchronized(this) { startedAt = 0L }
            throw misuse
        } catch (error: IOException) {
            failed(error)
            throw error
        }
    }

    /**
     * A call that needs the answer. `HttpURLConnection`'s header getters hide a failure and give null, and its body
     * stream throws on a 404 that did come back, so the connection's own status decides which one it was.
     */
    fun <T> answering(call: () -> T): T {
        starting()
        val result = try {
            call()
        } catch (error: IOException) {
            answeredOrFailed(error)
            throw error
        }
        answeredOrFailed(null)
        return result
    }

    @Synchronized fun sent(stream: OutputStream): OutputStream =
        streams.getOrPut(stream) { CountedOutput(stream, sentBody) } as OutputStream

    @Synchronized fun received(stream: InputStream): InputStream =
        streams.getOrPut(stream) { CountedInput(stream, readBody, ::bodyRead) } as InputStream

    /** The request's headers can be read only until it is sent. True for the first call that may send it. */
    @Synchronized private fun starting(): Boolean {
        if (startedAt != 0L) return false
        startedAt = System.currentTimeMillis()
        requestHeaders = runCatching { connection.requestProperties.mapValues { it.value.joinToString() } }.getOrDefault(emptyMap())
        return true
    }

    @Synchronized private fun answeredOrFailed(thrown: IOException?) {
        if (listed) return
        // The answer is in already, or its failure is: this sends nothing new.
        val status = try {
            connection.responseCode
        } catch (error: IOException) {
            return failed(thrown ?: error)
        }
        if (status < 0) return failed(thrown ?: IOException("the answer is not valid HTTP"))
        listed = true
        val headers = connection.headerFields.orEmpty().filterKeys { it != null }.mapValues { it.value.joinToString() }
        entry = NetworkLog.add(connection.requestMethod, asked, requestHeaders, sentBody.bytes(), status, headers, null,
            connection.contentLengthLong.takeIf { it >= 0 }, null, startedAt, System.currentTimeMillis() - startedAt,
            requestBytes = sentBody.count)
    }

    @Synchronized private fun failed(error: IOException) {
        if (listed) return
        listed = true
        NetworkLog.add(connection.requestMethod, asked, requestHeaders, sentBody.bytes(), null, emptyMap(), null, 0,
            error.toString(), startedAt, System.currentTimeMillis() - startedAt, requestBytes = sentBody.count)
    }

    /**
     * The size only for a body read to its end: a stream closed early says nothing about the rest. The bytes of every
     * stream together: Android gives a new one at each `getInputStream`, which starts where the one before ended.
     */
    @Synchronized private fun bodyRead(toTheEnd: Boolean) {
        entry?.let { NetworkLog.amend(it, readBody.bytes(), readBody.count.takeIf { toTheEnd }) }
    }
}

/** The start of a body that passes by, as much as `ddp net get` shows (and one byte, so the cut shows), and its size. */
internal class KeptBytes {
    private val kept = ByteArrayOutputStream()
    var count = 0L
        private set
    val full get() = kept.size() > Redactor.BODY_LIMIT

    fun add(bytes: ByteArray, offset: Int, length: Int) {
        count += length
        val room = Redactor.BODY_LIMIT + 1 - kept.size()
        if (room > 0) kept.write(bytes, offset, minOf(room, length))
    }

    fun bytes(): ByteArray? = kept.toByteArray().takeIf { it.isNotEmpty() }
}

private class CountedOutput(stream: OutputStream, private val body: KeptBytes) : FilterOutputStream(stream) {
    override fun write(byte: Int) {
        out.write(byte)
        body.add(byteArrayOf(byte.toByte()), 0, 1)
    }

    // FilterOutputStream would write it byte by byte.
    override fun write(bytes: ByteArray, offset: Int, length: Int) {
        out.write(bytes, offset, length)
        body.add(bytes, offset, length)
    }
}

/**
 * The response body as the app reads it. It tells once: at the end of the body, or at a close after as much went by as
 * ddp keeps. A body closed before either is not kept: its start alone would read as the whole of it.
 */
private class CountedInput(stream: InputStream, private val body: KeptBytes, private val bodyRead: (Boolean) -> Unit) : FilterInputStream(stream) {
    private var told = false

    override fun read(): Int {
        val byte = super.read()
        if (byte < 0) tell(toTheEnd = true) else body.add(byteArrayOf(byte.toByte()), 0, 1)
        return byte
    }

    override fun read(bytes: ByteArray, offset: Int, length: Int): Int {
        val count = super.read(bytes, offset, length)
        if (count < 0) tell(toTheEnd = true) else body.add(bytes, offset, count)
        return count
    }

    /** Skipped bytes are read, so what is kept has no hole. */
    override fun skip(count: Long): Long {
        val scratch = ByteArray(minOf(count, 8192L).coerceAtLeast(0).toInt())
        var skipped = 0L
        while (skipped < count) {
            val passed = read(scratch, 0, minOf(scratch.size.toLong(), count - skipped).toInt())
            if (passed <= 0) break
            skipped += passed
        }
        return skipped
    }

    // A reset would count the same bytes twice.
    override fun markSupported() = false
    override fun mark(limit: Int) = Unit
    override fun reset(): Unit = throw IOException("mark/reset not supported")

    override fun close() {
        try {
            super.close()
        } finally {
            if (body.full) tell(toTheEnd = false)
        }
    }

    private fun tell(toTheEnd: Boolean) {
        if (told) return
        told = true
        bodyRead(toTheEnd)
    }
}
