package com.nmsg.app.ui

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.time.Instant
import java.time.ZoneId
import java.time.ZonedDateTime

class FormatTest {
    @Test
    fun formatTimeUsesLocalZone() {
        val instant = Instant.parse("2026-12-19T16:05:00Z")
        val expected = String.format(
            "%02d:%02d",
            ZonedDateTime.ofInstant(instant, ZoneId.systemDefault()).hour,
            ZonedDateTime.ofInstant(instant, ZoneId.systemDefault()).minute,
        )
        assertEquals(expected, formatTime(instant))
    }

    @Test
    fun chatTimeIsHumanFriendly() {
        val zone = ZoneId.systemDefault()
        val now = ZonedDateTime.of(2026, 12, 19, 12, 0, 0, 0, zone).toInstant()

        assertEquals("", formatChatTime(null, now))
        assertEquals(
            "09:30",
            formatChatTime(ZonedDateTime.of(2026, 12, 19, 9, 30, 0, 0, zone).toInstant(), now),
        )
        assertEquals(
            "05.03",
            formatChatTime(ZonedDateTime.of(2026, 3, 5, 9, 30, 0, 0, zone).toInstant(), now),
        )
        assertEquals(
            "24.12.25",
            formatChatTime(ZonedDateTime.of(2025, 12, 24, 9, 30, 0, 0, zone).toInstant(), now),
        )
    }

    @Test
    fun previewCollapsesWhitespaceAndTruncates() {
        assertEquals("Привет, мир!", previewText("  Привет,\n\tмир!  "))
        val long = "a".repeat(130)
        val preview = previewText(long)
        assertEquals(121, preview.length)
        assertTrue(preview.endsWith("…"))
    }

    @Test
    fun avatarLetter() {
        assertEquals("A", avatarLetter("alice"))
        assertEquals("?", avatarLetter(""))
    }
}
