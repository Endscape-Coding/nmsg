//! Интеграционные тесты управления секретными ключами (Phase 2).

mod common;

use common::{spawn_app, unique};

#[tokio::test]
async fn secret_routes_require_auth() {
    let app = spawn_app().await;

    for path in ["/api/secret/status", "/api/secret/pubkey?login=somebody"] {
        let resp = app
            .client()
            .get(app.url(path))
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status(), reqwest::StatusCode::UNAUTHORIZED);
    }

    for path in ["/api/secret/setup", "/api/secret/unlock"] {
        let resp = app
            .client()
            .post(app.url(path))
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status(), reqwest::StatusCode::UNAUTHORIZED);
    }
}

#[tokio::test]
async fn status_is_false_before_setup() {
    let app = spawn_app().await;
    let login = unique("secst");
    let reg = app.register(&login, "pass12345").await;
    let token = reg["access_token"].as_str().unwrap();

    let resp = app
        .client()
        .get(app.url("/api/secret/status"))
        .bearer_auth(token)
        .send()
        .await
        .unwrap();
    assert!(resp.status().is_success());

    let body: serde_json::Value = resp.json().await.unwrap();
    assert_eq!(body["configured"], false);
}

#[tokio::test]
async fn pubkey_returns_configured_key() {
    let app = spawn_app().await;
    let login = unique("seckey");
    let reg = app.register(&login, "pass12345").await;
    let token = reg["access_token"].as_str().unwrap();

    sqlx::query(
        "INSERT INTO secret_keys
            (user_login, public_key, code_hash, encryption_salt, encrypted_secret_key)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(&login)
    .bind("public-key-base64")
    .bind("$argon2id$v=19$m=65536,t=3,p=1$c2FsdA$aGFzaA")
    .bind("c2FsdA==")
    .bind("bm9uY2U=")
    .execute(&app.db)
    .await
    .unwrap();

    let status = app
        .client()
        .get(app.url("/api/secret/status"))
        .bearer_auth(token)
        .send()
        .await
        .unwrap();
    let body: serde_json::Value = status.json().await.unwrap();
    assert_eq!(body["configured"], true);

    let resp = app
        .client()
        .get(app.url("/api/secret/pubkey"))
        .bearer_auth(token)
        .query(&[("login", login.as_str())])
        .send()
        .await
        .unwrap();
    assert!(resp.status().is_success());

    let body: serde_json::Value = resp.json().await.unwrap();
    assert_eq!(body["login"], login);
    assert_eq!(body["public_key"], "public-key-base64");
}

#[tokio::test]
async fn pubkey_unknown_user_is_not_found() {
    let app = spawn_app().await;
    let login = unique("secno");
    let reg = app.register(&login, "pass12345").await;
    let token = reg["access_token"].as_str().unwrap();

    let resp = app
        .client()
        .get(app.url("/api/secret/pubkey"))
        .bearer_auth(token)
        .query(&[("login", "ghost_user_xyz")])
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), reqwest::StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn setup_and_unlock_are_stubs() {
    let app = spawn_app().await;
    let login = unique("secstub");
    let reg = app.register(&login, "pass12345").await;
    let token = reg["access_token"].as_str().unwrap();

    for path in ["/api/secret/setup", "/api/secret/unlock"] {
        let resp = app
            .client()
            .post(app.url(path))
            .bearer_auth(token)
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status(), reqwest::StatusCode::NOT_IMPLEMENTED);
    }
}
