pub mod actions;
pub mod auth;
pub mod chat_list;
pub mod chat_ui;
pub mod dialog;
pub mod feed;
mod help;

use cursive::Cursive;

pub fn field(s: &mut Cursive, name: &str) -> String {
    s.call_on_name(name, |v: &mut cursive::views::EditView| {
        v.get_content().to_string()
    })
    .unwrap_or_default()
}

pub fn valid_login(login: &str) -> bool {
    (4..=32).contains(&login.len())
        && login
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}

pub fn password_error(pass: &str) -> Option<&'static str> {
    let len = pass.chars().count();
    if len < 4 {
        Some("Пароль слишком короткий (минимум 4 символа)")
    } else if len > 128 {
        Some("Пароль слишком длинный (максимум 128 символов)")
    } else if pass.trim().is_empty() {
        Some("Пароль не должен состоять из пробелов")
    } else {
        None
    }
}
