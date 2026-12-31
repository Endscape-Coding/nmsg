//! JNI-мост между n-core и Android-приложением. Данную часть кода писал ИИ, но код был неоднократно проверен на безопасность и работоспособность
//!
//! Все методы синхронные и блокирующие: Kotlin вызывает их с IO-диспетчера.
//! Результаты возвращаются JSON-строками (или примитивами), ошибки исключением (com.nmsg.app.core.CoreException).

use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, LazyLock, Mutex};

use jni::JNIEnv;
use jni::JavaVM;
use jni::objects::{GlobalRef, JClass, JObject, JString, JValue};
use jni::sys::{jboolean, jlong, jstring};
use n_core::{Client, Message, Storage};
use serde_json::json;

const EXCEPTION: &str = "com/nmsg/app/core/CoreException";

static NEXT_ID: AtomicI64 = AtomicI64::new(1);

/// Открытые сессии 1 клиент на приложение (возможно пока что)
/// одновременно защищает и реестр, и операции с сетями/БД
static REGISTRY: LazyLock<Mutex<HashMap<i64, Core>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// Хранилище токенов на стороне приложения (EncryptedSharedPreferences).
/// Регистрируется из Kotlin через nativeSetTokenStore; JNI-обёртка не пишет
/// токены в SQLite, чтобы они не попадали на диск открытым текстом.
struct TokenStore {
    jvm: JavaVM,
    object: GlobalRef,
}

static TOKEN_STORE: LazyLock<Mutex<Option<Arc<TokenStore>>>> = LazyLock::new(|| Mutex::new(None));

struct Core {
    client: Client,
    storage: Storage,
}

fn err_str(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn registry() -> std::sync::MutexGuard<'static, HashMap<i64, Core>> {
    REGISTRY.lock().unwrap_or_else(|e| e.into_inner())
}

fn token_store() -> Option<Arc<TokenStore>> {
    TOKEN_STORE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

/// Вызывает метод TokenStore из Kotlin. Ошибки и Java-исключения не должны
/// ронять сетевые операции: токены просто не сохранятся до следующего раза.
fn token_call<R>(
    f: impl FnOnce(&mut JNIEnv, &JObject<'static>) -> jni::errors::Result<R>,
) -> Option<R> {
    let store = token_store()?;
    let mut env = match store.jvm.attach_current_thread() {
        Ok(env) => env,
        Err(e) => {
            log::warn!("token store: не удалось подключиться к JVM: {e}");
            return None;
        }
    };
    let result = f(&mut env, store.object.as_obj());
    if let Ok(true) = env.exception_check() {
        let _ = env.exception_clear();
        log::warn!("token store: Java-исключение при обращении к EncryptedSharedPreferences");
        return None;
    }
    match result {
        Ok(value) => Some(value),
        Err(e) => {
            log::warn!("token store: ошибка JNI: {e}");
            None
        }
    }
}

/// Получение токенов
fn token_get(key: &str) -> Option<String> {
    token_call(|env, store| {
        let key = env.new_string(key)?;
        let value = env
            .call_method(
                store,
                "get",
                "(Ljava/lang/String;)Ljava/lang/String;",
                &[JValue::Object(&key)],
            )?
            .l()?;
        if value.is_null() {
            return Ok(None);
        }
        let value: String = env.get_string(&JString::from(value))?.into();
        Ok(Some(value))
    })?
}

/// Записать токен в БД
fn token_put(key: &str, value: &str) {
    token_call(|env, store| {
        let key = env.new_string(key)?;
        let value = env.new_string(value)?;
        env.call_method(
            store,
            "put",
            "(Ljava/lang/String;Ljava/lang/String;)V",
            &[JValue::Object(&key), JValue::Object(&value)],
        )?;
        Ok(())
    });
}

/// Стереть токен из БД
fn token_remove(key: &str) {
    token_call(|env, store| {
        let key = env.new_string(key)?;
        env.call_method(
            store,
            "remove",
            "(Ljava/lang/String;)V",
            &[JValue::Object(&key)],
        )?;
        Ok(())
    });
}

impl Core {
    /// Сохраняет актуальные токены в EncryptedSharedPreferences.
    fn save_tokens(&self) {
        if let Some(access) = self.client.access_token() {
            token_put("access_token", &access);
        }
        if let Some(refresh) = self.client.refresh_token() {
            token_put("refresh_token", &refresh);
        }
    }

    /// Убирает токены из зашифрованного хранилища и старый plaintext из SQLite.
    fn clear_saved_tokens(&self) {
        token_remove("access_token");
        token_remove("refresh_token");
        self.forget_legacy_tokens();
    }

    /// Достаёт токены из EncryptedSharedPreferences: при обновлении со старой версии переносит их из SQLite и затирает открытый текст.
    fn load_tokens(&self) -> Option<(String, String)> {
        let saved = match (token_get("access_token"), token_get("refresh_token")) {
            (Some(access), Some(refresh)) if !access.is_empty() && !refresh.is_empty() => {
                Some((access, refresh))
            }
            _ => None,
        };
        if saved.is_some() {
            self.forget_legacy_tokens();
            return saved;
        }

        let legacy_access = self.storage.get("access_token").ok().flatten();
        let legacy_refresh = self.storage.get("refresh_token").ok().flatten();
        match (legacy_access, legacy_refresh) {
            (Some(access), Some(refresh)) if !access.is_empty() && !refresh.is_empty() => {
                token_put("access_token", &access);
                token_put("refresh_token", &refresh);
                self.forget_legacy_tokens();
                Some((access, refresh))
            }
            _ => {
                self.forget_legacy_tokens();
                None
            }
        }
    }

    /// В альфа версии токены временно лежали в SQLite открытым текстом.
    fn forget_legacy_tokens(&self) {
        let _ = self.storage.remove("access_token");
        let _ = self.storage.remove("refresh_token");
    }

    /// Проверка логина
    fn saved_login(&self) -> Result<String, String> {
        match self.storage.get("login").map_err(err_str)? {
            Some(login) if !login.is_empty() => Ok(login),
            _ => Err("Вы не вошли в систему".to_string()),
        }
    }

    /// Состояние Аунтефикации
    fn authed<T>(&mut self, result: n_core::Result<T>) -> Result<T, String> {
        self.save_tokens();
        result.map_err(err_str)
    }

    fn put(&mut self, messages: &[Message]) -> Result<(), String> {
        self.storage.put_messages(messages).map_err(err_str)
    }
}

fn with_core<T>(
    handle: i64,
    f: impl FnOnce(&mut Core) -> Result<T, String>,
) -> Result<T, String> {
    let mut reg = registry();
    let core = reg.get_mut(&handle).ok_or("Сессия закрыта")?;
    f(core)
}

fn string_arg(env: &mut JNIEnv, value: &JString) -> Result<String, String> {
    env.get_string(value)
        .map(String::from)
        .map_err(|e| format!("JNI: {e}"))
}

/// Перевод в json
fn to_json<T: serde::Serialize>(value: &T) -> Result<String, String> {
    serde_json::to_string(value).map_err(err_str)
}

/// Выполняет тело JNI-метода, превращая панику/ошибку в Java-исключение.
fn call<T>(
    env: &mut JNIEnv,
    body: impl FnOnce(&mut JNIEnv) -> Result<T, String>,
) -> Result<T, String> {
    match catch_unwind(AssertUnwindSafe(|| body(env))) {
        Ok(result) => result,
        Err(_) => Err("Внутренняя ошибка core".to_string()),
    }
}

fn fail(env: &mut JNIEnv, message: String) {
    let _ = env.throw_new(EXCEPTION, message);
}

fn return_string(env: &mut JNIEnv, result: Result<String, String>) -> jstring {
    match result {
        Ok(text) => env
            .new_string(text)
            .map(|s| s.into_raw())
            .unwrap_or_else(|_| {
                fail(env, "Не удалось вернуть строку в Java".to_string());
                std::ptr::null_mut()
            }),
        Err(e) => {
            fail(env, e);
            std::ptr::null_mut()
        }
    }
}

fn return_long(env: &mut JNIEnv, result: Result<i64, String>) -> jlong {
    match result {
        Ok(value) => value,
        Err(e) => {
            fail(env, e);
            0
        }
    }
}

fn return_bool(env: &mut JNIEnv, result: Result<bool, String>) -> jboolean {
    match result {
        Ok(value) => value as jboolean,
        Err(e) => {
            fail(env, e);
            false as jboolean
        }
    }
}

/// Инициализация TLS-верификатора на Android (системный TrustManager).
/// На остальных платформах ничего не делает. Должна вызываться до первых
/// сетевых запросов, повторные вызовы безопасны.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_nmsg_app_core_NativeCore_nativeInit(
    env: *mut jni::sys::JNIEnv,
    _class: JClass,
    context: jni::sys::jobject,
) {
    #[cfg(target_os = "android")]
    {
        use jni22::objects::JObject;
        let mut unowned = unsafe { jni22::EnvUnowned::from_raw(env.cast()) };
        let outcome = unowned.with_env(|env| -> jni22::errors::Result<()> {
            let context = unsafe { JObject::from_raw(env, context.cast()) };
            rustls_platform_verifier::android::init_with_env(env, context)
        });
        match outcome.into_outcome() {
            jni22::Outcome::Ok(()) => {}
            err => {
                // Не закрываем приложение: HTTP/localhost всё равно работает,
                // а HTTPS-запросы вернут ошибку соединения. Пишем в stderr,
                // чтобы провал был виден в logcat (лог core на Android отключён).
                let msg = format!("nativeInit: TLS-верификатор не инициализирован: {err:?}");
                eprintln!("{msg}");
                log::error!("{msg}");
            }
        }
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (env, _class, context);
    }
}

/// Регистрирует Kotlin-хранилище токенов (EncryptedSharedPreferences). Вызывается один раз при старте, еще до создания сессий.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_nmsg_app_core_NativeCore_nativeSetTokenStore(
    mut env: JNIEnv,
    _class: JClass,
    store: JObject,
) {
    let result = call(&mut env, |env| {
        let jvm = env.get_java_vm().map_err(err_str)?;
        let object = env.new_global_ref(store).map_err(err_str)?;
        *TOKEN_STORE.lock().unwrap_or_else(|e| e.into_inner()) =
            Some(Arc::new(TokenStore { jvm, object }));
        Ok(())
    });
    if let Err(e) = result {
        fail(&mut env, e);
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_nmsg_app_core_NativeCore_nativeCreate(
    mut env: JNIEnv,
    _class: JClass,
    base_url: JString,
    db_path: JString,
) -> jlong {
    let result = call(&mut env, |env| {
        let base_url = string_arg(env, &base_url)?;
        let db_path = string_arg(env, &db_path)?;
        let client = Client::try_new(base_url).map_err(err_str)?;
        let storage = Storage::open(Path::new(&db_path)).map_err(err_str)?;
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        registry().insert(id, Core { client, storage });
        Ok(id)
    });
    return_long(&mut env, result)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_nmsg_app_core_NativeCore_nativeDestroy(
    mut env: JNIEnv,
    _class: JClass,
    handle: jlong,
) {
    let result = call(&mut env, |_| {
        registry().remove(&handle);
        Ok(())
    });
    if let Err(e) = result {
        fail(&mut env, e);
    }
}

/// Аунтефикация
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_nmsg_app_core_NativeCore_nativeRestoreSession<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
) -> jstring {
    let result = call(&mut env, |_| {
        with_core(handle, |core| {
            let login = core.storage.get("login").map_err(err_str)?;
            match (login, core.load_tokens()) {
                (Some(login), Some((access, refresh))) if !login.is_empty() => {
                    core.client.set_tokens(access, refresh);
                    Ok(Some(login))
                }
                _ => {
                    core.client.clear_tokens();
                    core.clear_saved_tokens();
                    core.storage.wipe_all().map_err(err_str)?;
                    Ok(None)
                }
            }
        })
    });
    match result {
        Ok(Some(login)) => return_string(&mut env, Ok(login)),
        Ok(None) => std::ptr::null_mut(),
        Err(e) => {
            fail(&mut env, e);
            std::ptr::null_mut()
        }
    }
}

fn authenticate(
    env: &mut JNIEnv,
    handle: jlong,
    login: JString,
    password: JString,
    register: bool,
) -> jstring {
    let result = call(env, |env| {
        let login = string_arg(env, &login)?;
        let password = string_arg(env, &password)?;
        with_core(handle, |core| {
            let response = if register {
                core.client.register(&login, &password)
            } else {
                core.client.login(&login, &password)
            };
            let response = core.authed(response)?;
            // Новый вход теперь чистый локальный кэш. Так после смены аккаунта или сервера не всплывают старые чаты и черновики.
            core.storage.wipe_all().map_err(err_str)?;
            core.storage
                .set("login", login.trim())
                .map_err(err_str)?;
            core.save_tokens();
            core.forget_legacy_tokens();
            Ok(response.message)
        })
    });
    return_string(env, result)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_nmsg_app_core_NativeCore_nativeLogin<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
    login: JString<'local>,
    password: JString<'local>,
) -> jstring {
    authenticate(&mut env, handle, login, password, false)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_nmsg_app_core_NativeCore_nativeRegister<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
    login: JString<'local>,
    password: JString<'local>,
) -> jstring {
    authenticate(&mut env, handle, login, password, true)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_nmsg_app_core_NativeCore_nativeLogout(
    mut env: JNIEnv,
    _class: JClass,
    handle: jlong,
) {
    let result = call(&mut env, |_| {
        with_core(handle, |core| {
            core.storage.wipe_all().map_err(err_str)?;
            let _ = core.client.logout();
            core.clear_saved_tokens();
            Ok(())
        })
    });
    if let Err(e) = result {
        fail(&mut env, e);
    }
}

/// Полностью стирает локальные данные и сохранённые токены без сети.
/// Нужен например для завершения выхода который оборвали убив процесс или закрыв приложение..
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_nmsg_app_core_NativeCore_nativeClearLocalData<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
) {
    let result = call(&mut env, |_| {
        with_core(handle, |core| {
            core.client.clear_tokens();
            core.clear_saved_tokens();
            core.storage.wipe_all().map_err(err_str)?;
            Ok(())
        })
    });
    if let Err(e) = result {
        fail(&mut env, e);
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_nmsg_app_core_NativeCore_nativeMe<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
) -> jstring {
    let result = call(&mut env, |_| {
        with_core(handle, |core| {
            let res = core.client.me();
            let me = core.authed(res)?;
            Ok(json!({
                "login": me.login,
                "messages_sent": me.messages_sent,
                "messages_received": me.messages_received,
                "messages_unread": me.messages_unread,
            })
            .to_string())
        })
    });
    return_string(&mut env, result)
}

/// Работа с сообщениями
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_nmsg_app_core_NativeCore_nativeSendMessage<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
    to_login: JString<'local>,
    text: JString<'local>,
    is_secret: jboolean,
) -> jstring {
    let result = call(&mut env, |env| {
        let to_login = string_arg(env, &to_login)?;
        let text = string_arg(env, &text)?;
        let is_secret = is_secret != 0;
        with_core(handle, |core| {
            let from_login = core.saved_login()?;
            let res = core.client.send_message(&to_login, &text, is_secret);
            let res = core.authed(res)?;
            let message = Message {
                id: res.id,
                client_msg_id: uuid::Uuid::new_v4(),
                from_login,
                to_login,
                text,
                seq: res.seq,
                is_secret,
                created_at: res.created_at,
                read_at: None,
                revision: res.revision,
                edited_at: None,
                deleted_at: None,
            };
            core.put(std::slice::from_ref(&message))?;
            Ok(json!({
                "id": res.id,
                "seq": res.seq,
                "revision": res.revision,
                "created_at": res.created_at,
            })
            .to_string())
        })
    });
    return_string(&mut env, result)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_nmsg_app_core_NativeCore_nativeEditMessage<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
    id: JString<'local>,
    text: JString<'local>,
) -> jstring {
    let result = call(&mut env, |env| {
        let id = string_arg(env, &id)?;
        let text = string_arg(env, &text)?;
        with_core(handle, |core| {
            let res = core.client.edit_message(&id, &text);
            let message = core.authed(res)?;
            core.put(std::slice::from_ref(&message))?;
            to_json(&message)
        })
    });
    return_string(&mut env, result)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_nmsg_app_core_NativeCore_nativeDeleteMessage<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
    id: JString<'local>,
) -> jstring {
    let result = call(&mut env, |env| {
        let id = string_arg(env, &id)?;
        with_core(handle, |core| {
            let res = core.client.delete_message(&id);
            let message = core.authed(res)?;
            core.put(std::slice::from_ref(&message))?;
            to_json(&message)
        })
    });
    return_string(&mut env, result)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_nmsg_app_core_NativeCore_nativeDeleteChat<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
    peer: JString<'local>,
) -> jlong {
    let result = call(&mut env, |env| {
        let peer = string_arg(env, &peer)?;
        with_core(handle, |core| {
            let me = core.saved_login()?;
            let res = core.client.delete_chat(&peer);
            let res = core.authed(res)?;
            core.storage.delete_chat(&me, &peer).map_err(err_str)?;
            Ok(res.updated as i64)
        })
    });
    return_long(&mut env, result)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_nmsg_app_core_NativeCore_nativeSync<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
    since_seq: jlong,
) -> jstring {
    let result = call(&mut env, |_| {
        with_core(handle, |core| {
            let res = core.client.sync(since_seq);
            let batch = core.authed(res)?;
            core.put(&batch)?;
            to_json(&batch)
        })
    });
    return_string(&mut env, result)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_nmsg_app_core_NativeCore_nativeSyncWith<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
    since_seq: jlong,
    with: JString<'local>,
) -> jstring {
    let result = call(&mut env, |env| {
        let with = string_arg(env, &with)?;
        with_core(handle, |core| {
            let res = core.client.sync_with(since_seq, &with);
            let batch = core.authed(res)?;
            core.put(&batch)?;
            to_json(&batch)
        })
    });
    return_string(&mut env, result)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_nmsg_app_core_NativeCore_nativeHistory<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
    peer: JString<'local>,
    limit: jlong,
) -> jstring {
    let result = call(&mut env, |env| {
        let peer = string_arg(env, &peer)?;
        with_core(handle, |core| {
            let res = core.client.history(&peer, limit);
            let history = core.authed(res)?;
            core.put(&history)?;
            to_json(&history)
        })
    });
    return_string(&mut env, result)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_nmsg_app_core_NativeCore_nativeLocalHistory<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
    peer: JString<'local>,
    limit: jlong,
) -> jstring {
    let result = call(&mut env, |env| {
        let peer = string_arg(env, &peer)?;
        with_core(handle, |core| {
            let me = core.saved_login()?;
            let history = core.storage.history(&me, &peer, limit).map_err(err_str)?;
            to_json(&history)
        })
    });
    return_string(&mut env, result)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_nmsg_app_core_NativeCore_nativeChats<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
) -> jstring {
    let result = call(&mut env, |_| {
        with_core(handle, |core| {
            let me = core.saved_login()?;
            let chats = core.storage.chats(&me).map_err(err_str)?;
            let mut out = Vec::with_capacity(chats.len());
            for chat in chats {
                let last = core
                    .storage
                    .history(&me, &chat.peer, 1)
                    .map_err(err_str)?
                    .pop();
                let (last_text, last_time, last_from_me) = match last {
                    Some(m) => (
                        m.text,
                        Some(m.created_at),
                        m.from_login == me,
                    ),
                    None => (String::new(), None, false),
                };
                out.push(json!({
                    "peer": chat.peer,
                    "order_seq": chat.order_seq,
                    "unread": chat.unread,
                    "last_text": last_text,
                    "last_time": last_time,
                    "last_from_me": last_from_me,
                }));
            }
            to_json(&out)
        })
    });
    return_string(&mut env, result)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_nmsg_app_core_NativeCore_nativeRead<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
    with: JString<'local>,
) -> jlong {
    let result = call(&mut env, |env| {
        let with = string_arg(env, &with)?;
        with_core(handle, |core| {
            let me = core.saved_login()?;
            let res = core.client.read_msg(&with);
            let res = core.authed(res)?;
            let _ = core.storage.mark_read(&me, &with);
            Ok(res.updated as i64)
        })
    });
    return_long(&mut env, result)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_nmsg_app_core_NativeCore_nativeLatestSeq(
    mut env: JNIEnv,
    _class: JClass,
    handle: jlong,
) -> jlong {
    let result = call(&mut env, |_| {
        with_core(handle, |core| {
            let res = core.client.latest_seq();
            core.authed(res)
        })
    });
    return_long(&mut env, result)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_nmsg_app_core_NativeCore_nativeLocalMaxSeq(
    mut env: JNIEnv,
    _class: JClass,
    handle: jlong,
) -> jlong {
    let result = call(&mut env, |_| {
        with_core(handle, |core| {
            let me = core.saved_login()?;
            core.storage.max_seq_for(&me).map_err(err_str)
        })
    });
    return_long(&mut env, result)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_nmsg_app_core_NativeCore_nativeUserExists<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
    login: JString<'local>,
) -> jboolean {
    let result = call(&mut env, |env| {
        let login = string_arg(env, &login)?;
        with_core(handle, |core| {
            let res = core.client.user_exists(&login);
            core.authed(res)
        })
    });
    return_bool(&mut env, result)
}

// Черновики

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_nmsg_app_core_NativeCore_nativeSetDraft<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
    peer: JString<'local>,
    text: JString<'local>,
) {
    let result = call(&mut env, |env| {
        let peer = string_arg(env, &peer)?;
        let text = string_arg(env, &text)?;
        with_core(handle, |core| {
            if text.is_empty() {
                core.storage.clear_draft(&peer)
            } else {
                core.storage.set_draft(&peer, &text)
            }
            .map_err(err_str)
        })
    });
    if let Err(e) = result {
        fail(&mut env, e);
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_nmsg_app_core_NativeCore_nativeDraft<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
    peer: JString<'local>,
) -> jstring {
    let result = call(&mut env, |env| {
        let peer = string_arg(env, &peer)?;
        with_core(handle, |core| {
            core.storage.draft(&peer).map_err(err_str)
        })
    });
    return_string(&mut env, result)
}
