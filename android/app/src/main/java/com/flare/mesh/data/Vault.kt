package com.flare.mesh.data

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import com.flare.mesh.util.Constants
import java.io.File
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * Small secrets in files, encrypted with a key in the Android Keystore. That key
 * cannot leave the phone, so a copy of the files is useless.
 */
class Vault(context: Context) {
    private val folder = context.noBackupFilesDir

    fun read(name: String): ByteArray? {
        val file = File(folder, name)
        if (!file.exists()) return null
        val stored = file.readBytes()
        require(stored.size > IV_BYTES) { "the stored secret is damaged" }
        val key = checkNotNull(key()) { "the key for the data is not on this phone" }
        val cipher = Cipher.getInstance(CIPHER)
        cipher.init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(TAG_BITS, stored, 0, IV_BYTES))
        cipher.updateAAD(name.toByteArray())
        return cipher.doFinal(stored, IV_BYTES, stored.size - IV_BYTES)
    }

    fun write(name: String, secret: ByteArray) {
        val cipher = Cipher.getInstance(CIPHER)
        cipher.init(Cipher.ENCRYPT_MODE, key() ?: newKey())
        cipher.updateAAD(name.toByteArray())
        val bytes = cipher.iv + cipher.doFinal(secret)
        // Write beside, then rename: a crash must not leave half a secret.
        val draft = File(folder, "$name.new")
        draft.outputStream().use {
            it.write(bytes)
            it.fd.sync()
        }
        check(draft.renameTo(File(folder, name))) { "cannot store the secret" }
    }

    fun delete(name: String) {
        val file = File(folder, name)
        check(!file.exists() || file.delete()) { "cannot delete the secret" }
    }

    /** Without the Keystore key, all stored secrets are unreadable at once. */
    fun destroyKey() = keystore().deleteEntry(Constants.KEYSTORE_ALIAS)

    private fun keystore() = KeyStore.getInstance(PROVIDER).apply { load(null) }

    private fun key() = keystore().getKey(Constants.KEYSTORE_ALIAS, null) as SecretKey?

    private fun newKey(): SecretKey {
        val purposes = KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT
        val settings = KeyGenParameterSpec.Builder(Constants.KEYSTORE_ALIAS, purposes)
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .setKeySize(KEY_BITS)
            .build()
        return KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, PROVIDER)
            .apply { init(settings) }
            .generateKey()
    }

    private companion object {
        const val PROVIDER = "AndroidKeyStore"
        const val CIPHER = "AES/GCM/NoPadding"
        const val KEY_BITS = 256
        const val IV_BYTES = 12
        const val TAG_BITS = 128
    }
}
