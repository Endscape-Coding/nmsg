package com.nmsg.app.core

import android.content.Context

/** Ошибка, из Rust core */
class CoreException(message: String) : Exception(message)

/**
 * JNI-обёртка над ncore-jni.
 * Все методы блокирующие — вызывать только с IO-диспетчера.
 */
object NativeCore {
    init {
        System.loadLibrary("nmsg_core")
    }

    /** Инициализирует проверку TLS-сертификатов через системный TrustManager. */
    @JvmStatic external fun nativeInit(context: Context)

    /** Регистрирует хранилище токенов (EncryptedSharedPreferences). */
    @JvmStatic external fun nativeSetTokenStore(store: TokenStore)

    @JvmStatic external fun nativeCreate(baseUrl: String, dbPath: String): Long
    @JvmStatic external fun nativeDestroy(handle: Long)

    @JvmStatic external fun nativeRestoreSession(handle: Long): String?
    @JvmStatic external fun nativeLogin(handle: Long, login: String, password: String): String
    @JvmStatic external fun nativeRegister(handle: Long, login: String, password: String): String
    @JvmStatic external fun nativeLogout(handle: Long)
    @JvmStatic external fun nativeClearLocalData(handle: Long)
    @JvmStatic external fun nativeMe(handle: Long): String

    @JvmStatic external fun nativeSendMessage(
        handle: Long,
        toLogin: String,
        text: String,
        isSecret: Boolean,
    ): String

    @JvmStatic external fun nativeEditMessage(handle: Long, id: String, text: String): String
    @JvmStatic external fun nativeDeleteMessage(handle: Long, id: String): String
    @JvmStatic external fun nativeDeleteChat(handle: Long, peer: String): Long

    @JvmStatic external fun nativeSync(handle: Long, sinceSeq: Long): String
    @JvmStatic external fun nativeSyncWith(handle: Long, sinceSeq: Long, with: String): String
    @JvmStatic external fun nativeHistory(handle: Long, peer: String, limit: Long): String
    @JvmStatic external fun nativeLocalHistory(handle: Long, peer: String, limit: Long): String
    @JvmStatic external fun nativeChats(handle: Long): String
    @JvmStatic external fun nativeRead(handle: Long, with: String): Long
    @JvmStatic external fun nativeLatestSeq(handle: Long): Long
    @JvmStatic external fun nativeLocalMaxSeq(handle: Long): Long
    @JvmStatic external fun nativeUserExists(handle: Long, login: String): Boolean

    @JvmStatic external fun nativeSetDraft(handle: Long, peer: String, text: String)
    @JvmStatic external fun nativeDraft(handle: Long, peer: String): String
}
