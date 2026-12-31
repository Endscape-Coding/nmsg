package com.nmsg.app

import android.app.LocaleManager
import android.content.Context
import android.content.res.Configuration
import android.os.Build
import android.os.LocaleList
import java.util.Locale

/**
 * Выбор языка интерфейса
 * Выбранный язык хранится в SharedPreferences и применяется через
 * [wrap] в `attachBaseContext` Activity/Application.
 */
object AppLanguage {
    const val SYSTEM = "system"
    const val RUSSIAN = "ru"
    const val ENGLISH = "en"
    val supported: List<String> = listOf(SYSTEM, RUSSIAN, ENGLISH)

    private const val PREFS = "nmsg_settings"
    private const val KEY_LANGUAGE = "language"

    fun savedTag(context: Context): String =
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
            .getString(KEY_LANGUAGE, SYSTEM) ?: SYSTEM

    fun setLanguage(context: Context, tag: String) {
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
            .edit()
            .putString(KEY_LANGUAGE, tag)
            .apply()
    }

    private fun localeFor(context: Context, tag: String): Locale {
        if (tag != SYSTEM) return Locale.forLanguageTag(tag)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            val locales: LocaleList? =
                context.getSystemService(LocaleManager::class.java)?.applicationLocales
            if (locales != null && !locales.isEmpty) return locales[0]
        }
        return Locale.getDefault()
    }

    fun wrap(base: Context): Context {
        val locale = localeFor(base, savedTag(base))
        val config = Configuration(base.resources.configuration)
        config.setLocale(locale)
        config.setLayoutDirection(locale)
        return base.createConfigurationContext(config)
    }

    fun text(base: Context, resId: Int, vararg args: Any): String {
        val localized = wrap(base)
        return if (args.isEmpty()) localized.getString(resId)
        else localized.getString(resId, *args)
    }
}
