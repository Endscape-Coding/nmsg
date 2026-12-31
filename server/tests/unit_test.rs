//! Юнит-тесты чистых функций: хеширование паролей, SHA-256 и refresh-токены.
//!
//! Эти тесты не требуют PostgreSQL и запускаются мгновенно.

use std::time::Duration;

use nmsg_server::functions::{genrtoken, hash_pass, sha256_hex, verify_pass, RateLimiter};

#[test]
fn hash_pass_and_verify_ok() {
    // Argon2-хеш имеет формат PHC и подтверждает правильный пароль.
    let h = hash_pass("qwerty123").expect("hash");
    assert!(h.starts_with("$argon2"), "ожидался PHC-формат: {h}");
    assert!(verify_pass("qwerty123", &h));
}

#[test]
fn hash_pass_uses_random_salt() {
    // Одинаковые пароли должны давать разные хеши из-за случайной соли,
    // но оба хеша обязаны подтверждать исходный пароль.
    let h1 = hash_pass("same-password").unwrap();
    let h2 = hash_pass("same-password").unwrap();

    assert_ne!(h1, h2, "соль должна быть случайной");
    assert!(verify_pass("same-password", &h1));
    assert!(verify_pass("same-password", &h2));
}

#[test]
fn verify_pass_wrong() {
    // Неверный пароль, пустая строка и мусор вместо хеша не проходят проверку.
    let h = hash_pass("qwerty123").unwrap();

    assert!(!verify_pass("wrong", &h));
    assert!(!verify_pass("", &h));
    assert!(!verify_pass("qwerty123", "not-a-hash"));
}

#[test]
fn sha256_hex_is_deterministic() {
    // SHA-256 детерминирован, возвращает 64 hex-символа и совпадает
    // с известным тестовым вектором для строки "abc".
    assert_eq!(
        sha256_hex("abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(sha256_hex("abc"), sha256_hex("abc"));
    assert_ne!(sha256_hex("abc"), sha256_hex("abd"));
    assert_eq!(sha256_hex("abc").len(), 64);
}

#[test]
fn ratelimit_allows_up_to_limit() {
    // Лимитер пропускает ровно `limit` запросов, а следующий с тем же ключом
    // отклоняет. Другие ключи считаются независимо.
    let limiter = RateLimiter::new();
    let window = Duration::from_secs(60);

    for _ in 0..3 {
        assert!(limiter.allow("127.0.0.1:/api/login", 3, window));
    }

    assert!(
        !limiter.allow("127.0.0.1:/api/login", 3, window),
        "запрос сверх лимита должен быть отклонён"
    );
    assert!(
        limiter.allow("127.0.0.2:/api/login", 3, window),
        "другой адрес не должен блокироваться"
    );
}

#[test]
fn ratelimit_window_expires() {
    // Запросы старше окна больше не учитываются.
    let limiter = RateLimiter::new();
    let expired = Duration::ZERO;

    assert!(limiter.allow("key", 1, expired));
    assert!(
        limiter.allow("key", 1, expired),
        "окно нулевой длины считается уже истёкшим"
    );
}

#[test]
fn genrtoken_is_hex_and_unique() {
    // Refresh-токен — 32 случайных байта в hex (64 символа), каждый раз новый.
    let a = genrtoken();
    let b = genrtoken();

    assert_eq!(a.len(), 64, "32 байта должны давать 64 hex-символа");
    assert!(
        a.chars().all(|c| c.is_ascii_hexdigit()),
        "токен должен состоять только из hex-символов: {a}"
    );
    assert_ne!(a, b, "два токена не должны совпадать");
}
