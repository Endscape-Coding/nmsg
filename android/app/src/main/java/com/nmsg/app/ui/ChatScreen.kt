// Чат: сообщения, редактирование и удаление
package com.nmsg.app.ui

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.Send
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.Edit
import androidx.compose.material.icons.filled.Lock
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.nmsg.app.R
import com.nmsg.app.UiState
import com.nmsg.app.core.Message

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ChatScreen(
    state: UiState,
    onBack: () -> Unit,
               onSend: (text: String, onSent: () -> Unit) -> Unit,
               onEditMessage: (id: String, text: String, onEdited: () -> Unit) -> Unit,
               onDeleteMessage: (id: String) -> Unit,
               onDeleteChat: (peer: String) -> Unit,
               onDraftChange: (peer: String, text: String) -> Unit,
               onConsumeError: () -> Unit,
) {
    val peer = state.activePeer ?: return
    var input by remember(peer) { mutableStateOf(state.draft) }
    var editingId by remember(peer) { mutableStateOf<String?>(null) }
    var menuMessageId by remember(peer) { mutableStateOf<String?>(null) }
    var showChatActions by remember(peer) { mutableStateOf(false) }
    var pendingDelete by remember(peer) { mutableStateOf<Message?>(null) }
    var confirmDeleteChat by remember(peer) { mutableStateOf(false) }
    val listState = rememberLazyListState()
    val snackbarHostState = remember { SnackbarHostState() }
    val focusManager = LocalFocusManager.current

    BackHandler {
        focusManager.clearFocus()
        onBack()
    }

    LaunchedEffect(state.error) {
        val message = state.error ?: return@LaunchedEffect
        snackbarHostState.showSnackbar(message)
        onConsumeError()
    }

    val lastId = state.messages.lastOrNull()?.id
    LaunchedEffect(lastId, peer) {
        val count = state.messages.size
        if (count > 0) listState.scrollToItem(count - 1)
    }

    fun submit() {
        val text = input
        if (text.isBlank() || state.sending) return
            val editing = editingId
            if (editing != null) {
                onEditMessage(editing, text) {
                    editingId = null
                    menuMessageId = null
                    input = ""
                }
            } else {
                onSend(text) { input = "" }
            }
    }

    Scaffold(
        modifier = Modifier.imePadding(),
             containerColor = MaterialTheme.colorScheme.surface,
             topBar = {
                 TopAppBar(
                     navigationIcon = {
                         IconButton(onClick = onBack) {
                             Icon(
                                 imageVector = Icons.AutoMirrored.Filled.ArrowBack,
                                  contentDescription = stringResource(R.string.action_back),
                             )
                         }
                     },
                     title = {
                         Column(
                             modifier = Modifier.clickable {
                                 showChatActions = !showChatActions
                             },
                         ) {
                             Text(
                                 text = peer,
                                  style = MaterialTheme.typography.titleMedium,
                                  fontWeight = FontWeight.SemiBold,
                                  maxLines = 1,
                                  overflow = TextOverflow.Ellipsis,
                             )
                         }
                     },
                     actions = {
                         if (showChatActions) {
                             IconButton(
                                 onClick = {
                                     showChatActions = false
                                     confirmDeleteChat = true
                                 },
                             ) {
                                 Icon(
                                     imageVector = Icons.Filled.Delete,
                                      contentDescription = stringResource(R.string.action_delete_chat),
                                 )
                             }
                         }
                     },
                     colors = TopAppBarDefaults.topAppBarColors(
                         containerColor = MaterialTheme.colorScheme.surface,
                     ),
                 )
             },
             bottomBar = {
                 MessageInput(
                     input = input,
                     editing = editingId != null,
                     onInputChange = { value ->
                         input = value
                         if (editingId == null) onDraftChange(peer, value)
                     },
                     onCancelEdit = {
                         editingId = null
                         input = state.draft
                     },
                     sending = state.sending,
                     onSend = { submit() },
                 )
             },
             snackbarHost = { SnackbarHost(snackbarHostState) },
    ) { padding ->
        if (state.messages.isEmpty()) {
            Box(
                modifier = Modifier
                .fillMaxSize()
                .padding(padding)
                .padding(32.dp),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    text = stringResource(R.string.empty_chat),
                     textAlign = TextAlign.Center,
                     style = MaterialTheme.typography.bodyLarge,
                     color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        } else {
            LazyColumn(
                state = listState,
                modifier = Modifier
                .fillMaxSize()
                .padding(padding),
                       contentPadding = PaddingValues(horizontal = 12.dp, vertical = 8.dp),
                       verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                items(state.messages, key = { it.id }) { message ->
                    val mine = message.fromLogin == state.me
                    MessageBubble(
                        message = message,
                        mine = mine,
                        menuOpen = menuMessageId == message.id,
                        onDismissMenu = { menuMessageId = null },
                        onLongClick = {
                            if (mine) {
                                menuMessageId = if (menuMessageId == message.id) null else message.id
                            }
                        },
                        onEdit = if (mine) {
                            {
                                menuMessageId = null
                                editingId = message.id
                                input = message.text
                            }
                        } else {
                            null
                        },
                        onDelete = if (mine) {
                            {
                                menuMessageId = null
                                pendingDelete = message
                            }
                        } else {
                            null
                        },
                    )
                }
            }
        }
    }

    val deleting = pendingDelete
    if (deleting != null) {
        AlertDialog(
            onDismissRequest = { pendingDelete = null },
            title = { Text(stringResource(R.string.delete_message_title)) },
                    text = { Text(stringResource(R.string.delete_message_confirm)) },
                    confirmButton = {
                        TextButton(
                            onClick = {
                                pendingDelete = null
                                if (editingId == deleting.id) {
                                    editingId = null
                                    input = state.draft
                                }
                                if (menuMessageId == deleting.id) {
                                    menuMessageId = null
                                }
                                onDeleteMessage(deleting.id)
                            },
                        ) {
                            Text(stringResource(R.string.action_delete))
                        }
                    },
                    dismissButton = {
                        TextButton(onClick = { pendingDelete = null }) {
                            Text(stringResource(R.string.action_cancel))
                        }
                    },
        )
    }

    if (confirmDeleteChat) {
        AlertDialog(
            onDismissRequest = { confirmDeleteChat = false },
            title = { Text(stringResource(R.string.delete_chat_title)) },
                    text = { Text(stringResource(R.string.delete_chat_confirm, peer)) },
                    confirmButton = {
                        TextButton(
                            onClick = {
                                confirmDeleteChat = false
                                onDeleteChat(peer)
                            },
                        ) {
                            Text(stringResource(R.string.action_delete))
                        }
                    },
                    dismissButton = {
                        TextButton(onClick = { confirmDeleteChat = false }) {
                            Text(stringResource(R.string.action_cancel))
                        }
                    },
        )
    }
}

@Composable
private fun MessageInput(
    input: String,
    editing: Boolean,
    onInputChange: (String) -> Unit,
                         onCancelEdit: () -> Unit,
                         sending: Boolean,
                         onSend: () -> Unit,
) {
    Surface(
        color = MaterialTheme.colorScheme.surfaceContainer,
        tonalElevation = 2.dp,
    ) {
        Row(
            modifier = Modifier
            .fillMaxWidth()
            .navigationBarsPadding()
            .padding(horizontal = 8.dp, vertical = 6.dp),
            verticalAlignment = Alignment.Bottom,
        ) {
            if (editing) {
                IconButton(
                    onClick = onCancelEdit,
                    enabled = !sending,
                    modifier = Modifier.padding(bottom = 4.dp),
                ) {
                    Icon(
                        imageVector = Icons.Filled.Close,
                         contentDescription = stringResource(R.string.action_cancel),
                    )
                }
            }

            OutlinedTextField(
                value = input,
                onValueChange = onInputChange,
                modifier = Modifier.weight(1f),
                              placeholder = {
                                  Text(
                                      stringResource(
                                          if (editing) R.string.editing_message_placeholder
                                              else R.string.message_placeholder,
                                      ),
                                  )
                              },
                              maxLines = 5,
                              shape = RoundedCornerShape(24.dp),
                              keyboardOptions = KeyboardOptions(
                                  capitalization = KeyboardCapitalization.Sentences,
                                  imeAction = ImeAction.Send,
                              ),
                              keyboardActions = KeyboardActions(onSend = { onSend() }),
            )

            val canSend = input.isNotBlank() && !sending
            IconButton(
                onClick = onSend,
                enabled = canSend,
                modifier = Modifier.padding(start = 4.dp, bottom = 4.dp),
            ) {
                if (sending) {
                    CircularProgressIndicator(Modifier.size(22.dp), strokeWidth = 2.dp)
                } else {
                    Icon(
                        imageVector = if (editing) Icons.Filled.Check else Icons.AutoMirrored.Filled.Send,
                         contentDescription = stringResource(
                             if (editing) R.string.action_save else R.string.action_send,
                         ),
                         tint = if (canSend) {
                             MaterialTheme.colorScheme.primary
                         } else {
                             MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.38f)
                         },
                    )
                }
            }
        }
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun MessageBubble(
    message: Message,
    mine: Boolean,
    menuOpen: Boolean,
    onDismissMenu: () -> Unit,
                          onLongClick: () -> Unit,
                          onEdit: (() -> Unit)? = null,
                          onDelete: (() -> Unit)? = null,
) {
    val colors = MaterialTheme.colorScheme
    val bubbleColor = if (mine) colors.primary else colors.surfaceContainerHighest
    val contentColor = if (mine) colors.onPrimary else colors.onSurface
    val shape = RoundedCornerShape(
        topStart = 18.dp,
        topEnd = 18.dp,
        bottomStart = if (mine) 18.dp else 4.dp,
                                   bottomEnd = if (mine) 4.dp else 18.dp,
    )

    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = if (mine) Arrangement.End else Arrangement.Start,
    ) {
        Box {
            Surface(
                color = bubbleColor,
                contentColor = contentColor,
                shape = shape,
                modifier = Modifier
                .widthIn(max = 320.dp)
                .clip(shape)
                .combinedClickable(
                    enabled = mine,
                    onClick = { },
                    onLongClick = onLongClick,
                ),
            ) {
                Column(Modifier.padding(horizontal = 12.dp, vertical = 8.dp)) {
                    if (message.isSecret) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Icon(
                                imageVector = Icons.Filled.Lock,
                                 contentDescription = null,
                                 modifier = Modifier.size(12.dp),
                            )
                            Spacer(Modifier.width(4.dp))
                            Text(
                                stringResource(R.string.secret_label),
                                 style = MaterialTheme.typography.labelSmall,
                            )
                        }
                        Spacer(Modifier.height(2.dp))
                    }

                    Text(
                        text = message.text,
                         style = MaterialTheme.typography.bodyLarge,
                    )

                    Spacer(Modifier.height(3.dp))

                    Row(
                        modifier = Modifier.align(Alignment.End),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        if (message.editedAt != null) {
                            Text(
                                text = stringResource(R.string.edited_label),
                                 style = MaterialTheme.typography.labelSmall,
                                 color = contentColor.copy(alpha = 0.72f),
                            )
                            Spacer(Modifier.width(4.dp))
                        }
                        Text(
                            text = formatTime(message.createdAt),
                             style = MaterialTheme.typography.labelSmall,
                             color = contentColor.copy(alpha = 0.72f),
                        )
                        if (mine) {
                            Spacer(Modifier.width(5.dp))
                            val read = message.readAt != null
                            Text(
                                text = if (read) "✓✓" else "✓",
                                 style = MaterialTheme.typography.labelSmall,
                                 fontWeight = FontWeight.Bold,
                                 color = if (read) contentColor else contentColor.copy(alpha = 0.6f),
                            )
                        }
                    }
                }
            }

            DropdownMenu(
                expanded = menuOpen,
                onDismissRequest = onDismissMenu,
            ) {
                if (onEdit != null) {
                    DropdownMenuItem(
                        text = { Text(stringResource(R.string.action_edit)) },
                                     leadingIcon = {
                                         Icon(
                                             imageVector = Icons.Filled.Edit,
                                              contentDescription = null,
                                         )
                                     },
                                     onClick = onEdit,
                    )
                }
                if (onDelete != null) {
                    DropdownMenuItem(
                        text = { Text(stringResource(R.string.action_delete_message)) },
                                     leadingIcon = {
                                         Icon(
                                             imageVector = Icons.Filled.Delete,
                                              contentDescription = null,
                                         )
                                     },
                                     onClick = onDelete,
                    )
                }
            }
        }
    }
}
