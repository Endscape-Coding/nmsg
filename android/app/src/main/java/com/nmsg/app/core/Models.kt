package com.nmsg.app.core

import java.time.Instant

data class Message(
    val id: String,
    val fromLogin: String,
    val toLogin: String,
    val text: String,
    val seq: Long,
    val isSecret: Boolean,
    val createdAt: Instant,
    val readAt: Instant?,
    val revision: Long = seq,
    val editedAt: Instant? = null,
    val deletedAt: Instant? = null,
)

data class ChatSummary(
    val peer: String,
    val unread: Int,
    val lastText: String,
    val lastTime: Instant?,
    val lastFromMe: Boolean,
)

data class Me(
    val login: String,
    val messagesSent: Int,
    val messagesReceived: Int,
    val messagesUnread: Int,
)

data class SendResult(
    val id: String,
    val seq: Long,
    val createdAt: Instant,
    val revision: Long = seq,
)
