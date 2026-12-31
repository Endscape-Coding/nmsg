use cursive::{
    Cursive,
    traits::*,
    utils::markup::StyledString,
    views::{Dialog, TextView},
};

use crate::state::chat;
use crate::timeline::{clean_inline, color};

pub fn close_top(s: &mut Cursive) {
    if s.screen().len() > 1 && s.find_name::<Dialog>("busy").is_none() {
        s.pop_layer();
    }
}

pub fn busy_open(s: &mut Cursive, label: &str) {
    s.add_layer(Dialog::text(label).with_name("busy"));
}

pub fn busy_close(s: &mut Cursive) {
    s.pop_layer();
}

pub fn error(s: &mut Cursive, message: impl std::fmt::Display) {
    log::error!("TUI: {message}");
    s.add_layer(
        Dialog::text(message.to_string())
            .title("Ошибка")
            .button("Назад", |s| {
                s.pop_layer();
            }),
    );
}

pub fn status(s: &mut Cursive) {
    let c = chat(s);
    let mut text = StyledString::new();
    text.append_styled(" Nmsg  ", color("accent"));
    if c.online {
        text.append_styled("● в сети", color("ok"));
    } else {
        text.append_styled("● нет связи", color("err"));
    }
    text.append_plain(format!("   {}", clean_inline(&c.me)));
    if !c.peer.is_empty() {
        text.append_styled(format!("  →  {}", clean_inline(&c.peer)), color("warn"));
        text.append_styled(
            format!("   [{}/{}]", c.index(), c.chats.len()),
            color("dim"),
        );
    }
    if c.sending {
        text.append_styled("   Отправка…", color("dim"));
    }
    if c.unread {
        text.append_styled("   ↓ Новые · F2", color("accent"));
    }

    s.call_on_name("status", |v: &mut TextView| v.set_content(text));
}

pub fn chat_list(s: &mut Cursive) {
    super::chat_list::refresh(s);
    status(s);
}

pub fn select_chat(s: &mut Cursive, id: usize) {
    s.call_on_name("chats", |v: &mut super::chat_list::ChatList| {
        let len = v.get_inner().len();
        if len > 0 {
            v.get_inner_mut().set_focus_index(id.min(len - 1));
        }
    });
}
