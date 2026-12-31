package dev.natif

import android.net.Uri
import android.util.Log
import androidx.core.net.toFile
import java.io.IOException
import java.util.concurrent.TimeUnit
import okhttp3.Call
import okhttp3.Callback
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.MultipartBody
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.asRequestBody
import okhttp3.RequestBody.Companion.toRequestBody
import okhttp3.Response
import org.json.JSONArray
import org.json.JSONObject

object Network {
    private val http = OkHttpClient.Builder().callTimeout(30, TimeUnit.SECONDS).build()

    fun fetch(json: JSONObject, finish: (Int, ByteArray) -> Unit) {
        fun fail(error: Exception) {
            Log.w("natif", "Request failed", error)
            finish(0, "Could not connect to the server".encodeToByteArray())
        }
        try {
            val method = json.getString("method")
            val body = if (json.isNull("body")) null else json.getString("body")
            val empty = if (method in setOf("POST", "PUT", "PATCH")) "" else null
            val files = json.getJSONArray("files").items<JSONArray>()
            val form = MultipartBody.Builder().setType(MultipartBody.FORM)
            files.forEach {
                val file = Uri.parse(it.getString(1)).toFile()
                form.addFormDataPart(it.getString(0), file.name, file.asRequestBody("image/jpeg".toMediaType()))
            }
            if (body != null) form.addFormDataPart("data", null, body.toRequestBody("application/json".toMediaType()))
            val request = Request.Builder().url(json.getString("url"))
                .method(
                    method,
                    if (files.isEmpty()) (body ?: empty)?.encodeToByteArray()?.toRequestBody() else form.build(),
                )
            json.getJSONArray("headers").items<JSONArray>().forEach {
                request.header(it.getString(0), it.getString(1))
            }
            http.newCall(request.build()).enqueue(object : Callback {
                override fun onFailure(call: Call, e: IOException) = fail(e)
                override fun onResponse(call: Call, response: Response) = try {
                    finish(response.code, response.use { it.body!!.bytes() })
                } catch (error: IOException) {
                    fail(error)
                }
            })
        } catch (error: IllegalArgumentException) {
            fail(error)
        }
    }
}
