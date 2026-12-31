package com.nmsg.app.core

import com.nmsg.app.R
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class ValidationTest {
    @Test
    fun loginRulesMatchServer() {
        assertNull(Validation.loginError("alice"))
        assertNull(Validation.loginError("  user_1-2  "))
        assertNull(Validation.loginError("abcd"))
        assertNull(Validation.loginError("a".repeat(32)))

        assertEquals(R.string.error_login_format, Validation.loginError("abc")?.id)
        assertEquals(R.string.error_login_format, Validation.loginError("a".repeat(33))?.id)
        assertEquals(R.string.error_login_format, Validation.loginError("")?.id)
        assertEquals(R.string.error_login_format, Validation.loginError("имя")?.id)
        assertEquals(R.string.error_login_format, Validation.loginError("user name")?.id)
        assertEquals(R.string.error_login_format, Validation.loginError("user!")?.id)
    }

    @Test
    fun passwordRulesMatchServer() {
        assertNull(Validation.passwordError("1234"))
        assertNull(Validation.passwordError("пароль"))
        assertEquals(R.string.error_password_blank, Validation.passwordError("")?.id)
        assertEquals(R.string.error_password_blank, Validation.passwordError("    ")?.id)
        assertEquals(
            TextRes(R.string.error_password_min, listOf(Validation.PASSWORD_MIN)),
            Validation.passwordError("123"),
        )
        assertEquals(
            TextRes(R.string.error_password_max, listOf(Validation.PASSWORD_MAX)),
            Validation.passwordError("a".repeat(129)),
        )
        assertNull(Validation.passwordError("я".repeat(128)))

        // Длина считается в code points, а не в UTF-16 единицах.
        assertEquals(R.string.error_password_max, Validation.passwordError("😀".repeat(129))?.id)
        assertNull(Validation.passwordError("😀".repeat(128)))
    }

    @Test
    fun messageRulesMatchServer() {
        assertNull(Validation.messageError("привет"))
        assertEquals(R.string.error_message_empty, Validation.messageError("")?.id)
        assertEquals(R.string.error_message_empty, Validation.messageError("   \n\t ")?.id)
        assertNull(Validation.messageError("a".repeat(Validation.MESSAGE_MAX)))
        assertEquals(
            TextRes(R.string.error_message_too_long, listOf(Validation.MESSAGE_MAX)),
            Validation.messageError("a".repeat(Validation.MESSAGE_MAX + 1)),
        )
    }
}
