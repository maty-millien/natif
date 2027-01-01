package dev.natif

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Intent
import android.net.Uri
import android.provider.OpenableColumns
import android.util.Base64
import android.util.Log
import android.webkit.MimeTypeMap
import androidx.core.content.FileProvider
import androidx.core.net.toFile
import java.io.File
import java.io.IOException
import java.util.UUID
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject

object Files {
    private val app get() = Device.app
    private val folder get() = File(app.filesDir, "files")
    private val inOrder = Dispatchers.IO.limitedParallelism(1)
    val picked get() = File(app.cacheDir, "picked")

    fun file(address: String) =
        if (address.startsWith("app:")) File(folder, address.removePrefix("app:")) else Uri.parse(address).toFile()

    fun disk(id: Int, action: String, data: Any) = Device.reply(id) {
        withContext(inOrder) {
            try {
                run(action, data)
            } catch (error: IOException) {
                Log.w("natif", "A file action failed", error)
                throw Refusal("The file could not be read or written")
            }
        }
    }

    private fun run(action: String, data: Any): String {
        val fields = data as? JSONObject ?: JSONObject()
        when (action) {
            "Read" -> return Base64.encodeToString(existing(data as String).readBytes(), Base64.NO_WRAP)
            "List" -> {
                val names = if (data == "") folder.list().orEmpty().toList() else existing(data as String).list()?.toList()
                val inside = names ?: throw Refusal("missing")
                return JSONArray(inside.sorted().map { if (File(folder, "$data/$it").isDirectory) "$it/" else it }).toString()
            }
            "Write" -> replace(fields.getString("path")) {
                it.writeBytes(Base64.decode(fields.getString("base64"), Base64.DEFAULT))
            }
            "Import" -> {
                val address = fields.getString("address")
                if (!file(address).exists()) throw Refusal("missing")
                replace(fields.getString("path")) { file(address).copyTo(it) }
            }
            "Move" -> move(existing(fields.getString("from")), fields.getString("to"))
            "Delete" -> if (!existing(data as String).deleteRecursively()) throw IOException("Could not delete $data")
        }
        return ""
    }

    private fun existing(path: String) = File(folder, path).also { if (!it.exists()) throw Refusal("missing") }

    private fun replace(path: String, write: (File) -> Unit) {
        val draft = File(app.cacheDir, "${UUID.randomUUID()}")
        try {
            write(draft)
            move(draft, path)
        } finally {
            draft.delete()
        }
    }

    private fun move(from: File, path: String) {
        val to = File(folder, path)
        to.parentFile!!.mkdirs()
        if (!from.renameTo(to)) throw IOException("Could not write $path")
    }

    fun pick(id: Int, wanted: JSONObject) = Device.reply(id) {
        val kinds = wanted.getJSONArray("kinds").items<String>().ifEmpty { listOf("*/*") }.toTypedArray()
        val many = wanted.getBoolean("many")
        val chosen = Device.launch({ if (many) documents else document }, kinds) as List<*>
        if (chosen.isEmpty()) throw Refusal("cancelled")
        withContext(Dispatchers.IO) { JSONArray(chosen.map { describe(it as Uri) }).toString() }
    }

    private fun describe(uri: Uri): JSONObject {
        val columns = arrayOf(OpenableColumns.DISPLAY_NAME)
        val name = app.contentResolver.query(uri, columns, null, null, null)?.use { if (it.moveToFirst()) it.getString(0) else null }
        val file = keep(uri, name?.substringAfterLast('/')?.ifEmpty { null } ?: "file")
        return JSONObject(
            mapOf(
                "name" to file.name,
                "address" to Uri.fromFile(file).toString(),
                "kind" to (app.contentResolver.getType(uri) ?: "application/octet-stream"),
                "size" to file.length(),
            ),
        )
    }

    private fun keep(uri: Uri, name: String): File {
        val file = File(picked, "${UUID.randomUUID()}/$name")
        file.parentFile!!.mkdirs()
        val source = app.contentResolver.openInputStream(uri) ?: throw Refusal("unavailable")
        source.use { from -> file.outputStream().use { from.copyTo(it) } }
        return file
    }

    private fun lend(address: String): Uri {
        val file = file(address)
        if (!file.exists()) throw Refusal("unavailable")
        return FileProvider.getUriForFile(app, "${app.packageName}.natif", file)
    }

    fun share(id: Int, content: JSONObject) = Device.reply(id) {
        val files = ArrayList(content.getJSONArray("files").items<String>().map(::lend))
        val text = listOfNotNull(content.text("text"), content.text("link")).joinToString("\n")
        val kinds = files.map { app.contentResolver.getType(it) }.distinct()
        val send = Intent(if (files.size > 1) Intent.ACTION_SEND_MULTIPLE else Intent.ACTION_SEND)
        send.type = if (files.isEmpty()) "text/plain" else kinds.singleOrNull() ?: "*/*"
        if (text.isNotEmpty()) send.putExtra(Intent.EXTRA_TEXT, text)
        if (files.size > 1) send.putParcelableArrayListExtra(Intent.EXTRA_STREAM, files)
        if (files.size == 1) send.putExtra(Intent.EXTRA_STREAM, files[0])
        if (files.isNotEmpty()) {
            send.clipData = ClipData.newRawUri(null, files[0]).apply { files.drop(1).forEach { addItem(ClipData.Item(it)) } }
            send.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        }
        Device.show(Intent.createChooser(send, null))
    }

    private val clipboard get() = app.getSystemService(ClipboardManager::class.java)

    fun copy(id: Int, kind: String, content: String) = Device.reply(id) {
        clipboard.setPrimaryClip(
            if (kind == "Text") ClipData.newPlainText(null, content) else ClipData.newUri(app.contentResolver, null, lend(content)),
        )
        ""
    }

    fun paste(id: Int) = Device.reply(id) {
        val item = clipboard.primaryClip?.getItemAt(0)
        val image = item?.uri?.let { uri -> app.contentResolver.getType(uri)?.takeIf { it.startsWith("image/") } }
        val text = item?.text ?: item?.uri
        when {
            image != null -> withContext(Dispatchers.IO) {
                val end = MimeTypeMap.getSingleton().getExtensionFromMimeType(image) ?: "image"
                JSONObject(mapOf("Image" to Uri.fromFile(keep(item.uri, "image.$end")).toString())).toString()
            }
            text != null -> JSONObject(mapOf("Text" to text.toString())).toString()
            else -> "null"
        }
    }
}
