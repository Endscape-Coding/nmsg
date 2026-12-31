use cursive::{
    Cursive,
    traits::*,
    views::{Dialog, EditView, LinearLayout, TextView},
};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
};

use crate::session;
use crate::ui::{chat_ui, dialog, valid_login};

fn db_path(server: &str, login: &str) -> n_core::Result<PathBuf> {
    let base = dirs::data_dir().ok_or("Не удалось определить каталог данных")?;
    let profile_dir = base.join("nmsg");
    std::fs::create_dir_all(&profile_dir)?;
    secure_profile_dir(&profile_dir)?;
    let mut slug: String = server
        .trim()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') { c } else { '_' })
        .take(64)
        .collect();
    if slug.is_empty() {
        slug.push_str("server");
    }
    Ok(profile_dir.join(format!("{login}_{slug}.db")))
}

#[cfg(unix)]
fn secure_profile_dir(path: &std::path::Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700))
}

#[cfg(not(unix))]
fn secure_profile_dir(_path: &std::path::Path) -> std::io::Result<()> {
    Ok(())
}

pub fn auth(s: &mut Cursive, register: bool) {
    let title = if register {
        "Регистрация"
    } else {
        "Вход"
    };
    let form = LinearLayout::vertical()
        .child(TextView::new("Сервер HTTPS или localhost"))
        .child(
            EditView::new()
                .content("localhost:8080")
                .on_submit(|s, _| {
                    s.focus_name("login").ok();
                })
                .with_name("server")
                .full_width(),
        )
        .child(TextView::new("\nЛогин"))
        .child(
            EditView::new()
                .on_submit(|s, _| {
                    s.focus_name("pass").ok();
                })
                .with_name("login")
                .full_width(),
        )
        .child(TextView::new("\nПароль"))
        .child(
            EditView::new()
                .secret()
                .on_submit(move |s, _| submit(s, register))
                .with_name("pass")
                .full_width(),
        );

    s.add_layer(
        Dialog::around(form.fixed_width(38))
            .title(title)
            .button("Продолжить", move |s| submit(s, register))
            .button("Назад", |s| {
                s.pop_layer();
            }),
    );
    s.focus_name("login").ok();
}

fn submit(s: &mut Cursive, register: bool) {
    let server = crate::ui::field(s, "server");
    let me = crate::ui::field(s, "login").trim().to_owned();
    let pass = crate::ui::field(s, "pass");

    if !valid_login(&me) {
        return dialog::error(s, "Логин: 4–32 байта, [a-zA-Z0-9_-]");
    }
    if register && let Some(err) = crate::ui::password_error(&pass) {
        return dialog::error(s, err);
    }

    log::info!("Подключение к серверу");

    s.call_on_name("pass", |v: &mut EditView| v.set_content(""));
    session::run(
        s,
        "Подключение…",
        move || {
            let mut client = n_core::Client::try_new(server.clone())?;
            if register {
                client.register(&me, &pass)?;
            } else {
                client.login(&me, &pass)?;
            }
            let storage = Arc::new(Mutex::new(n_core::Storage::open(&db_path(&server, &me)?)?));
            let cursor = storage
                .lock()
                .map_err(|_| "Локальная БД заблокирована")?
                .max_seq_for(&me)?;
            Ok((client, me, cursor, storage))
        },
        |s, (client, me, cursor, storage)| {
            log::info!("Вход выполнен: {}", me);
            chat_ui::show_chat(s, client, me, cursor, storage);
        },
    );
}
