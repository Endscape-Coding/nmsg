// Выбор языка: не знаю, он пока только на входе юзается, может уберу.
package com.nmsg.app.ui

import android.app.Activity
import android.content.Context
import android.content.ContextWrapper
import androidx.compose.foundation.layout.Box
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Check
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import com.nmsg.app.AppLanguage
import com.nmsg.app.R

@Composable
fun LanguagePicker(modifier: Modifier = Modifier) {
    val context = LocalContext.current
    var expanded by remember { mutableStateOf(false) }
    val current = AppLanguage.savedTag(context)
    val description = stringResource(R.string.language_button_description)

    Box(modifier = modifier) {
        IconButton(onClick = { expanded = true }) {
            Text(
                text = stringResource(R.string.language_button),
                style = MaterialTheme.typography.titleLarge,
                modifier = Modifier.semantics { contentDescription = description },
            )
        }
        DropdownMenu(
            expanded = expanded,
            onDismissRequest = { expanded = false },
        ) {
            AppLanguage.supported.forEach { tag ->
                DropdownMenuItem(
                    text = { Text(languageLabel(tag)) },
                    leadingIcon = {
                        if (tag == current) {
                            Icon(Icons.Filled.Check, contentDescription = null)
                        }
                    },
                    onClick = {
                        expanded = false
                        if (tag != AppLanguage.savedTag(context)) {
                            AppLanguage.setLanguage(context, tag)
                            context.findActivity()?.recreate()
                        }
                    },
                )
            }
        }
    }
}

@Composable
internal fun languageLabel(tag: String): String = stringResource(
    when (tag) {
        AppLanguage.RUSSIAN -> R.string.language_russian
        AppLanguage.ENGLISH -> R.string.language_english
        else -> R.string.language_system
    },
)

private tailrec fun Context.findActivity(): Activity? = when (this) {
    is Activity -> this
    is ContextWrapper -> baseContext.findActivity()
    else -> null
}
