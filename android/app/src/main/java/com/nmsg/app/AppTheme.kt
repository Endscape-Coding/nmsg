package com.nmsg.app

import android.content.Context
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.runtime.Composable

/** Выбор темы оформления. Хранится в SharedPreferences. */
object AppTheme {
    const val SYSTEM = "system"
    const val LIGHT = "light"
    const val DARK = "dark"
    val supported: List<String> = listOf(SYSTEM, LIGHT, DARK)

    private const val PREFS = "nmsg_settings"
    private const val KEY_THEME = "theme"

    fun savedTag(context: Context): String =
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
            .getString(KEY_THEME, SYSTEM) ?: SYSTEM

    fun setTheme(context: Context, tag: String) {
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
            .edit()
            .putString(KEY_THEME, tag)
            .apply()
    }

    @Composable
    fun isDark(tag: String): Boolean = when (tag) {
        DARK -> true
        LIGHT -> false
        else -> isSystemInDarkTheme()
    }
}
