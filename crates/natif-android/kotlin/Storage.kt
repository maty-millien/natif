package dev.natif

import android.app.Application
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.AtomicFile
import android.util.Log
import java.io.File
import java.security.KeyStore
import java.security.MessageDigest
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

object Storage {
    var app: Application? = null

    @JvmStatic fun load(secret: Boolean, key: ByteArray): ByteArray? {
        val file = file(secret, key)
        if (!file.baseFile.exists()) return null
        return runCatching {
            val data = file.readFully()
            if (secret) cipher(Cipher.DECRYPT_MODE, data.copyOf(12)).doFinal(data, 12, data.size - 12) else data
        }.onFailure { Log.e("natif", "Could not read a saved value", it) }.getOrNull()
    }

    @JvmStatic fun save(secret: Boolean, key: ByteArray, value: ByteArray?) {
        val file = file(secret, key)
        if (value == null) return file.delete()
        runCatching {
            val data = if (secret) cipher(Cipher.ENCRYPT_MODE).run { iv + doFinal(value) } else value
            val stream = file.startWrite()
            stream.write(data)
            file.finishWrite(stream)
        }.onFailure { Log.e("natif", "Could not save a value", it) }
    }

    private fun file(secret: Boolean, key: ByteArray): AtomicFile {
        val folder = File(if (secret) app!!.noBackupFilesDir else app!!.filesDir, "natif").apply { mkdirs() }
        return AtomicFile(File(folder, MessageDigest.getInstance("SHA-256").digest(key).toHexString()))
    }

    private fun cipher(mode: Int, iv: ByteArray? = null): Cipher {
        val store = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        val key = store.getKey("natif", null) ?: newKey()
        return Cipher.getInstance("AES/GCM/NoPadding").apply { init(mode, key, iv?.let { GCMParameterSpec(128, it) }) }
    }

    private fun newKey(): SecretKey {
        val purposes = KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT
        val spec = KeyGenParameterSpec.Builder("natif", purposes)
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .build()
        return KeyGenerator.getInstance("AES", "AndroidKeyStore").apply { init(spec) }.generateKey()
    }
}
