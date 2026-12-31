//! Главный файл
mod session;
mod state;
mod theme;
mod timeline;
mod ui;

use cursive::{
    Cursive,
    event::{Event, Key},
    views::Dialog,
};

use ui::auth;
use std::io::{self, IsTerminal};
use std::process::Command;

/// Главная функция: чекает в терминале ли мы, инициализирует логгирование и выдает окно регистрации
fn main() {
    if io::stdout().is_terminal() {
        println!("OK")
    } else {
        Command::new("xmessage")
        .args(["-center", &format!("Nmsg\n\nЗапустите программу в терминале!")])
        .status()
        .is_ok();
    }

    if let Err(e) = n_core::init_logging() {
        eprintln!("{e}");
    }

    log::info!("Nmsg TUI v{}", env!("CARGO_PKG_VERSION"));

    let mut siv = cursive::default();
    siv.set_theme(theme::theme());

    siv.add_global_callback(Event::CtrlChar('q'), Cursive::quit);
    siv.add_global_callback(Key::Esc, ui::dialog::close_top);

    siv.add_layer(
        Dialog::text("Личные сообщения\n\nВойдите или создайте аккаунт.")
            .title(" Nmsg ")
            .button("Вход", |s| auth::auth(s, false))
            .button("Регистрация", |s| auth::auth(s, true))
            .button("Выход", Cursive::quit),
    );

    siv.run();
}
