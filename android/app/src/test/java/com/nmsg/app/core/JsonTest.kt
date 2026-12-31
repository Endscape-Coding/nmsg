package com.nmsg.app.core

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.time.Instant

class JsonTest {
    @Test
    fun parsesMessageArray() {
        val json = """
            [
              {
                "id": "m1", "from_login": "alice", "to_login": "bob",
                "text": "Привет 👋", "seq": 12, "is_secret": true,
                "created_at": "2026-12-19T16:00:00Z", "read_at": "2026-12-19T16:01:00.123456Z"
              },
              {
                "id": "m2", "from_login": "bob", "to_login": "alice",
                "text": "Ответ", "seq": 13, "is_secret": false,
                "created_at": "2026-12-19T16:02:00+03:00", "read_at": null
              }
            ]
        """.trimIndent()

        val messages = Json.messages(json)

        assertEquals(2, messages.size)
        val first = messages[0]
        assertEquals("m1", first.id)
        assertEquals("alice", first.fromLogin)
        assertEquals("bob", first.toLogin)
        assertEquals("Привет 👋", first.text)
        assertEquals(12L, first.seq)
        assertTrue(first.isSecret)
        assertEquals(Instant.parse("2026-12-19T16:00:00Z"), first.createdAt)
        assertEquals(Instant.parse("2026-12-19T16:01:00.123456Z"), first.readAt)

        val second = messages[1]
        assertFalse(second.isSecret)
        assertNull(second.readAt)
        assertEquals(Instant.parse("2026-12-19T13:02:00Z"), second.createdAt)
    }

    @Test
    fun brokenTimestampDoesNotCrash() {
        val message = Json.message(
            JSONObject(
                """{"id":"x","from_login":"a","to_login":"b","text":"t","seq":1,
                    "created_at":"not-a-date","read_at":""}""",
            ),
        )
        assertEquals(Instant.EPOCH, message.createdAt)
        assertNull(message.readAt)
    }

    @Test
    fun parsesChatsAndDefaults() {
        val chats = Json.chats(
            """
            [
              {"peer":"bob","unread":3,"last_text":"Привет","last_time":"2026-12-19T16:00:00Z","last_from_me":false},
              {"peer":"carol"}
            ]
            """.trimIndent(),
        )
        assertEquals(2, chats.size)
        assertEquals("bob", chats[0].peer)
        assertEquals(3, chats[0].unread)
        assertEquals("Привет", chats[0].lastText)
        assertEquals(Instant.parse("2026-12-19T16:00:00Z"), chats[0].lastTime)
        assertFalse(chats[0].lastFromMe)

        assertEquals("carol", chats[1].peer)
        assertEquals(0, chats[1].unread)
        assertEquals("", chats[1].lastText)
        assertNull(chats[1].lastTime)
        assertFalse(chats[1].lastFromMe)
    }

    @Test
    fun parsesMeAndSendResult() {
        val me = Json.me("""{"login":"alice","messages_sent":5,"messages_received":7,"messages_unread":2}""")
        assertEquals(Me("alice", 5, 7, 2), me)

        val sent = Json.sendResult("""{"id":"srv-1","seq":42,"created_at":"2026-12-19T16:00:00Z"}""")
        assertEquals("srv-1", sent.id)
        assertEquals(42L, sent.seq)
        assertEquals(Instant.parse("2026-12-19T16:00:00Z"), sent.createdAt)
    }
}
