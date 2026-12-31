//! Серверная проверка пароля

use crate::functions::{PASSWORD_MAX_CHARS, PASSWORD_MIN_CHARS};

/// Логин: 4–32 байта, ASCII [a-zA-Z0-9_-].
/// Юникод запрещён: ломает имена {login}.db и лог-файлы.
pub fn valid_login(login: &str) -> bool {
    (4..=32).contains(&login.len())
        && login
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}

/// Возвращает текст ошибки, если пароль гавно
pub fn password_error(pass: &str) -> Option<&'static str> {
    let len = pass.chars().count();
    if len < PASSWORD_MIN_CHARS {
        return Some("Пароль: минимум 4 символа");
    }
    if len > PASSWORD_MAX_CHARS {
        return Some("Пароль: максимум 128 символов");
    }
    if pass.trim().is_empty() {
        return Some("Пароль не должен состоять из пробелов");
    }
    None
}

/// Проверка длины при входе
pub fn password_too_long(pass: &str) -> bool {
    pass.chars().count() > PASSWORD_MAX_CHARS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn login_rules() {
        assert!(valid_login("alice_1"));
        assert!(valid_login("a-b_c9"));
        assert!(!valid_login("abc"));
        assert!(!valid_login(&"a".repeat(33)));
        assert!(!valid_login("анна"));
        assert!(!valid_login("bad login"));
        assert!(!valid_login("line\nbreak"));
    }

    #[test]
    fn password_rules() {
        assert!(password_error("123").is_some());
        assert!(password_error("1234").is_none());
        assert!(password_error("        ").is_some());
        assert!(password_error("qwerty12").is_none());
        assert!(password_error(&"a".repeat(PASSWORD_MAX_CHARS)).is_none());
        assert!(password_error(&"a".repeat(PASSWORD_MAX_CHARS + 1)).is_some());

        // При слишком большом пароле не дадут и при слишком маленьком тоже.
        assert!(!password_too_long("123"));
        assert!(password_too_long(&"1".repeat(PASSWORD_MAX_CHARS + 1)));
    }
}
