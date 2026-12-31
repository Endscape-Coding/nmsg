//! Интеграционные тесты регистрации, входа и работы с токенами.
//!
//! Каждый тест получает чистую БД и собственный экземпляр сервера
//! (см. `tests/common/mod.rs`), поэтому тесты можно запускать параллельно.

mod common;

use common::{spawn_app, unique};

#[tokio::test]
async fn reg_returns_tokens() {
    // Успешная регистрация должна вернуть оба токена и приветствие с логином.
    let app = spawn_app().await;
    let login = unique("user");
    let body = app.register(&login, "password123").await;

    let access = body["access_token"].as_str().expect("access_token");
    let refresh = body["refresh_token"].as_str().expect("refresh_token");

    assert!(access.len() > 10, "access-токен выглядит слишком коротким");
    assert!(
        refresh.len() > 10,
        "refresh-токен выглядит слишком коротким"
    );
    assert!(
        body["message"].as_str().unwrap().contains(&login),
        "приветствие должно содержать логин"
    );
}

#[tokio::test]
async fn reg_duplicate_login_conflict() {
    // Повторная регистрация того же логина должна вернуть 409 Conflict.
    let app = spawn_app().await;
    let login = unique("dup");
    app.register(&login, "pass12345").await;

    let resp = app
        .client()
        .post(app.url("/api/reg"))
        .json(&serde_json::json!({ "login": login, "password": "pass12345" }))
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status(), reqwest::StatusCode::CONFLICT);
}

#[tokio::test]
async fn reg_bad_login_rejected() {
    // Слишком короткий логин (меньше 4 символов) отклоняется с 400.
    let app = spawn_app().await;
    let resp = app
        .client()
        .post(app.url("/api/reg"))
        .json(&serde_json::json!({ "login": "ab", "password": "password123" }))
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status(), reqwest::StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn reg_login_with_invalid_chars_rejected() {
    // Логин может содержать только латиницу, цифры, `_` и `-`.
    let app = spawn_app().await;
    let resp = app
        .client()
        .post(app.url("/api/reg"))
        .json(&serde_json::json!({ "login": "bad login!", "password": "password123" }))
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status(), reqwest::StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn reg_short_password_rejected() {
    // Сервер не полагается на клиент: пароль короче 4 символов отклоняется.
    let app = spawn_app().await;
    let resp = app
        .client()
        .post(app.url("/api/reg"))
        .json(&serde_json::json!({
            "login": unique("shortpw"),
            "password": "123"
        }))
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status(), reqwest::StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn reg_long_password_rejected() {
    // Слишком длинный пароль тоже отклоняется, до хеширования.
    let app = spawn_app().await;
    let resp = app
        .client()
        .post(app.url("/api/reg"))
        .json(&serde_json::json!({
            "login": unique("longpw"),
            "password": "a".repeat(129)
        }))
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status(), reqwest::StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn login_ok_and_me_works() {
    // Вход с верным паролем возвращает access-токен, который пускает в /api/me.
    let app = spawn_app().await;
    let login = unique("me");
    app.register(&login, "secret123").await;

    let tokens = app.login(&login, "secret123").await;
    let token = tokens["access_token"].as_str().unwrap();

    let resp = app
        .client()
        .get(app.url("/api/me"))
        .bearer_auth(token)
        .send()
        .await
        .unwrap();

    assert!(resp.status().is_success());
    assert!(resp.text().await.unwrap().contains(&login));
}

#[tokio::test]
async fn login_wrong_password_unauthorized() {
    // Неверный пароль не должен давать токены: 401 Unauthorized.
    let app = spawn_app().await;
    let login = unique("wrong");
    app.register(&login, "correct-password").await;

    let resp = app
        .client()
        .post(app.url("/api/login"))
        .json(&serde_json::json!({ "login": login, "password": "nope" }))
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status(), reqwest::StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn login_unknown_user_uses_same_error_as_wrong_password() {
    let app = spawn_app().await;
    let unknown = app
        .client()
        .post(app.url("/api/login"))
        .json(&serde_json::json!({ "login": "ghost_user_xyz", "password": "x" }))
        .send()
        .await
        .unwrap();
    app.register("known_login", "correct-password").await;
    let wrong_password = app
        .client()
        .post(app.url("/api/login"))
        .json(&serde_json::json!({ "login": "known_login", "password": "wrong-password" }))
        .send()
        .await
        .unwrap();

    assert_eq!(unknown.status(), reqwest::StatusCode::UNAUTHORIZED);
    assert_eq!(wrong_password.status(), reqwest::StatusCode::UNAUTHORIZED);
    assert_eq!(
        unknown.text().await.unwrap(),
        wrong_password.text().await.unwrap()
    );
}

#[tokio::test]
async fn me_without_token_unauthorized() {
    // Защищённый маршрут без заголовка Authorization недоступен.
    let app = spawn_app().await;
    let resp = app.client().get(app.url("/api/me")).send().await.unwrap();

    assert_eq!(resp.status(), reqwest::StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn me_with_invalid_token_unauthorized() {
    // Битая строка вместо JWT должна приводить к 401, а не к падению сервера.
    let app = spawn_app().await;
    let resp = app
        .client()
        .get(app.url("/api/me"))
        .bearer_auth("not-a-valid-jwt")
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status(), reqwest::StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn refresh_rotates_token() {
    // Refresh-токен одноразовый: после обмена старый перестаёт работать,
    // а новый access-токен сразу доступен для защищённых маршрутов.
    let app = spawn_app().await;
    let login = unique("refr");
    let reg = app.register(&login, "password1").await;
    let old_refresh = reg["refresh_token"].as_str().unwrap().to_string();

    let resp = app
        .client()
        .post(app.url("/api/refresh"))
        .json(&serde_json::json!({ "refresh_token": old_refresh }))
        .send()
        .await
        .unwrap();
    assert!(resp.status().is_success());

    let body: serde_json::Value = resp.json().await.unwrap();
    let new_refresh = body["refresh_token"].as_str().unwrap().to_string();
    let new_access = body["access_token"].as_str().unwrap();

    assert_ne!(new_refresh, old_refresh, "refresh-токен должен меняться");
    assert!(
        !new_access.is_empty(),
        "должен вернуться новый access-токен"
    );

    // Новый access-токен работает.
    let me = app
        .client()
        .get(app.url("/api/me"))
        .bearer_auth(new_access)
        .send()
        .await
        .unwrap();
    assert!(me.status().is_success());

    // Старый refresh-токен больше не действителен.
    let again = app
        .client()
        .post(app.url("/api/refresh"))
        .json(&serde_json::json!({ "refresh_token": old_refresh }))
        .send()
        .await
        .unwrap();
    assert_eq!(again.status(), reqwest::StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn refresh_bad_token_unauthorized() {
    // Случайный refresh-токен не должен находиться в таблице сессий.
    let app = spawn_app().await;
    let resp = app
        .client()
        .post(app.url("/api/refresh"))
        .json(&serde_json::json!({ "refresh_token": "deadbeef" }))
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status(), reqwest::StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn logout_revokes_refresh_token() {
    // После выхода refresh-токен больше не обменивается на новый access.
    let app = spawn_app().await;
    let login = unique("out");
    let reg = app.register(&login, "password1").await;
    let access = reg["access_token"].as_str().unwrap();
    let refresh = reg["refresh_token"].as_str().unwrap().to_string();

    let resp = app
        .client()
        .post(app.url("/api/logout"))
        .bearer_auth(access)
        .json(&serde_json::json!({ "refresh_token": refresh }))
        .send()
        .await
        .unwrap();
    assert!(resp.status().is_success());

    let again = app
        .client()
        .post(app.url("/api/refresh"))
        .json(&serde_json::json!({ "refresh_token": refresh }))
        .send()
        .await
        .unwrap();
    assert_eq!(again.status(), reqwest::StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn logout_without_token_unauthorized() {
    // Выход — защищённый маршрут: без access-токена 401.
    let app = spawn_app().await;
    let resp = app
        .client()
        .post(app.url("/api/logout"))
        .json(&serde_json::json!({ "refresh_token": "deadbeef" }))
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status(), reqwest::StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn reg_is_rate_limited() {
    // После пяти регистраций с одного адреса следующие попытки получают 429.
    let app = spawn_app().await;

    for i in 0..5 {
        let resp = app
            .client()
            .post(app.url("/api/reg"))
            .json(&serde_json::json!({
                "login": unique("rlreg"),
                "password": "password123"
            }))
            .send()
            .await
            .unwrap();

        assert!(
            resp.status().is_success(),
            "регистрация #{i} должна проходить до лимита, а не {:?}",
            resp.status()
        );
    }

    let resp = app
        .client()
        .post(app.url("/api/reg"))
        .json(&serde_json::json!({
            "login": unique("rlreg"),
            "password": "password123"
        }))
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status(), reqwest::StatusCode::TOO_MANY_REQUESTS);
}

#[tokio::test]
async fn login_is_rate_limited() {
    // После десяти неудачных попыток входа с одного адреса следующие получают 429.
    let app = spawn_app().await;
    let login = unique("rllogin");
    app.register(&login, "password123").await;

    for _ in 0..10 {
        let resp = app
            .client()
            .post(app.url("/api/login"))
            .json(&serde_json::json!({ "login": login, "password": "wrong" }))
            .send()
            .await
            .unwrap();

        assert_eq!(resp.status(), reqwest::StatusCode::UNAUTHORIZED);
    }

    let resp = app
        .client()
        .post(app.url("/api/login"))
        .json(&serde_json::json!({ "login": login, "password": "wrong" }))
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status(), reqwest::StatusCode::TOO_MANY_REQUESTS);
}

#[tokio::test]
async fn rate_limit_is_per_route() {
    // Лимит входа не должен блокировать регистрацию и наоборот.
    let app = spawn_app().await;

    for _ in 0..10 {
        let resp = app
            .client()
            .post(app.url("/api/login"))
            .json(&serde_json::json!({ "login": "ghost_rate_limit", "password": "x" }))
            .send()
            .await
            .unwrap();

        assert_eq!(resp.status(), reqwest::StatusCode::UNAUTHORIZED);
    }

    let blocked = app
        .client()
        .post(app.url("/api/login"))
        .json(&serde_json::json!({ "login": "ghost_rate_limit", "password": "x" }))
        .send()
        .await
        .unwrap();
    assert_eq!(blocked.status(), reqwest::StatusCode::TOO_MANY_REQUESTS);

    // Регистрация — отдельный маршрут со своим лимитом.
    let resp = app
        .client()
        .post(app.url("/api/reg"))
        .json(&serde_json::json!({
            "login": unique("afterlimit"),
            "password": "password123"
        }))
        .send()
        .await
        .unwrap();
    assert!(resp.status().is_success());
}

#[tokio::test]
async fn logout_does_not_revoke_other_users_session() {
    // Чужой refresh-токен нельзя погасить от имени другого пользователя.
    let app = spawn_app().await;
    let alice = unique("alice");
    let bob = unique("bob");
    let alice_reg = app.register(&alice, "alicepass").await;
    let bob_reg = app.register(&bob, "bobpass1").await;

    let alice_access = alice_reg["access_token"].as_str().unwrap();
    let bob_refresh = bob_reg["refresh_token"].as_str().unwrap().to_string();

    let resp = app
        .client()
        .post(app.url("/api/logout"))
        .bearer_auth(alice_access)
        .json(&serde_json::json!({ "refresh_token": bob_refresh }))
        .send()
        .await
        .unwrap();
    assert!(resp.status().is_success());

    // Сессия bob осталась живой.
    let bob_refresh_again = app
        .client()
        .post(app.url("/api/refresh"))
        .json(&serde_json::json!({ "refresh_token": bob_refresh }))
        .send()
        .await
        .unwrap();
    assert!(bob_refresh_again.status().is_success());
}

#[tokio::test]
async fn me_returns_message_stats() {
    // /api/me отдаёт JSON с логином и статистикой сообщений.
    let app = spawn_app().await;
    let alice = unique("mea");
    let bob = unique("meb");

    let reg = app.register(&alice, "pass12345").await;
    app.register(&bob, "pass12345").await;
    let token = reg["access_token"].as_str().unwrap();

    app.send_msg(token, &bob, "one", uuid::Uuid::new_v4()).await;
    app.send_msg(token, &bob, "two", uuid::Uuid::new_v4()).await;

    let resp = app
        .client()
        .get(app.url("/api/me"))
        .bearer_auth(token)
        .send()
        .await
        .unwrap();
    assert!(resp.status().is_success());

    let body: serde_json::Value = resp.json().await.unwrap();
    assert_eq!(body["login"], alice);
    assert_eq!(body["messages_sent"], 2);
    assert_eq!(body["messages_received"], 0);
    assert_eq!(body["messages_unread"], 0);
}
