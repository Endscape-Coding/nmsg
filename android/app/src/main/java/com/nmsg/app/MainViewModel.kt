package com.nmsg.app

import android.app.Application
import android.content.Context
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import com.nmsg.app.core.ChatSummary
import com.nmsg.app.core.CoreRepository
import com.nmsg.app.core.Message
import com.nmsg.app.core.TextRes
import com.nmsg.app.core.Validation
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File

data class UiState(
    val loading: Boolean = true,
    val loggedIn: Boolean = false,
    val server: String = "",
    val me: String = "",
    val chats: List<ChatSummary> = emptyList(),
    val activePeer: String? = null,
    val messages: List<Message> = emptyList(),
    val draft: String = "",
    val online: Boolean = true,
    val authBusy: Boolean = false,
    val authError: String? = null,
    val sending: Boolean = false,
    val error: String? = null,
)

/*Вся логика приложения: вход/регистрация, фоновый sync сервера, открытие чатов, отметка о прочтении и отправка.
 *Сеть и SQLite в core через [CoreRepository], все вызовы уходят на Dispatchers.IO.*/
class MainViewModel(app: Application) : AndroidViewModel(app) {
    private val dbPath = File(app.filesDir, "nmsg.db").absolutePath
    private val prefs = app.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
    private var repo: CoreRepository? = null
    private var repoServer: String? = null

    private fun savedServer(): String =
        prefs.getString(KEY_SERVER, null)?.trim()?.takeIf { it.isNotEmpty() } ?: DEFAULT_SERVER

    private fun rememberServer(server: String) {
        // commit(), а не apply(): адрес должен пережить внезапное завершение процесса.
        prefs.edit().putString(KEY_SERVER, server).commit()
    }

    private fun tr(resId: Int, vararg args: Any): String =
        AppLanguage.text(getApplication(), resId, *args)

    private fun tr(text: TextRes): String =
        AppLanguage.text(getApplication(), text.id, *text.args.toTypedArray())

    private val _state = MutableStateFlow(UiState())
    val state: StateFlow<UiState> = _state.asStateFlow()

    private var cursor = 0L
    private var tick = 0
    private var pollJob: Job? = null
    private var draftJob: Job? = null
    private var logoutJob: Job? = null

    init {
        viewModelScope.launch {
            val server = savedServer()
            val pendingLogout = prefs.getBoolean(KEY_PENDING_LOGOUT, false)
            val login = withContext(Dispatchers.IO) {
                runCatching {
                    val r = ensureRepo(server)
                    if (pendingLogout) {
                        // Прошлый выход не успел завершиться до закрытия процесса:
                        // доводим очистку до конца и не восстанавливаем сессию.
                        r.clearLocalData()
                        prefs.edit().putBoolean(KEY_PENDING_LOGOUT, false).commit()
                        null
                    } else {
                        r.restoreSession()
                    }
                }.getOrNull()
            }
            if (login != null) {
                startSession(login)
            } else {
                _state.update { it.copy(loading = false, server = server) }
            }
        }
    }

    /** Создаёт core под указанный сервер (или переиспользует текущий). Только с IO*/
    private fun ensureRepo(server: String): CoreRepository {
        val existing = repo
        if (existing != null && repoServer == server) return existing
        val fresh = CoreRepository(server, dbPath)
        repo?.close()
        repo = fresh
        repoServer = server
        return fresh
    }

    private suspend fun startSession(login: String) {
        val r = repo ?: return
        val (startCursor, chats) = withContext(Dispatchers.IO) {
            // При пустом локальном кэше начинаем с нуля, иначе серверный
            // latestSeq пропустит все старые переписки и список чатов
            // останется пустым до первого нового сообщения.
            val local = runCatching { r.localMaxSeq() }.getOrDefault(0L)
            local to runCatching { r.chats() }.getOrDefault(emptyList())
        }
        cursor = startCursor
        tick = 0
        _state.update {
            it.copy(
                loading = false,
                loggedIn = true,
                server = repoServer ?: DEFAULT_SERVER,
                authBusy = false,
                authError = null,
                me = login,
                chats = chats,
                activePeer = null,
                messages = emptyList(),
                draft = "",
                online = true,
                sending = false,
                error = null,
            )
        }
        startPolling()
    }

    // Аунтетификация

    fun authenticate(server: String, login: String, password: String, register: Boolean) {
        if (_state.value.authBusy) return
        val trimmed = login.trim()
        val problem = Validation.loginError(trimmed)
            ?: if (register) Validation.passwordError(password) else null
        if (problem != null) {
            _state.update { it.copy(authError = tr(problem)) }
            return
        }

        _state.update { it.copy(authBusy = true, authError = null) }
        viewModelScope.launch {
            // Не даём новому входу открыть БД раньше, чем завершится выход
            // и полная очистка локальных данных.
            logoutJob?.join()
            logoutJob = null
            val serverUrl = server.trim()
            val result = withContext(Dispatchers.IO) {
                val outcome = runCatching {
                    val r = ensureRepo(serverUrl)
                    if (register) r.register(trimmed, password) else r.login(trimmed, password)
                    trimmed
                }
                if (outcome.isSuccess) rememberServer(serverUrl)
                outcome
            }
            result
                .onSuccess { startSession(it) }
                .onFailure { e ->
                    _state.update {
                        it.copy(
                            authBusy = false,
                            authError = e.message ?: tr(R.string.auth_failed),
                        )
                    }
                }
        }
    }

    fun logout() {
        pollJob?.cancel()
        pollJob = null
        draftJob?.cancel()
        draftJob = null
        cursor = 0
        tick = 0
        // Флаг фиксируем синхронно: если процесс убьют до конца сетевого
        // logout, при следующем запуске локальные данные и токены всё равно
        // будут стёрты, а старая сессия не восстановится.
        prefs.edit().putBoolean(KEY_PENDING_LOGOUT, true).commit()
        _state.value = UiState(loading = false, loggedIn = false, server = savedServer())
        val r = repo
        if (r != null) {
            // JNI-выход отзывает токен, стирает токены из хранилища и полностью
            // очищает локальную БД (сообщения, черновики, настройки).
            logoutJob = viewModelScope.launch(Dispatchers.IO) {
                val ok = runCatching { r.logout() }.isSuccess
                if (ok) {
                    prefs.edit().putBoolean(KEY_PENDING_LOGOUT, false).commit()
                }
            }
        }
    }

    //Пулинг соо

    private fun startPolling() {
        pollJob?.cancel()
        pollJob = viewModelScope.launch {
            while (isActive) {
                pollOnce()
                delay(POLL_INTERVAL_MS)
            }
        }
    }

    private data class PollResult(
        val online: Boolean,
        val messages: List<Message>?,
        val chats: List<ChatSummary>?,
    )

    private suspend fun pollOnce() {
        val r = repo ?: return
        val peer = _state.value.activePeer
        val me = _state.value.me
        tick++
        val refreshHistory = peer != null && tick % HISTORY_REFRESH_EVERY == 0

        val result = withContext(Dispatchers.IO) {
            try {
                val batch = r.sync(cursor)
                if (batch.isNotEmpty()) {
                    cursor = maxOf(cursor, batch.maxOf { it.revision })
                    val incomingForActive = peer != null && batch.any {
                        it.fromLogin == peer && it.toLogin == me && it.readAt == null
                    }
                    if (incomingForActive) {
                        runCatching { r.read(peer!!) }
                    }
                }
                val messages = when {
                    peer == null -> null
                    refreshHistory -> runCatching { r.history(peer, 100) }.getOrNull()
                    else -> runCatching { r.localHistory(peer, 100) }.getOrNull()
                }
                val chats = runCatching { r.chats() }.getOrNull()
                PollResult(online = true, messages = messages, chats = chats)
            } catch (_: Exception) {
                PollResult(online = false, messages = null, chats = null)
            }
        }

        _state.update { st ->
            if (!st.loggedIn) {
                st
            } else {
                st.copy(
                    online = result.online,
                    chats = result.chats ?: st.chats,
                    messages = if (st.activePeer == peer && result.messages != null) {
                        result.messages
                    } else {
                        st.messages
                    },
                )
            }
        }
    }

    private fun refreshChats() {
        val r = repo ?: return
        viewModelScope.launch {
            val chats = withContext(Dispatchers.IO) {
                runCatching { r.chats() }.getOrNull()
            } ?: return@launch
            _state.update { if (it.loggedIn) it.copy(chats = chats) else it }
        }
    }

    // Чатеке

    /** Открывает чат из списка, локальный кэш сразу, затем обновление с сервера */
    fun openChat(peer: String) {
        if (peer == _state.value.me) {
            _state.update { it.copy(error = tr(R.string.error_open_self)) }
            return
        }
        viewModelScope.launch {
            val r = repo ?: return@launch
            val (local, draft) = withContext(Dispatchers.IO) {
                val local = runCatching { r.localHistory(peer, 100) }.getOrDefault(emptyList())
                val draft = runCatching { r.draft(peer) }.getOrDefault("")
                local to draft
            }
            _state.update { it.copy(activePeer = peer, messages = local, draft = draft) }

            val refreshed = withContext(Dispatchers.IO) {
                runCatching {
                    r.read(peer)
                    val history = r.history(peer, 100)
                    history to runCatching { r.chats() }.getOrNull()
                }.getOrNull()
            }
            if (refreshed != null) {
                _state.update { st ->
                    if (st.activePeer != peer) {
                        st
                    } else {
                        st.copy(
                            messages = refreshed.first,
                            chats = refreshed.second ?: st.chats,
                            online = true,
                        )
                    }
                }
            }
        }
    }

    // Новый чат по логину: проверяет, что пользователь существует и открывает переписку
    fun startNewChat(peer: String, onResult: (String?) -> Unit) {
        val login = peer.trim()
        if (login == _state.value.me) {
            onResult(tr(R.string.error_own_login))
            return
        }
        Validation.loginError(login)?.let {
            onResult(tr(it))
            return
        }
        viewModelScope.launch {
            val result = withContext(Dispatchers.IO) {
                runCatching {
                    val r = repo ?: error(tr(R.string.error_client_not_ready))
                    if (!r.userExists(login)) {
                        null
                    } else {
                        r.read(login)
                        val history = r.history(login, 100)
                        val draft = runCatching { r.draft(login) }.getOrDefault("")
                        Triple(history, draft, runCatching { r.chats() }.getOrNull())
                    }
                }
            }
            result
                .onSuccess { data ->
                    if (data == null) {
                        onResult(tr(R.string.error_user_not_found, login))
                    } else {
                        _state.update {
                            it.copy(
                                activePeer = login,
                                messages = data.first,
                                draft = data.second,
                                chats = data.third ?: it.chats,
                                online = true,
                            )
                        }
                        onResult(null)
                    }
                }
                .onFailure { e -> onResult(e.message ?: tr(R.string.error_check_user)) }
        }
    }

    fun closeChat() {
        val peer = _state.value.activePeer
        if (peer != null) {
            draftJob?.cancel()
            val text = _state.value.draft
            val r = repo
            if (r != null) {
                viewModelScope.launch(Dispatchers.IO) { runCatching { r.setDraft(peer, text) } }
            }
        }
        _state.update { it.copy(activePeer = null, messages = emptyList(), draft = "") }
        refreshChats()
    }

    fun onDraftChanged(peer: String, text: String) {
        if (_state.value.activePeer != peer) return
        _state.update { it.copy(draft = text) }
        draftJob?.cancel()
        draftJob = viewModelScope.launch {
            delay(400)
            val r = repo ?: return@launch
            withContext(Dispatchers.IO) { runCatching { r.setDraft(peer, text) } }
        }
    }

    //Отправка

    fun sendMessage(text: String, onSent: () -> Unit) {
        val st = _state.value
        val peer = st.activePeer ?: return
        if (st.sending) return
        Validation.messageError(text)?.let { problem ->
            _state.update { it.copy(error = tr(problem)) }
            return
        }

        _state.update { it.copy(sending = true) }
        draftJob?.cancel()
        viewModelScope.launch {
            val result = withContext(Dispatchers.IO) {
                runCatching {
                    val r = repo ?: error(tr(R.string.error_client_not_ready))
                    r.sendMessage(peer, text, isSecret = false)
                    r.setDraft(peer, "")
                    val messages = r.localHistory(peer, 100)
                    val chats = runCatching { r.chats() }.getOrNull()
                    messages to chats
                }
            }
            result
                .onSuccess { (messages, chats) ->
                    _state.update { cur ->
                        val next = cur.copy(
                            sending = false,
                            draft = "",
                            chats = chats ?: cur.chats,
                            online = true,
                        )
                        if (cur.activePeer == peer) next.copy(messages = messages) else next
                    }
                    onSent()
                }
                .onFailure { e ->
                    _state.update {
                        it.copy(
                            sending = false,
                            error = tr(R.string.error_send_failed, e.message ?: tr(R.string.error_network)),
                        )
                    }
                }
        }
    }

    fun editMessage(id: String, text: String, onEdited: () -> Unit) {
        val st = _state.value
        val peer = st.activePeer ?: return
        if (st.sending) return
        Validation.messageError(text)?.let { problem ->
            _state.update { it.copy(error = tr(problem)) }
            return
        }

        _state.update { it.copy(sending = true) }
        viewModelScope.launch {
            val result = withContext(Dispatchers.IO) {
                runCatching {
                    val r = repo ?: error(tr(R.string.error_client_not_ready))
                    r.editMessage(id, text)
                    val messages = r.localHistory(peer, 100)
                    val chats = runCatching { r.chats() }.getOrNull()
                    messages to chats
                }
            }
            result
                .onSuccess { (messages, chats) ->
                    _state.update { cur ->
                        val next = cur.copy(
                            sending = false,
                            chats = chats ?: cur.chats,
                            online = true,
                        )
                        if (cur.activePeer == peer) next.copy(messages = messages) else next
                    }
                    onEdited()
                }
                .onFailure { e ->
                    _state.update {
                        it.copy(
                            sending = false,
                            error = tr(R.string.error_edit_failed, e.message ?: tr(R.string.error_network)),
                        )
                    }
                }
        }
    }

    fun deleteMessage(id: String) {
        val peer = _state.value.activePeer ?: return
        viewModelScope.launch {
            val result = withContext(Dispatchers.IO) {
                runCatching {
                    val r = repo ?: error(tr(R.string.error_client_not_ready))
                    r.deleteMessage(id)
                    val messages = r.localHistory(peer, 100)
                    val chats = runCatching { r.chats() }.getOrNull()
                    messages to chats
                }
            }
            result
                .onSuccess { (messages, chats) ->
                    _state.update { cur ->
                        val next = cur.copy(
                            chats = chats ?: cur.chats,
                            online = true,
                        )
                        if (cur.activePeer == peer) next.copy(messages = messages) else next
                    }
                }
                .onFailure { e ->
                    _state.update {
                        it.copy(
                            error = tr(R.string.error_delete_failed, e.message ?: tr(R.string.error_network)),
                        )
                    }
                }
        }
    }

    fun deleteChat(peer: String) {
        viewModelScope.launch {
            val result = withContext(Dispatchers.IO) {
                runCatching {
                    val r = repo ?: error(tr(R.string.error_client_not_ready))
                    r.deleteChat(peer)
                    r.chats()
                }
            }
            result
                .onSuccess { chats ->
                    _state.update { cur ->
                        if (cur.activePeer == peer) {
                            cur.copy(
                                chats = chats,
                                activePeer = null,
                                messages = emptyList(),
                                draft = "",
                                sending = false,
                                online = true,
                            )
                        } else {
                            cur.copy(chats = chats, online = true)
                        }
                    }
                }
                .onFailure { e ->
                    _state.update {
                        it.copy(error = tr(R.string.error_delete_chat_failed, e.message ?: tr(R.string.error_network)))
                    }
                }
        }
    }

    fun consumeError() {
        _state.update { it.copy(error = null) }
    }

    override fun onCleared() {
        pollJob?.cancel()
        draftJob?.cancel()
        logoutJob?.cancel()
        repo?.close()
        repo = null
        super.onCleared()
    }

    companion object {
        const val DEFAULT_SERVER = "localhost:8080"
        private const val PREFS = "nmsg_settings"
        private const val KEY_SERVER = "server"
        private const val KEY_PENDING_LOGOUT = "pending_logout"
        private const val POLL_INTERVAL_MS = 2_000L
        private const val HISTORY_REFRESH_EVERY = 4
    }
}
