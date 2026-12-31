@file:Suppress("DEPRECATION") // EncryptedSharedPreferences — требование к хранилищу токенов

package com.nmsg.app.core

import android.content.Context
import android.content.SharedPreferences
import androidx.security.crypto.EncryptedSharedPreferences
import androidx.security.crypto.MasterKey

/**
 * Токены доступа и обновления хранятся только здесь — в
 * [EncryptedSharedPreferences], ключ шифрования лежит в Android Keystore.
 */
class EncryptedTokenStore(context: Context) : TokenStore {
    private val appContext = context.applicationContext
    private val prefs: SharedPreferences by lazy(LazyThreadSafetyMode.SYNCHRONIZED) {
        createPrefs()
    }
    private val cache = HashMap<String, String?>()

    @Synchronized
    override fun get(key: String): String? {
        if (cache.containsKey(key)) return cache[key]
        val value = prefs.getString(key, null)
        cache[key] = value
        return value
    }

    @Synchronized
    override fun put(key: String, value: String) {
        if (cache[key] == value) return
        // commit(), а не apply(): обновлённый refresh-токен должен пережить
        // внезапное завершение процесса.
        check(prefs.edit().putString(key, value).commit()) {
            "Не удалось сохранить токен $key"
        }
        cache[key] = value
    }

    @Synchronized
    override fun remove(key: String) {
        if (cache.containsKey(key) && cache[key] == null) return
        check(prefs.edit().remove(key).commit()) {
            "Не удалось удалить токен $key"
        }
        cache[key] = null
    }

    private fun createPrefs(): SharedPreferences {
        val masterKey = MasterKey.Builder(appContext, MASTER_KEY_ALIAS)
            .setKeyScheme(MasterKey.KeyScheme.AES256_GCM)
            .build()
        return EncryptedSharedPreferences.create(
            appContext,
            FILE_NAME,
            masterKey,
            EncryptedSharedPreferences.PrefKeyEncryptionScheme.AES256_SIV,
            EncryptedSharedPreferences.PrefValueEncryptionScheme.AES256_GCM,
        )
    }

    private companion object {
        const val FILE_NAME = "nmsg_tokens"
        const val MASTER_KEY_ALIAS = "nmsg_tokens_master_key"
    }
}
