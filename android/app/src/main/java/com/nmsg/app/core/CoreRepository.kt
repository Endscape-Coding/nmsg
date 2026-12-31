package com.nmsg.app.core

import java.io.Closeable

/**
 * Обёртка над [NativeCore]: держит handle сессии core
 * (сетевой клиент + локальный SQLite-кэш) и парсит JSON.
 */
class CoreRepository(baseUrl: String, dbPath: String) : Closeable {
    private val handle: Long = NativeCore.nativeCreate(baseUrl, dbPath)
    private var closed = false

    fun restoreSession(): String? = NativeCore.nativeRestoreSession(handle)

    fun login(login: String, password: String): String =
        NativeCore.nativeLogin(handle, login, password)

    fun register(login: String, password: String): String =
        NativeCore.nativeRegister(handle, login, password)

    fun logout() = NativeCore.nativeLogout(handle)

    fun clearLocalData() = NativeCore.nativeClearLocalData(handle)

    fun me(): Me = Json.me(NativeCore.nativeMe(handle))

    fun sendMessage(toLogin: String, text: String, isSecret: Boolean = false): SendResult =
        Json.sendResult(NativeCore.nativeSendMessage(handle, toLogin, text, isSecret))

    fun editMessage(id: String, text: String): Message =
        Json.message(NativeCore.nativeEditMessage(handle, id, text))

    fun deleteMessage(id: String) {
        NativeCore.nativeDeleteMessage(handle, id)
    }

    fun deleteChat(peer: String): Long = NativeCore.nativeDeleteChat(handle, peer)

    fun sync(sinceSeq: Long): List<Message> = Json.messages(NativeCore.nativeSync(handle, sinceSeq))

    fun syncWith(sinceSeq: Long, with: String): List<Message> =
        Json.messages(NativeCore.nativeSyncWith(handle, sinceSeq, with))

    fun history(peer: String, limit: Int = 100): List<Message> =
        Json.messages(NativeCore.nativeHistory(handle, peer, limit.toLong()))

    fun localHistory(peer: String, limit: Int = 100): List<Message> =
        Json.messages(NativeCore.nativeLocalHistory(handle, peer, limit.toLong()))

    fun chats(): List<ChatSummary> = Json.chats(NativeCore.nativeChats(handle))

    fun read(peer: String): Long = NativeCore.nativeRead(handle, peer)

    fun latestSeq(): Long = NativeCore.nativeLatestSeq(handle)

    fun localMaxSeq(): Long = NativeCore.nativeLocalMaxSeq(handle)

    fun userExists(login: String): Boolean = NativeCore.nativeUserExists(handle, login)

    fun setDraft(peer: String, text: String) = NativeCore.nativeSetDraft(handle, peer, text)

    fun draft(peer: String): String = NativeCore.nativeDraft(handle, peer)

    override fun close() {
        if (!closed) {
            closed = true
            NativeCore.nativeDestroy(handle)
        }
    }
}
