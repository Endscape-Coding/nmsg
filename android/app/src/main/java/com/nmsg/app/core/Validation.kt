package com.nmsg.app.core

import com.nmsg.app.R

/** Ссылка на строковый ресурс с аргументами форматирования. */
data class TextRes(val id: Int, val args: List<Any> = emptyList())

/** То же, что проверяет и сервер */
object Validation {
    private val LOGIN_REGEX = Regex("^[a-zA-Z0-9_-]{4,32}$")
    const val PASSWORD_MIN = 4
    const val PASSWORD_MAX = 128
    const val MESSAGE_MAX = 10_000

    fun loginError(login: String): TextRes? =
        if (LOGIN_REGEX.matches(login.trim())) null
        else TextRes(R.string.error_login_format)

    fun passwordError(password: String): TextRes? {
        val length = password.codePointCount(0, password.length)
        return when {
            password.isBlank() -> TextRes(R.string.error_password_blank)
            length < PASSWORD_MIN -> TextRes(R.string.error_password_min, listOf(PASSWORD_MIN))
            length > PASSWORD_MAX -> TextRes(R.string.error_password_max, listOf(PASSWORD_MAX))
            else -> null
        }
    }

    fun messageError(text: String): TextRes? = when {
        text.isBlank() -> TextRes(R.string.error_message_empty)
        text.codePointCount(0, text.length) > MESSAGE_MAX ->
            TextRes(R.string.error_message_too_long, listOf(MESSAGE_MAX))
        else -> null
    }
}
