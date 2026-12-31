//! Интеграционные тесты отправки, истории и синхронизации сообщений.
//!
//! Тесты проверяют реальные HTTP-обработчики и SQL-запросы на PostgreSQL.
//! Каждый тест стартует с чистой БД (см. `tests/common/mod.rs`).

mod common;

use common::{spawn_app, unique};
use uuid::Uuid;

#[tokio::test]
async fn send_and_history() {
    // Отправленное сообщение сохраняется и возвращается в истории обоих
    // участников в корректном порядке и с правильными отправителем/получателем.
    let app = spawn_app().await;
    let alice = unique("alice");
    let bob = unique("bob");

    let a = app.register(&alice, "pass12345").await;
    app.register(&bob, "pass12345").await;
    let a_tok = a["access_token"].as_str().unwrap();

    let m1 = app.send_msg(a_tok, &bob, "hello", Uuid::new_v4()).await;
    assert!(
        m1["seq"].as_i64().unwrap() > 0,
        "у сообщения должен быть seq"
    );
    assert!(m1["id"].as_str().is_some(), "должен вернуться id сообщения");

    let resp = app
        .client()
        .get(app.url("/api/messages/history"))
        .bearer_auth(a_tok)
        .query(&[("with", bob.as_str()), ("limit", "10")])
        .send()
        .await
        .unwrap();
    assert!(resp.status().is_success());

    let list: Vec<serde_json::Value> = resp.json().await.unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0]["text"], "hello");
    assert_eq!(list[0]["from_login"], alice);
    assert_eq!(list[0]["to_login"], bob);
    assert_eq!(list[0]["is_secret"], false);
}

#[tokio::test]
async fn send_without_token_unauthorized() {
    // Отправка сообщений доступна только с валидным access-токеном.
    let app = spawn_app().await;

    let resp = app
        .client()
        .post(app.url("/api/messages"))
        .json(&serde_json::json!({
            "client_msg_id": Uuid::new_v4(),
            "to_login": "anyone",
            "text": "hello",
            "is_secret": false
        }))
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status(), reqwest::StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn send_to_self_rejected() {
    // Отправитель не может отправить сообщение самому себе: 400 Bad Request.
    let app = spawn_app().await;
    let login = unique("self");
    let reg = app.register(&login, "pass12345").await;
    let token = reg["access_token"].as_str().unwrap();

    let resp = app
        .client()
        .post(app.url("/api/messages"))
        .bearer_auth(token)
        .json(&serde_json::json!({
            "client_msg_id": Uuid::new_v4(),
            "to_login": login,
            "text": "hi me",
            "is_secret": false
        }))
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status(), reqwest::StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn send_to_unknown_user_not_found() {
    // Получатель обязан существовать, иначе 404 Not Found.
    let app = spawn_app().await;
    let login = unique("sender");
    let reg = app.register(&login, "pass12345").await;
    let token = reg["access_token"].as_str().unwrap();

    let resp = app
        .client()
        .post(app.url("/api/messages"))
        .bearer_auth(token)
        .json(&serde_json::json!({
            "client_msg_id": Uuid::new_v4(),
            "to_login": "does_not_exist_xyz",
            "text": "hey",
            "is_secret": false
        }))
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status(), reqwest::StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn send_empty_text_rejected() {
    // Пустой текст сообщения не сохраняется.
    let app = spawn_app().await;
    let a = unique("a1");
    let b = unique("b1");
    let reg = app.register(&a, "pass12345").await;
    app.register(&b, "pass12345").await;
    let token = reg["access_token"].as_str().unwrap();

    let resp = app
        .client()
        .post(app.url("/api/messages"))
        .bearer_auth(token)
        .json(&serde_json::json!({
            "client_msg_id": Uuid::new_v4(),
            "to_login": b,
            "text": "",
            "is_secret": false
        }))
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status(), reqwest::StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn send_too_long_text_rejected() {
    // Верхняя граница текста — 10 000 символов; больше отклоняется с 400.
    let app = spawn_app().await;
    let a = unique("longa");
    let b = unique("longb");
    let reg = app.register(&a, "pass12345").await;
    app.register(&b, "pass12345").await;
    let token = reg["access_token"].as_str().unwrap();

    let resp = app
        .client()
        .post(app.url("/api/messages"))
        .bearer_auth(token)
        .json(&serde_json::json!({
            "client_msg_id": Uuid::new_v4(),
            "to_login": b,
            "text": "x".repeat(100_001),
            "is_secret": false
        }))
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status(), reqwest::StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn idempotent_client_msg_id() {
    // Повторная отправка с тем же client_msg_id не создаёт дубль:
    // возвращается та же запись (id и seq), а текст остаётся от первой отправки.
    let app = spawn_app().await;
    let alice = unique("ia");
    let bob = unique("ib");
    let a = app.register(&alice, "pass12345").await;
    app.register(&bob, "pass12345").await;
    let token = a["access_token"].as_str().unwrap();

    let cid = Uuid::new_v4();
    let r1 = app.send_msg(token, &bob, "first", cid).await;
    let r2 = app.send_msg(token, &bob, "second", cid).await;

    assert_eq!(r1["id"], r2["id"], "id должен совпадать");
    assert_eq!(r1["seq"], r2["seq"], "seq должен совпадать");

    // В истории по-прежнему одно сообщение с исходным текстом.
    let resp = app
        .client()
        .get(app.url("/api/messages/history"))
        .bearer_auth(token)
        .query(&[("with", bob.as_str())])
        .send()
        .await
        .unwrap();
    let list: Vec<serde_json::Value> = resp.json().await.unwrap();
    assert_eq!(list.len(), 1, "дубль не должен появляться");
    assert_eq!(list[0]["text"], "first");
}

#[tokio::test]
async fn send_is_rate_limited_per_user() {
    // Отправка ограничена на пользователя: после исчерпания лимита — 429,
    // а другой пользователь продолжает отправлять.
    let app = spawn_app().await;
    let alice = unique("rlma");
    let bob = unique("rlmb");
    let a = app.register(&alice, "pass12345").await;
    let b = app.register(&bob, "pass12345").await;
    let a_tok = a["access_token"].as_str().unwrap();
    let b_tok = b["access_token"].as_str().unwrap();

    for i in 0..nmsg_server::functions::MESSAGE_LIMIT {
        let resp = app
            .client()
            .post(app.url("/api/messages"))
            .bearer_auth(a_tok)
            .json(&serde_json::json!({
                "client_msg_id": Uuid::new_v4(),
                "to_login": bob,
                "text": format!("msg {i}")
            }))
            .send()
            .await
            .unwrap();

        assert!(
            resp.status().is_success(),
            "сообщение #{i} должно проходить до лимита, а не {:?}",
            resp.status()
        );
    }

    let blocked = app
        .client()
        .post(app.url("/api/messages"))
        .bearer_auth(a_tok)
        .json(&serde_json::json!({
            "client_msg_id": Uuid::new_v4(),
            "to_login": bob,
            "text": "over limit"
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(blocked.status(), reqwest::StatusCode::TOO_MANY_REQUESTS);

    // Лимит считается по логину, поэтому второй пользователь не затронут.
    let other = app
        .client()
        .post(app.url("/api/messages"))
        .bearer_auth(b_tok)
        .json(&serde_json::json!({
            "client_msg_id": Uuid::new_v4(),
            "to_login": alice,
            "text": "from bob"
        }))
        .send()
        .await
        .unwrap();
    assert!(other.status().is_success());
}

#[tokio::test]
async fn sync_returns_only_new() {
    // sync с since_seq возвращает только сообщения с seq строго больше указанного.
    let app = spawn_app().await;
    let alice = unique("sa");
    let bob = unique("sb");
    let a = app.register(&alice, "pass12345").await;
    let b = app.register(&bob, "pass12345").await;

    let a_tok = a["access_token"].as_str().unwrap();
    let b_tok = b["access_token"].as_str().unwrap();

    let m1 = app.send_msg(a_tok, &bob, "one", Uuid::new_v4()).await;
    let m2 = app.send_msg(b_tok, &alice, "two", Uuid::new_v4()).await;

    let since = m1["seq"].as_i64().unwrap();

    let resp = app
        .client()
        .get(app.url("/api/messages/sync"))
        .bearer_auth(a_tok)
        .query(&[("since_seq", since.to_string())])
        .send()
        .await
        .unwrap();
    assert!(resp.status().is_success());

    let list: Vec<serde_json::Value> = resp.json().await.unwrap();
    assert_eq!(list.len(), 1, "должно прийти только новое сообщение");
    assert_eq!(
        list[0]["seq"].as_i64().unwrap(),
        m2["seq"].as_i64().unwrap()
    );
    assert_eq!(list[0]["text"], "two");
}

#[tokio::test]
async fn sync_filtered_by_with() {
    // Параметр `with` оставляет только переписку с указанным пользователем.
    let app = spawn_app().await;
    let a = unique("wa");
    let b = unique("wb");
    let c = unique("wc");
    let ra = app.register(&a, "pass12345").await;
    app.register(&b, "pass12345").await;
    app.register(&c, "pass12345").await;
    let a_tok = ra["access_token"].as_str().unwrap();

    app.send_msg(a_tok, &b, "to-b", Uuid::new_v4()).await;
    app.send_msg(a_tok, &c, "to-c", Uuid::new_v4()).await;

    let resp = app
        .client()
        .get(app.url("/api/messages/sync"))
        .bearer_auth(a_tok)
        .query(&[("since_seq", "0".to_string()), ("with", b.clone())])
        .send()
        .await
        .unwrap();
    assert!(resp.status().is_success());

    let list: Vec<serde_json::Value> = resp.json().await.unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0]["text"], "to-b");
}

#[tokio::test]
async fn latest_returns_max_seq_for_user() {
    // latest отдаёт максимальный seq среди сообщений пользователя.
    let app = spawn_app().await;
    let a = unique("la");
    let b = unique("lb");
    let ra = app.register(&a, "pass12345").await;
    app.register(&b, "pass12345").await;
    let a_tok = ra["access_token"].as_str().unwrap();

    let m = app.send_msg(a_tok, &b, "ping", Uuid::new_v4()).await;
    let expected = m["seq"].as_i64().unwrap();

    let resp = app
        .client()
        .get(app.url("/api/messages/latest"))
        .bearer_auth(a_tok)
        .send()
        .await
        .unwrap();
    assert!(resp.status().is_success());

    let body: serde_json::Value = resp.json().await.unwrap();
    assert_eq!(body["seq"].as_i64().unwrap(), expected);
}

#[tokio::test]
async fn latest_zero_when_no_messages() {
    // У нового пользователя без сообщений latest возвращает 0, а не ошибку.
    let app = spawn_app().await;
    let a = unique("lz");
    let ra = app.register(&a, "pass12345").await;
    let a_tok = ra["access_token"].as_str().unwrap();

    let resp = app
        .client()
        .get(app.url("/api/messages/latest"))
        .bearer_auth(a_tok)
        .send()
        .await
        .unwrap();
    assert!(resp.status().is_success());

    let body: serde_json::Value = resp.json().await.unwrap();
    assert_eq!(body["seq"].as_i64().unwrap(), 0);
}

#[tokio::test]
async fn history_applies_limit_and_returns_oldest_first() {
    // limit берёт последние N сообщений, но отдаёт их в хронологическом порядке.
    let app = spawn_app().await;
    let a = unique("lima");
    let b = unique("limb");
    let ra = app.register(&a, "pass12345").await;
    app.register(&b, "pass12345").await;
    let a_tok = ra["access_token"].as_str().unwrap();

    for text in ["one", "two", "three"] {
        app.send_msg(a_tok, &b, text, Uuid::new_v4()).await;
    }

    let resp = app
        .client()
        .get(app.url("/api/messages/history"))
        .bearer_auth(a_tok)
        .query(&[("with", b.as_str()), ("limit", "2")])
        .send()
        .await
        .unwrap();
    assert!(resp.status().is_success());

    let list: Vec<serde_json::Value> = resp.json().await.unwrap();
    let texts: Vec<&str> = list.iter().map(|m| m["text"].as_str().unwrap()).collect();
    assert_eq!(texts, vec!["two", "three"]);
}

#[tokio::test]
async fn secret_flag_is_persisted() {
    // Флаг is_secret сохраняется в БД и возвращается в истории.
    let app = spawn_app().await;
    let a = unique("seca");
    let b = unique("secb");
    let ra = app.register(&a, "pass12345").await;
    app.register(&b, "pass12345").await;
    let a_tok = ra["access_token"].as_str().unwrap();

    app.send_msg_with_secret(a_tok, &b, "top secret", Uuid::new_v4(), true)
        .await;

    let resp = app
        .client()
        .get(app.url("/api/messages/history"))
        .bearer_auth(a_tok)
        .query(&[("with", b.as_str())])
        .send()
        .await
        .unwrap();
    let list: Vec<serde_json::Value> = resp.json().await.unwrap();

    assert_eq!(list.len(), 1);
    assert_eq!(list[0]["is_secret"], true);
}

#[tokio::test]
async fn history_empty_with_param() {
    // Пустой обязательный параметр `with` — ошибка клиента (400).
    let app = spawn_app().await;
    let a = unique("ha");
    let ra = app.register(&a, "pass12345").await;
    let a_tok = ra["access_token"].as_str().unwrap();

    let resp = app
        .client()
        .get(app.url("/api/messages/history"))
        .bearer_auth(a_tok)
        .query(&[("with", "")])
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status(), reqwest::StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn read_marks_messages_read() {
    // Получатель отмечает входящие сообщения прочитанными,
    // и отправитель видит read_at в истории.
    let app = spawn_app().await;
    let a = unique("ra");
    let b = unique("rb");

    let ra = app.register(&a, "pass12345").await;
    let rb = app.register(&b, "pass12345").await;
    let a_tok = ra["access_token"].as_str().unwrap();
    let b_tok = rb["access_token"].as_str().unwrap();

    app.send_msg(a_tok, &b, "hello", Uuid::new_v4()).await;

    let resp = app
        .client()
        .post(app.url("/api/messages/read"))
        .bearer_auth(b_tok)
        .json(&serde_json::json!({ "with": a }))
        .send()
        .await
        .unwrap();
    assert!(resp.status().is_success());
    let body: serde_json::Value = resp.json().await.unwrap();
    assert_eq!(body["updated"], 1);

    // В истории отправителя у сообщения появился read_at.
    let resp = app
        .client()
        .get(app.url("/api/messages/history"))
        .bearer_auth(a_tok)
        .query(&[("with", b.as_str())])
        .send()
        .await
        .unwrap();
    let list: Vec<serde_json::Value> = resp.json().await.unwrap();
    assert_eq!(list.len(), 1);
    assert!(list[0]["read_at"].is_string());

    // Повторное чтение ничего не меняет.
    let resp = app
        .client()
        .post(app.url("/api/messages/read"))
        .bearer_auth(b_tok)
        .json(&serde_json::json!({ "with": a }))
        .send()
        .await
        .unwrap();
    let body: serde_json::Value = resp.json().await.unwrap();
    assert_eq!(body["updated"], 0);
}

#[tokio::test]
async fn edit_message_updates_text_and_revision() {
    let app = spawn_app().await;
    let alice = unique("ea");
    let bob = unique("eb");
    let a = app.register(&alice, "pass12345").await;
    let b = app.register(&bob, "pass12345").await;
    let a_tok = a["access_token"].as_str().unwrap();
    let b_tok = b["access_token"].as_str().unwrap();

    let sent = app.send_msg(a_tok, &bob, "old", Uuid::new_v4()).await;
    let id = sent["id"].as_str().unwrap();
    let old_rev = sent["revision"].as_i64().unwrap();

    let resp = app
        .client()
        .post(app.url("/api/messages/edit"))
        .bearer_auth(a_tok)
        .json(&serde_json::json!({ "id": id, "text": "new text" }))
        .send()
        .await
        .unwrap();
    assert!(resp.status().is_success());
    let edited: serde_json::Value = resp.json().await.unwrap();
    assert_eq!(edited["text"], "new text");
    assert_eq!(edited["seq"], sent["seq"]);
    assert!(edited["edited_at"].is_string());
    assert!(edited["deleted_at"].is_null());
    let new_rev = edited["revision"].as_i64().unwrap();
    assert!(new_rev > old_rev);

    // История отдаёт отредактированный текст и новые поля.
    let history: Vec<serde_json::Value> = app
        .client()
        .get(app.url("/api/messages/history"))
        .bearer_auth(b_tok)
        .query(&[("with", alice.as_str())])
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(history.len(), 1);
    assert_eq!(history[0]["text"], "new text");
    assert_eq!(history[0]["revision"], new_rev);
    assert!(history[0]["edited_at"].is_string());

    // sync по старой ревизии приносит правку.
    let synced: Vec<serde_json::Value> = app
        .client()
        .get(app.url("/api/messages/sync"))
        .bearer_auth(b_tok)
        .query(&[("since_seq", old_rev.to_string())])
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(synced.len(), 1);
    assert_eq!(synced[0]["text"], "new text");
    assert_eq!(synced[0]["revision"], new_rev);

    // latest теперь возвращает revision, а не seq.
    let latest: serde_json::Value = app
        .client()
        .get(app.url("/api/messages/latest"))
        .bearer_auth(a_tok)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(latest["seq"].as_i64().unwrap(), new_rev);
}

#[tokio::test]
async fn edit_message_permissions_and_validation() {
    let app = spawn_app().await;
    let alice = unique("eva");
    let bob = unique("evb");
    let a = app.register(&alice, "pass12345").await;
    let b = app.register(&bob, "pass12345").await;
    let a_tok = a["access_token"].as_str().unwrap();
    let b_tok = b["access_token"].as_str().unwrap();
    let sent = app.send_msg(a_tok, &bob, "mine", Uuid::new_v4()).await;
    let id = sent["id"].as_str().unwrap();

    // Чужое сообщение редактировать нельзя.
    let resp = app
        .client()
        .post(app.url("/api/messages/edit"))
        .bearer_auth(b_tok)
        .json(&serde_json::json!({ "id": id, "text": "hack" }))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), reqwest::StatusCode::NOT_FOUND);

    // Пустая правка и слишком длинная правка отклоняются.
    for (text, expected) in [
        ("   ", reqwest::StatusCode::BAD_REQUEST),
        (&"x".repeat(10_001), reqwest::StatusCode::BAD_REQUEST),
    ] {
        let resp = app
            .client()
            .post(app.url("/api/messages/edit"))
            .bearer_auth(a_tok)
            .json(&serde_json::json!({ "id": id, "text": text }))
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status(), expected);
    }

    // Без токена — 401.
    let resp = app
        .client()
        .post(app.url("/api/messages/edit"))
        .json(&serde_json::json!({ "id": id, "text": "x" }))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), reqwest::StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn delete_message_creates_tombstone() {
    let app = spawn_app().await;
    let alice = unique("da");
    let bob = unique("db");
    let a = app.register(&alice, "pass12345").await;
    let b = app.register(&bob, "pass12345").await;
    let a_tok = a["access_token"].as_str().unwrap();
    let b_tok = b["access_token"].as_str().unwrap();
    let sent = app.send_msg(a_tok, &bob, "secret text", Uuid::new_v4()).await;
    let id = sent["id"].as_str().unwrap();
    let old_rev = sent["revision"].as_i64().unwrap();

    // Не автор удалить не может.
    let resp = app
        .client()
        .post(app.url("/api/messages/delete"))
        .bearer_auth(b_tok)
        .json(&serde_json::json!({ "id": id }))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), reqwest::StatusCode::NOT_FOUND);

    let resp = app
        .client()
        .post(app.url("/api/messages/delete"))
        .bearer_auth(a_tok)
        .json(&serde_json::json!({ "id": id }))
        .send()
        .await
        .unwrap();
    assert!(resp.status().is_success());
    let tombstone: serde_json::Value = resp.json().await.unwrap();
    assert_eq!(tombstone["text"], "");
    assert!(tombstone["deleted_at"].is_string());
    assert!(tombstone["revision"].as_i64().unwrap() > old_rev);

    // В истории удалённого сообщения нет.
    let history: Vec<serde_json::Value> = app
        .client()
        .get(app.url("/api/messages/history"))
        .bearer_auth(a_tok)
        .query(&[("with", bob.as_str())])
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(history.is_empty());

    // sync возвращает tombstone, чтобы клиент удалил локальную копию.
    let synced: Vec<serde_json::Value> = app
        .client()
        .get(app.url("/api/messages/sync"))
        .bearer_auth(a_tok)
        .query(&[("since_seq", old_rev.to_string())])
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(synced.len(), 1);
    assert!(synced[0]["deleted_at"].is_string());

    // Удалённое сообщение нельзя редактировать.
    let resp = app
        .client()
        .post(app.url("/api/messages/edit"))
        .bearer_auth(a_tok)
        .json(&serde_json::json!({ "id": id, "text": "back" }))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), reqwest::StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn delete_chat_removes_only_pair_for_both_sides() {
    let app = spawn_app().await;
    let alice = unique("ca");
    let bob = unique("cb");
    let carol = unique("cc");
    let a = app.register(&alice, "pass12345").await;
    let b = app.register(&bob, "pass12345").await;
    app.register(&carol, "pass12345").await;
    let a_tok = a["access_token"].as_str().unwrap();
    let b_tok = b["access_token"].as_str().unwrap();

    app.send_msg(a_tok, &bob, "a->b", Uuid::new_v4()).await;
    let last = app.send_msg(b_tok, &alice, "b->a", Uuid::new_v4()).await;
    app.send_msg(a_tok, &carol, "a->c", Uuid::new_v4()).await;
    let rev = last["revision"].as_i64().unwrap();

    let resp = app
        .client()
        .post(app.url("/api/chats/delete"))
        .bearer_auth(a_tok)
        .json(&serde_json::json!({ "with": bob }))
        .send()
        .await
        .unwrap();
    assert!(resp.status().is_success());
    let body: serde_json::Value = resp.json().await.unwrap();
    assert_eq!(body["updated"].as_u64().unwrap(), 2);

    for (tok, peer) in [(a_tok, bob.as_str()), (b_tok, alice.as_str())] {
        let history: Vec<serde_json::Value> = app
            .client()
            .get(app.url("/api/messages/history"))
            .bearer_auth(tok)
            .query(&[("with", peer)])
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert!(history.is_empty());
    }

    // Переписка с третьим пользователем не затронута.
    let history_c: Vec<serde_json::Value> = app
        .client()
        .get(app.url("/api/messages/history"))
        .bearer_auth(a_tok)
        .query(&[("with", carol.as_str())])
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(history_c.len(), 1);
    assert_eq!(history_c[0]["text"], "a->c");

    // sync для bob приносит tombstone'ы пары.
    let synced: Vec<serde_json::Value> = app
        .client()
        .get(app.url("/api/messages/sync"))
        .bearer_auth(b_tok)
        .query(&[("since_seq", rev.to_string())])
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(synced.iter().all(|m| m["deleted_at"].is_string()));

    // Нельзя удалить чат с самим собой или с некорректным логином.
    for peer in [alice.as_str(), "x"] {
        let resp = app
            .client()
            .post(app.url("/api/chats/delete"))
            .bearer_auth(a_tok)
            .json(&serde_json::json!({ "with": peer }))
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status(), reqwest::StatusCode::BAD_REQUEST);
    }
}
