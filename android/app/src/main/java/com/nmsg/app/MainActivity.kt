package com.nmsg.app

import android.content.Context
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.core.view.WindowCompat
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import com.nmsg.app.ui.AuthScreen
import com.nmsg.app.ui.ChatListScreen
import com.nmsg.app.ui.ChatScreen
import com.nmsg.app.ui.SettingsScreen
import com.nmsg.app.ui.theme.NmsgTheme

class MainActivity : ComponentActivity() {
    override fun attachBaseContext(newBase: Context) {
        super.attachBaseContext(AppLanguage.wrap(newBase))
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent {
            val viewModel: MainViewModel = viewModel()
            val state by viewModel.state.collectAsStateWithLifecycle()
            val context = LocalContext.current
            var themeTag by remember { mutableStateOf(AppTheme.savedTag(context)) }
            var showSettings by rememberSaveable { mutableStateOf(false) }
            val darkTheme = AppTheme.isDark(themeTag)

            SideEffect {
                WindowCompat.getInsetsController(window, window.decorView).apply {
                    isAppearanceLightStatusBars = !darkTheme
                    isAppearanceLightNavigationBars = !darkTheme
                }
            }

            NmsgTheme(darkTheme = darkTheme) {
                Surface(
                    modifier = Modifier.fillMaxSize(),
                    color = MaterialTheme.colorScheme.background,
                ) {
                    when {
                        state.loading -> LoadingScreen()
                        !state.loggedIn -> AuthScreen(
                            state = state,
                            onAuthenticate = viewModel::authenticate,
                        )

                        showSettings -> SettingsScreen(
                            onBack = { showSettings = false },
                            onThemeChange = { tag ->
                                AppTheme.setTheme(context, tag)
                                themeTag = tag
                            },
                        )

                        state.activePeer != null -> ChatScreen(
                            state = state,
                            onBack = viewModel::closeChat,
                            onSend = viewModel::sendMessage,
                            onEditMessage = viewModel::editMessage,
                            onDeleteMessage = viewModel::deleteMessage,
                            onDeleteChat = viewModel::deleteChat,
                            onDraftChange = viewModel::onDraftChanged,
                            onConsumeError = viewModel::consumeError,
                        )

                        else -> ChatListScreen(
                            state = state,
                            onOpenChat = viewModel::openChat,
                            onNewChat = viewModel::startNewChat,
                            onDeleteChat = viewModel::deleteChat,
                            onOpenSettings = { showSettings = true },
                            onLogout = viewModel::logout,
                            onConsumeError = viewModel::consumeError,
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun LoadingScreen() {
    Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
        CircularProgressIndicator()
    }
}
