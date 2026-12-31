// Экран настроек: язык, тема, версия приложения.
package com.nmsg.app.ui

import android.app.Activity
import android.content.Context
import android.content.ContextWrapper
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.ArrowDropDown
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.withLink
import androidx.compose.ui.text.LinkAnnotation
import androidx.compose.ui.text.TextLinkStyles
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.style.TextDecoration
import com.nmsg.app.AppLanguage
import com.nmsg.app.AppTheme
import com.nmsg.app.R

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SettingsScreen(
    onBack: () -> Unit,
                   onThemeChange: (String) -> Unit,
) {
    val context = LocalContext.current
    BackHandler(onBack = onBack)
    var selectedLanguage by remember { mutableStateOf(AppLanguage.savedTag(context)) }
    var selectedTheme by remember { mutableStateOf(AppTheme.savedTag(context)) }
    var showLanguageDialog by remember { mutableStateOf(false) }
    val version = remember(context) { appVersion(context) }

    fun selectLanguage(tag: String) {
        if (tag == selectedLanguage) return
            selectedLanguage = tag
            AppLanguage.setLanguage(context, tag)
            context.findActivity()?.recreate()
    }

    fun selectTheme(tag: String) {
        if (tag == selectedTheme) return
            selectedTheme = tag
            AppTheme.setTheme(context, tag)
            onThemeChange(tag)
    }

    Scaffold(
        containerColor = MaterialTheme.colorScheme.surface,
        topBar = {
            TopAppBar(
                title = {
                    Text(
                        text = stringResource(R.string.settings_title),
                         style = MaterialTheme.typography.titleLarge,
                         fontWeight = FontWeight.SemiBold,
                    )
                },
                navigationIcon = {
                    IconButton(onClick = onBack) {
                        Icon(
                            imageVector = Icons.AutoMirrored.Filled.ArrowBack,
                             contentDescription = stringResource(R.string.action_back),
                        )
                    }
                },
                colors = TopAppBarDefaults.topAppBarColors(
                    containerColor = MaterialTheme.colorScheme.surface,
                ),
            )
        },
    ) { padding ->
        Column(
            modifier = Modifier
            .fillMaxSize()
            .padding(padding)
            .padding(horizontal = 16.dp),
        ) {
            Spacer(Modifier.height(8.dp))

            SettingsPickerRow(
                title = stringResource(R.string.settings_language),
                              value = languageLabel(selectedLanguage),
                              onClick = { showLanguageDialog = true },
            )

            Spacer(Modifier.height(20.dp))
            SettingsSection(
                title = stringResource(R.string.settings_theme),
                            options = AppTheme.supported.map { it to themeLabel(it) },
                            selected = selectedTheme,
                            onSelect = ::selectTheme,
            )

            Spacer(Modifier.weight(1f))
            Text(
                text = buildAnnotatedString {
                    append("by ")
                    withLink(
                        LinkAnnotation.Url(
                            url = "https://github.com/Endscape-Coding/nmsg",
                            styles = TextLinkStyles(
                                style = SpanStyle(
                                    color = MaterialTheme.colorScheme.primary,
                                    textDecoration = TextDecoration.Underline
                                )
                            )
                        )
                    ) {
                        append("Endscape")
                    }
                },
                 style = MaterialTheme.typography.bodySmall,
                 color = MaterialTheme.colorScheme.onSurfaceVariant,
                 modifier = Modifier
                 .align(Alignment.CenterHorizontally)
                 .padding(bottom = 2.dp),
            )

            Text(
                text = stringResource(R.string.settings_version, version),
                 style = MaterialTheme.typography.bodySmall,
                 color = MaterialTheme.colorScheme.onSurfaceVariant,
                 modifier = Modifier
                 .align(Alignment.CenterHorizontally)
                 .padding(bottom = 24.dp),
            )
        }
    }

    if (showLanguageDialog) {
        LanguagePickerDialog(
            selected = selectedLanguage,
            onSelect = { tag ->
                showLanguageDialog = false
                selectLanguage(tag)
            },
            onDismiss = { showLanguageDialog = false },
        )
    }
}

@Composable
private fun SettingsPickerRow(
    title: String,
    value: String,
    onClick: () -> Unit,
) {
    Text(
        text = title,
         style = MaterialTheme.typography.titleMedium,
         color = MaterialTheme.colorScheme.primary,
         modifier = Modifier.padding(horizontal = 4.dp, vertical = 8.dp),
    )
    Surface(
        shape = RoundedCornerShape(20.dp),
            color = MaterialTheme.colorScheme.surfaceContainerLow,
            modifier = Modifier.fillMaxWidth(),
    ) {
        Row(
            modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(20.dp))
            .clickable(onClick = onClick)
            .padding(horizontal = 16.dp, vertical = 14.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Text(
                text = value,
                 style = MaterialTheme.typography.bodyLarge,
                 modifier = Modifier.weight(1f),
            )
            Icon(
                imageVector = Icons.Filled.ArrowDropDown,
                 contentDescription = null,
                 tint = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
    }
}

@Composable
private fun LanguagePickerDialog(
    selected: String,
    onSelect: (String) -> Unit,
                                 onDismiss: () -> Unit,
) {
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(stringResource(R.string.settings_language)) },
                text = {
                    Column(
                        modifier = Modifier
                        .heightIn(max = 400.dp)
                        .verticalScroll(rememberScrollState()),
                    ) {
                        AppLanguage.supported.forEach { tag ->
                            Row(
                                modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(12.dp))
                                .clickable { onSelect(tag) }
                                .padding(horizontal = 8.dp, vertical = 6.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                RadioButton(
                                    selected = tag == selected,
                                    onClick = { onSelect(tag) },
                                )
                                Text(
                                    text = languageLabel(tag),
                                     style = MaterialTheme.typography.bodyLarge,
                                     modifier = Modifier.weight(1f),
                                )
                            }
                        }
                    }
                },
                confirmButton = {
                    TextButton(onClick = onDismiss) {
                        Text(stringResource(R.string.action_cancel))
                    }
                },
    )
}

@Composable
private fun SettingsSection(
    title: String,
    options: List<Pair<String, String>>,
    selected: String,
    onSelect: (String) -> Unit,
) {
    Text(
        text = title,
         style = MaterialTheme.typography.titleMedium,
         color = MaterialTheme.colorScheme.primary,
         modifier = Modifier.padding(horizontal = 4.dp, vertical = 8.dp),
    )
    Surface(
        shape = RoundedCornerShape(20.dp),
            color = MaterialTheme.colorScheme.surfaceContainerLow,
            modifier = Modifier.fillMaxWidth(),
    ) {
        Column {
            options.forEachIndexed { index, (tag, label) ->
                Row(
                    modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(20.dp))
                    .clickable { onSelect(tag) }
                    .padding(horizontal = 12.dp, vertical = 4.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    RadioButton(
                        selected = tag == selected,
                        onClick = { onSelect(tag) },
                    )
                    Text(
                        text = label,
                         style = MaterialTheme.typography.bodyLarge,
                         modifier = Modifier.weight(1f),
                    )
                }
                if (index != options.lastIndex) {
                    Spacer(Modifier.height(2.dp))
                }
            }
        }
    }
}

@Composable
private fun themeLabel(tag: String): String = stringResource(
    when (tag) {
        AppTheme.LIGHT -> R.string.theme_light
        AppTheme.DARK -> R.string.theme_dark
        else -> R.string.theme_system
    },
)

    private fun appVersion(context: Context): String = runCatching {
        @Suppress("DEPRECATION")
        context.packageManager.getPackageInfo(context.packageName, 0).versionName
    }.getOrNull().orEmpty()

    private tailrec fun Context.findActivity(): Activity? = when (this) {
        is Activity -> this
        is ContextWrapper -> baseContext.findActivity()
        else -> null
    }
