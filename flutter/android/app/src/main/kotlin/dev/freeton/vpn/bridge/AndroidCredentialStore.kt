package dev.freeton.vpn.bridge

import android.content.Context
import android.content.SharedPreferences
import androidx.security.crypto.EncryptedSharedPreferences
import androidx.security.crypto.MasterKey
import java.security.MessageDigest

/**
 * Hardware-backed credential store using Android Keystore (AES-256-GCM).
 * Never logs credential keys or secret values.
 */
class AndroidCredentialStore(context: Context) {
    private val prefs: SharedPreferences by lazy {
        val masterKey = MasterKey.Builder(context.applicationContext)
            .setKeyScheme(MasterKey.KeyScheme.AES256_GCM)
            .build()
        EncryptedSharedPreferences.create(
            context.applicationContext,
            PREFS_NAME,
            masterKey,
            EncryptedSharedPreferences.PrefKeyEncryptionScheme.AES256_SIV,
            EncryptedSharedPreferences.PrefValueEncryptionScheme.AES256_GCM,
        )
    }

    fun get(service: String, username: String): String? {
        return runCatching { prefs.getString(keyFor(service, username), null) }.getOrNull()
    }

    fun set(service: String, username: String, value: String): Boolean {
        return runCatching {
            prefs.edit().putString(keyFor(service, username), value).commit()
        }.getOrDefault(false)
    }

    fun delete(service: String, username: String): Boolean {
        return runCatching {
            prefs.edit().remove(keyFor(service, username)).commit()
        }.getOrDefault(false)
    }

    private fun keyFor(service: String, username: String): String {
        val digest = MessageDigest.getInstance("SHA-256")
            .digest("$service\u0000$username".toByteArray(Charsets.UTF_8))
        val hex = digest.joinToString("") { "%02x".format(it) }
        return "cred_$hex"
    }

    companion object {
        private const val PREFS_NAME = "freeton_secure_credentials"
    }
}
