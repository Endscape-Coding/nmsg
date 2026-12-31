package com.nmsg.app.core

import org.json.JSONArray
import org.json.JSONObject
import java.time.Instant
import java.time.OffsetDateTime

/** Разбор JSON-ответов которые возвращает JNI*/
object Json {
    private fun parseInstant(value: String?): Instant? {
        if (value.isNullOrEmpty() || value == "null") return null
        return try {
            OffsetDateTime.parse(value).toInstant()
        } catch (_: Exception) {
            try {
                Instant.parse(value)
            } catch (_: Exception) {
                null
            }
        }
    }

    fun message(json: String): Message = message(JSONObject(json))

    fun message(obj: JSONObject): Message {
        val seq = obj.getLong("seq")
        return Message(
            id = obj.getString("id"),
            fromLogin = obj.getString("from_login"),
            toLogin = obj.getString("to_login"),
            text = obj.getString("text"),
            seq = seq,
            isSecret = obj.optBoolean("is_secret", false),
            createdAt = parseInstant(obj.optString("created_at")) ?: Instant.EPOCH,
            readAt = parseInstant(obj.optString("read_at")),
            revision = obj.optLong("revision", seq),
            editedAt = parseInstant(obj.optString("edited_at")),
            deletedAt = parseInstant(obj.optString("deleted_at")),
        )
    }

    fun messages(json: String): List<Message> {
        val array = JSONArray(json)
        return List(array.length()) { message(array.getJSONObject(it)) }
    }

    fun chats(json: String): List<ChatSummary> {
        val array = JSONArray(json)
        return List(array.length()) { i ->
            val obj = array.getJSONObject(i)
            ChatSummary(
                peer = obj.getString("peer"),
                unread = obj.optInt("unread", 0),
                lastText = obj.optString("last_text", ""),
                lastTime = parseInstant(obj.optString("last_time")),
                lastFromMe = obj.optBoolean("last_from_me", false),
            )
        }
    }

    fun me(json: String): Me {
        val obj = JSONObject(json)
        return Me(
            login = obj.getString("login"),
            messagesSent = obj.optInt("messages_sent", 0),
            messagesReceived = obj.optInt("messages_received", 0),
            messagesUnread = obj.optInt("messages_unread", 0),
        )
    }

    fun sendResult(json: String): SendResult {
        val obj = JSONObject(json)
        val seq = obj.getLong("seq")
        return SendResult(
            id = obj.getString("id"),
            seq = seq,
            createdAt = parseInstant(obj.optString("created_at")) ?: Instant.EPOCH,
            revision = obj.optLong("revision", seq),
        )
    }
}
