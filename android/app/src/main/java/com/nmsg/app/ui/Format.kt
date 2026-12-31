// Время для списка чатов

package com.nmsg.app.ui

import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter

private val TIME_FORMAT: DateTimeFormatter = DateTimeFormatter.ofPattern("HH:mm")
private val DAY_FORMAT: DateTimeFormatter = DateTimeFormatter.ofPattern("dd.MM")
private val FULL_DATE_FORMAT: DateTimeFormatter = DateTimeFormatter.ofPattern("dd.MM.yy")
private val WHITESPACE = Regex("\\s+")

fun formatTime(instant: Instant): String =
    TIME_FORMAT.format(instant.atZone(ZoneId.systemDefault()))

fun formatChatTime(instant: Instant?, now: Instant = Instant.now()): String {
    if (instant == null) return ""
    val zone = ZoneId.systemDefault()
    val dateTime = instant.atZone(zone)
    val today = now.atZone(zone).toLocalDate()
    return when {
        dateTime.toLocalDate() == today -> TIME_FORMAT.format(dateTime)
        dateTime.year == today.year -> DAY_FORMAT.format(dateTime)
        else -> FULL_DATE_FORMAT.format(dateTime)
    }
}

fun previewText(text: String): String {
    val single = text.replace(WHITESPACE, " ").trim()
    return if (single.length > 120) single.take(120) + "…" else single
}

fun avatarLetter(peer: String): String =
    peer.firstOrNull()?.uppercaseChar()?.toString() ?: "?"
