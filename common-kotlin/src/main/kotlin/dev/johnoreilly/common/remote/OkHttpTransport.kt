package dev.johnoreilly.common.remote

import kotlinx.coroutines.suspendCancellableCoroutine
import okhttp3.Call
import okhttp3.Callback
import okhttp3.Headers
import okhttp3.MediaType.Companion.toMediaTypeOrNull
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import okhttp3.Response
import uniffi.peopleinspace.CoreException
import uniffi.peopleinspace.HttpHeader
import uniffi.peopleinspace.HttpMethod
import uniffi.peopleinspace.HttpRequest
import uniffi.peopleinspace.HttpResponse
import uniffi.peopleinspace.HttpTransport
import java.io.IOException
import java.util.concurrent.TimeUnit
import kotlin.coroutines.resume
import kotlin.coroutines.resumeWithException

/**
 * Moves bytes for the Rust core and nothing more: the core owns headers, the deadline,
 * retries and decoding. OkHttp keeps TLS, the system proxy, the network security config
 * and the Network Inspector. Build [client] with `retryOnConnectionFailure(false)` so the
 * only retries are the core's.
 */
public class OkHttpTransport(private val client: OkHttpClient) : HttpTransport {

    override suspend fun send(request: HttpRequest): HttpResponse = suspendCancellableCoroutine { cont ->
        val call = client.newBuilder()
            .callTimeout(request.timeoutMs.toLong(), TimeUnit.MILLISECONDS)
            .build()
            .newCall(request.toOkHttp())
        // The core drops its future on timeout or cancellation; that cancels this coroutine and the call.
        cont.invokeOnCancellation { call.cancel() }
        call.enqueue(object : Callback {
            override fun onFailure(call: Call, e: IOException) {
                cont.resumeWithException(CoreException.Network(e.message ?: e.toString()))
            }

            override fun onResponse(call: Call, response: Response) {
                val result = runCatching { response.use { it.toCore() } }
                result.fold(cont::resume) { e ->
                    cont.resumeWithException(CoreException.Network(e.message ?: e.toString()))
                }
            }
        })
    }

    private fun HttpRequest.toOkHttp(): Request {
        val headers = Headers.Builder().apply { this@toOkHttp.headers.forEach { add(it.name, it.value) } }.build()
        val contentType = headers["Content-Type"]?.toMediaTypeOrNull()
        val requestBody = body?.toRequestBody(contentType)
            ?: if (method == HttpMethod.POST || method == HttpMethod.PUT) ByteArray(0).toRequestBody(contentType) else null
        return Request.Builder()
            .url(url)
            .headers(headers)
            .method(method.name, requestBody)
            .build()
    }

    private fun Response.toCore() = HttpResponse(
        status = code.toUShort(),
        headers = headers.map { (name, value) -> HttpHeader(name, value) },
        body = body.bytes(),
    )
}
