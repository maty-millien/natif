package dev.natif

import android.app.Application
import android.util.Base64
import android.util.Log
import coil3.ImageLoader
import coil3.SingletonImageLoader
import coil3.network.okhttp.OkHttpNetworkFetcherFactory
import java.io.IOException
import java.io.InterruptedIOException
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.TimeUnit
import okhttp3.Call
import okhttp3.Callback
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.MediaType.Companion.toMediaTypeOrNull
import okhttp3.MultipartBody
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody
import okhttp3.RequestBody.Companion.asRequestBody
import okhttp3.RequestBody.Companion.toRequestBody
import okhttp3.Response
import org.json.JSONArray
import org.json.JSONObject

object Network {
    private val http = OkHttpClient()
    private val calls = ConcurrentHashMap<Int, Call>()

    fun prepareImages(app: Application) {
        val client = http.newBuilder().addNetworkInterceptor { chain ->
            val (first, now) = chain.call().request() to chain.request()
            val isSame = with(first.url) { host == now.url.host && port == now.url.port && scheme == now.url.scheme }
            val next = now.newBuilder()
            if (!isSame) first.headers.names().forEach(next::removeHeader)
            chain.proceed(next.build())
        }.build()
        val loader = ImageLoader.Builder(app).components { add(OkHttpNetworkFetcherFactory(callFactory = { client })) }.build()
        SingletonImageLoader.setSafe { loader }
    }

    fun fetch(id: Int, json: JSONObject, finish: (Int, ByteArray, ByteArray) -> Unit) {
        fun fail(error: Exception) {
            Log.w("natif", "Request failed", error)
            val reason = if (error is InterruptedIOException) "timeout" else "Could not connect to the server"
            finish(0, ByteArray(0), reason.encodeToByteArray())
        }
        try {
            val request = Request.Builder().url(json.getString("url")).method(json.getString("method"), body(json))
            json.getJSONArray("headers").items<JSONArray>().forEach {
                request.header(it.getString(0), it.getString(1))
            }
            val limit = json.getLong("timeout")
            val client = http.newBuilder()
                .connectTimeout(limit, TimeUnit.MILLISECONDS)
                .readTimeout(limit, TimeUnit.MILLISECONDS)
                .writeTimeout(limit, TimeUnit.MILLISECONDS)
                .build()
            val call = client.newCall(request.build())
            calls[id] = call
            call.enqueue(object : Callback {
                override fun onFailure(call: Call, e: IOException) {
                    if (calls.remove(id) != null) fail(e)
                }

                override fun onResponse(call: Call, response: Response) {
                    val body = try {
                        response.use { it.body!!.bytes() }
                    } catch (error: IOException) {
                        return onFailure(call, error)
                    }
                    val headers = response.headers.map { (name, value) -> JSONArray(listOf(name.lowercase(), value)) }
                    if (calls.remove(id) != null) finish(response.code, "${JSONArray(headers)}".encodeToByteArray(), body)
                }
            })
        } catch (error: IllegalArgumentException) {
            fail(error)
        }
    }

    fun abort(id: Int) {
        calls.remove(id)?.cancel()
    }

    private fun body(json: JSONObject): RequestBody? {
        val content = json.optJSONObject("body")?.let {
            when {
                it.has("Text") -> it.getString("Text").encodeToByteArray().toRequestBody()
                it.has("Base64") -> Base64.decode(it.getString("Base64"), Base64.DEFAULT).toRequestBody()
                else -> Files.file(it.getString("File")).asRequestBody()
            }
        }
        val files = json.getJSONArray("files").items<JSONObject>()
        if (files.isEmpty()) {
            val needed = json.getString("method") in setOf("POST", "PUT", "PATCH", "PROPPATCH", "REPORT")
            return content ?: if (needed) ByteArray(0).toRequestBody() else null
        }
        val form = MultipartBody.Builder().setType(MultipartBody.FORM)
        files.forEach {
            val file = Files.file(it.getString("address")).asRequestBody(it.getString("kind").toMediaTypeOrNull())
            form.addFormDataPart(it.getString("field"), it.getString("name"), file)
        }
        json.optJSONObject("body")?.text("Text")?.let {
            form.addFormDataPart("data", null, it.toRequestBody("application/json".toMediaType()))
        }
        return form.build()
    }
}
