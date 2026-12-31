//! Вся клиентская часть
use std::sync::{Arc, Mutex, MutexGuard};

use reqwest::StatusCode;
use reqwest::blocking::Response;
use uuid::Uuid;

use crate::models::{
    AuthResponse, DeleteChatRes, LatestSeq, Me, Message, PubKey, ReadRes, SecretStatus, SendResult,
    UserExists,
};

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

/// Общее состояние для клиента: статус сети и токены
#[derive(Default)]
struct ClientState {
    access_token: Option<String>,
    refresh_token: Option<String>,
    online: bool,
}

/// Здесь сохраняются URL сервера, состояние клиента (было выше) и блокируется одновременное обновление refresh токна
#[derive(Clone)]
pub struct Client {
    http: reqwest::blocking::Client,
    base_url: String,
    state: Arc<Mutex<ClientState>>,
    refresh_lock: Arc<Mutex<()>>,
}

/// Обработка URL сервера
fn server_url(raw: &str) -> Result<String> {
    let raw = raw.trim();
    let explicit = raw.contains("://");
    let mut url = reqwest::Url::parse(&if explicit {
        raw.to_owned()
    } else {
        format!("https://{raw}")
    })
    .map_err(|_| "Неверный адрес сервера")?;

    if !matches!(url.scheme(), "http" | "https")
        || !url.has_host()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || raw.contains('\\')
    {
        return Err("Укажите адрес сервера без логина, пароля и параметров".into());
    }

    // http можно для локальных, https для остальных
    if !explicit {
        let local = matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
        let scheme = if local { "http" } else { "https" };
        url = reqwest::Url::parse(&format!("{scheme}://{raw}"))
            .map_err(|_| "Некорректный адрес сервера")?;
    }

    if url.scheme() == "http"
        && !matches!(
            url.host_str(),
            Some("localhost" | "127.0.0.1" | "::1" | "[::1]")
        )
    {
        return Err("Незащищённый HTTP разрешён только для localhost".into());
    }

    Ok(url.as_str().trim_end_matches('/').to_owned())
}


fn param(value: &str) -> String {
    reqwest::Url::parse("https://localhost/")
        .unwrap()
        .query_pairs_mut()
        .append_pair("v", value)
        .finish()
        .query()
        .unwrap()[2..]
        .to_owned()
}

/// Обработа json ответов сервера
fn decode<T: serde::de::DeserializeOwned>(response: Response) -> Result<T> {
    use std::io::Read;
    const MAX: u64 = 32 * 1024 * 1024;
    let mut bytes = Vec::new();
    response.take(MAX + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX {
        return Err("Слишком большой ответ сервера".into());
    }
    serde_json::from_slice(&bytes).map_err(|_| {
        log::error!("Некорректный JSON в ответе сервера");
        "Некорректный ответ сервера".into()
    })
}

/// Главная структура клиента
impl Client {
    /// Для пользовательского ввода юзать try_new
    pub fn new(base_url: impl Into<String>) -> Self {
        Self::try_new(base_url).expect("Invalid Nmsg client configuration")
    }

    pub fn try_new(base_url: impl Into<String>) -> Result<Self> {
        use std::time::Duration;
        Ok(Self {
            base_url: server_url(&base_url.into())?,
            http: reqwest::blocking::Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .no_proxy()
                .connect_timeout(Duration::from_secs(5))
                .timeout(Duration::from_secs(15))
                .build()?,
            state: Arc::default(),
            refresh_lock: Arc::default(),
        })
    }

    /// Временный токен (15 минутка)
    pub fn access_token(&self) -> Option<String> {
        self.state().access_token.clone()
    }

    /// Токен для обновления временного токена
    pub fn refresh_token(&self) -> Option<String> {
        self.state().refresh_token.clone()
    }

    /// Аунтефицирован или нет
    pub fn is_authed(&self) -> bool {
        self.state().access_token.is_some()
    }

    /// Восстанавливает сохранённую сессию, например после перезапуска приложения.
    pub fn set_tokens(&self, access_token: impl Into<String>, refresh_token: impl Into<String>) {
        let mut st = self.state();
        st.access_token = Some(access_token.into());
        st.refresh_token = Some(refresh_token.into());
    }

    /// Забывает токены без обращения к серверу.
    pub fn clear_tokens(&self) {
        let mut st = self.state();
        st.access_token = None;
        st.refresh_token = None;
    }

    /// Отзывает refresh-токен на сервере и очищает локальную сессию.
    /// Даже если сервер недоступен, локальные токены сотрутся
    pub fn logout(&mut self) -> Result<()> {
        let saved = { self.state().refresh_token.clone() };
        let rt = match saved {
            Some(rt) => rt,
            None => {
                self.clear_tokens();
                return Ok(());
            }
        };
        let result = self.authed_post("/api/logout", &serde_json::json!({ "refresh_token": rt }));
        self.clear_tokens();
        result.map(|_| ())
    }

    /// Есть ли связь с сервером (по результату последнего запроса)
    pub fn is_online(&self) -> bool {
        self.state().online
    }

    /// Регистрация
    pub fn register(&mut self, login: &str, password: &str) -> Result<AuthResponse> {
        self.authenticate("/api/reg", login, password)
    }

    /// Вход
    pub fn login(&mut self, login: &str, password: &str) -> Result<AuthResponse> {
        self.authenticate("/api/login", login, password)
    }

    /// Запаковка в json и отправка
    fn authenticate(&self, path: &str, login: &str, password: &str) -> Result<AuthResponse> {
        let req = self
            .http
            .post(format!("{}{path}", self.base_url))
            .json(&serde_json::json!({ "login": login, "password": password }));
        self.receive_auth(req, path)
    }

    /// Отправление запроса на вход
    fn receive_auth(
        &self,
        req: reqwest::blocking::RequestBuilder,
        path: &str,
    ) -> Result<AuthResponse> {
        let auth = decode(check_response(self.send(req, path)?)?)?;
        self.set_auth(&auth);
        Ok(auth)
    }

    /// Обновление
    pub fn refresh(&mut self) -> Result<AuthResponse> {
        self.do_refresh()
    }

    /// Запрос на информацию о себе
    pub fn me(&mut self) -> Result<Me> {
        let resp = self.authed_get("/api/me")?;
        decode(resp)
    }

    /// Отправка сообщения
    pub fn send_message(
        &mut self,
        to_login: &str,
        text: &str,
        is_secret: bool,
    ) -> Result<SendResult> {
        let client_msg_id = Uuid::new_v4();
        let body = serde_json::json!({
            "client_msg_id": client_msg_id,
            "to_login": to_login,
            "text": text,
            "is_secret": is_secret,
        });

        let resp = self.authed_post("/api/messages", &body)?;
        decode(resp)
    }

    /// Редактирование сообщения
    pub fn edit_message(&mut self, id: &str, text: &str) -> Result<Message> {
        let id = Uuid::parse_str(id)?;
        let body = serde_json::json!({
            "id": id,
            "text": text,
        });
        let resp = self.authed_post("/api/messages/edit", &body)?;
        decode(resp)
    }

    /// Удаление своего сообщения (на сервере остаётся tombstone для синхронизации)
    pub fn delete_message(&mut self, id: &str) -> Result<Message> {
        let id = Uuid::parse_str(id)?;
        let body = serde_json::json!({ "id": id });
        let resp = self.authed_post("/api/messages/delete", &body)?;
        decode(resp)
    }

    /// Удаляет всю переписку с собеседником
    pub fn delete_chat(&mut self, with: &str) -> Result<DeleteChatRes> {
        let body = serde_json::json!({ "with": with });
        let resp = self.authed_post("/api/chats/delete", &body)?;
        decode(resp)
    }

    /// Синхронизация сообщений с revision > since_seq, включая секретные и удалённые сообщения
    pub fn sync(&mut self, since_seq: i64) -> Result<Vec<Message>> {
        let path = format!("/api/messages/sync?since_seq={}", since_seq);
        let resp = self.authed_get(&path)?;
        decode(resp)
    }

    /// Синхронизация с фильтром по собеседнику
    pub fn sync_with(&mut self, since_seq: i64, with: &str) -> Result<Vec<Message>> {
        let path = format!(
            "/api/messages/sync?since_seq={}&with={}",
            since_seq,
            param(with)
        );
        let resp = self.authed_get(&path)?;
        decode(resp)
    }

    /// Помечает все входящие сообщения от юзера прочитанными
    pub fn read_msg(&mut self, with: &str) -> Result<ReadRes> {
        let body = serde_json::json!({ "with": with });
        let resp = self.authed_post("/api/messages/read", &body)?;
        decode(resp)
    }

    /// Максимальная revision юзера, чтобы не тянуть старое при входе.
    pub fn latest_seq(&mut self) -> Result<i64> {
        let resp = self.authed_get("/api/messages/latest")?;
        let parsed: LatestSeq = decode(resp)?;
        Ok(parsed.seq)
    }

    /// Последние лимиты сообщений с пользователем в хронологическом порядке.
    pub fn history(&mut self, with: &str, limit: i64) -> Result<Vec<Message>> {
        let path = format!("/api/messages/history?with={}&limit={}", param(with), limit);
        let resp = self.authed_get(&path)?;
        decode(resp)
    }

    /// Проверка существования юзера
    pub fn user_exists(&mut self, login: &str) -> Result<bool> {
        let path = format!("/api/users/exists?login={}", param(login));
        let resp = self.authed_get(&path)?;
        let parsed: UserExists = decode(resp)?;
        Ok(parsed.exists)
    }

    /// Настроен ли у текущего пользователя секретный ключ (на потом)
    pub fn secret_status(&mut self) -> Result<bool> {
        let resp = self.authed_get("/api/secret/status")?;
        let parsed: SecretStatus = decode(resp)?;
        Ok(parsed.configured)
    }

    /// Публичный ключ собеседника, им шифруют секретки для него.
    pub fn secret_pubkey(&mut self, login: &str) -> Result<PubKey> {
        let path = format!("/api/secret/pubkey?login={}", param(login));
        let resp = self.authed_get(&path)?;
        decode(resp)
    }

    fn state(&self) -> MutexGuard<'_, ClientState> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn set_auth(&self, auth: &AuthResponse) {
        let mut st = self.state();
        st.access_token = Some(auth.access_token.clone());
        st.refresh_token = Some(auth.refresh_token.clone());
    }

    /// Обновляем токены
    fn do_refresh(&mut self) -> Result<AuthResponse> {
        let lock = self.refresh_lock.clone();
        let _guard = lock.lock().unwrap_or_else(|e| e.into_inner());
        self.refresh_unlocked()
    }

    /// Обновление токенов (принудительное)
    fn refresh_unlocked(&mut self) -> Result<AuthResponse> {
        let rt = self
            .state()
            .refresh_token
            .clone()
            .ok_or("no refresh token")?;
        let req = self
            .http
            .post(format!("{}/api/refresh", self.base_url))
            .json(&serde_json::json!({ "refresh_token": rt }));
        self.receive_auth(req, "/api/refresh")
    }

    /// Обновление, если токены никто не обновил.
    fn refresh_if_stale(&mut self, used_access: Option<&str>) -> Result<()> {
        let lock = self.refresh_lock.clone();
        let _guard = lock.lock().unwrap_or_else(|e| e.into_inner());
        if self.state().access_token.as_deref() != used_access {
            return Ok(());
        }
        self.refresh_unlocked()?;
        Ok(())
    }

    fn authed_get(&mut self, path: &str) -> Result<Response> {
        self.authed(path, None)
    }

    fn authed_post(&mut self, path: &str, body: &serde_json::Value) -> Result<Response> {
        self.authed(path, Some(body))
    }

    fn authed(&mut self, path: &str, body: Option<&serde_json::Value>) -> Result<Response> {
        let url = format!("{}{path}", self.base_url);
        for attempt in 0..=1 {
            let token = self.access_token().ok_or("Требуется вход")?;
            let req = match body {
                Some(data) => self.http.post(&url).json(data),
                None => self.http.get(&url),
            };
            let response = self.send(req.bearer_auth(&token), path)?;
            if attempt == 1 || response.status() != StatusCode::UNAUTHORIZED {
                return check_response(response);
            }
            self.refresh_if_stale(Some(&token))?;
        }
        unreachable!()
    }

    /// Отправка сообщения
    fn send(&self, req: reqwest::blocking::RequestBuilder, path: &str) -> Result<Response> {
        let op = path.split('?').next().unwrap_or_default();
        let resp = req.send().map_err(|e| {
            self.state().online = false;
            let cause = error_chain(&e);
            log::error!("{op}: ошибка соединения: {cause}");
            if e.is_timeout() {
                "Время ожидания истекло".to_string()
            } else {
                format!("Не удалось подключиться: {cause}")
            }
        })?;
        let status = resp.status();
        self.state().online = !status.is_server_error();
        if status.is_server_error() {
            log::error!("{op}: {status}");
        } else if !status.is_success() {
            log::warn!("{op}: {status}");
        } else if op == "/api/messages/sync" {
            log::debug!("{op}: {status}");
        } else {
            log::info!("{op}: {status}");
        }
        Ok(resp)
    }
}

/// Развертывание ошибки (более глубокая причина)
fn error_chain(e: &reqwest::Error) -> String {
    let mut cause = e.to_string();
    let mut src = std::error::Error::source(e);
    while let Some(err) = src {
        cause.push_str(": ");
        cause.push_str(&err.to_string());
        src = err.source();
    }
    cause
}

/// Проверка ответов от сервера
fn check_response(resp: Response) -> Result<Response> {
    use std::io::Read;
    let status = resp.status();
    match status {
        s if s.is_success() => return Ok(resp),
        StatusCode::UNAUTHORIZED => {
            return Err("Проверьте логин и пароль или войдите заново".into());
        }
        StatusCode::CONFLICT => return Err("Логин уже занят".into()),
        StatusCode::TOO_MANY_REQUESTS => {
            return Err("Слишком много запросов. Повторите позже".into());
        }
        _ => {}
    }

    let mut body = Vec::new();
    let _ = resp.take(1024).read_to_end(&mut body);
    let text: String = String::from_utf8_lossy(&body)
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let text = text.trim().to_owned();
    if text.is_empty() {
        return Err(format!("Ошибка сервера: HTTP {status}").into());
    }
    Err(text.into())
}

/// Тестики
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transport_policy() {
        assert_eq!(
            server_url("localhost:8080").unwrap(),
            "http://localhost:8080"
        );
        assert_eq!(server_url("example.org").unwrap(), "https://example.org");
        assert_eq!(
            server_url("http://[::1]:8080").unwrap(),
            "http://[::1]:8080"
        );
        for bad in [
            "http://localhost.example",
            "https://user:pw@example.org",
            "ftp://example.org",
            "https://example.org?x",
        ] {
            assert!(server_url(bad).is_err());
        }
        assert_eq!(param("a&x=1"), "a%26x%3D1");
    }

    #[test]
    fn clones_share_tokens() {
        let a = Client::new("localhost:1");
        a.state().access_token = Some("access-1".to_string());
        a.state().refresh_token = Some("refresh-1".to_string());

        let b = a.clone();
        assert_eq!(b.access_token().as_deref(), Some("access-1"));

        b.state().access_token = Some("access-2".to_string());
        assert_eq!(a.access_token().as_deref(), Some("access-2"));
    }

    #[test]
    fn tokens_can_be_restored_and_cleared() {
        let mut c = Client::new("localhost:1");
        assert!(!c.is_authed());
        c.set_tokens("access-1", "refresh-1");
        assert!(c.is_authed());
        assert_eq!(c.refresh_token().as_deref(), Some("refresh-1"));
        c.clear_tokens();
        assert!(!c.is_authed());
        assert!(c.refresh_token().is_none());
        // Без токенов logout не ходит в сеть и просто завершается успешно.
        assert!(c.logout().is_ok());
    }
}
