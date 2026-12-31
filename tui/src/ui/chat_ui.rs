use cursive::{
    Cursive,
    event::{Event, Key},
    traits::*,
    view::ScrollStrategy,
    views::{EditView, LinearLayout, Panel, ScrollView, TextView},
};

use n_core::Client;
use n_core::Storage;
use std::sync::{Arc, Mutex};

use crate::state::Chat;
use crate::timeline::clean_inline;
use crate::ui::{actions, chat_list, dialog, feed, help};

pub fn show_chat(
    s: &mut Cursive,
    client: Client,
    me: String,
    sync_cursor: i64,
    storage: Arc<Mutex<Storage>>,
) {
    while !s.screen().is_empty() {
        s.pop_layer();
    }

    s.set_user_data(Chat {
        me,
        client,
        storage,
        peer: String::new(),
        worker: None,
        generation: 0,
        sending: false,
        online: true,
        unread: false,
        chats: Vec::new(),
        timelines: Default::default(),
        loaded: Default::default(),
        sync_cursor,
        read_pending: false,
        timeline: Default::default(),
        drafts: Default::default(),
        editing: None,
    });
    s.user_data::<Chat>().expect("chat screen").reload_chats();
    let layout = LinearLayout::vertical()
        .child(TextView::new("").with_name("status"))
        .child(
            LinearLayout::horizontal()
                .child(Panel::new(chat_list::scrollable()).title(" Чаты "))
                .child(
                    Panel::new(feed::feed())
                        .title(" Переписка ")
                        .full_screen()
                        .with_name("chat_panel"),
                ),
        )
        .child(
            Panel::new(
                EditView::new()
                    .on_submit(actions::send)
                    .with_name("input")
                    .full_width(),
            )
            .title(" Сообщение "),
        )
        .child(TextView::new(
            "Alt+↑↓ чаты · Ctrl+E изменить · Ctrl+D удалить · Ctrl+W удалить чат · Tab панели · F1 помощь · Ctrl+Q выход",
        ));

    s.add_fullscreen_layer(layout);
    crate::ui::chat_list::refresh(s);

    s.add_global_callback(Event::CtrlChar('t'), actions::open_dialog);
    s.add_global_callback(Event::CtrlChar('e'), actions::start_edit);
    s.add_global_callback(Event::CtrlChar('d'), actions::delete_message);
    s.add_global_callback(Event::CtrlChar('w'), actions::delete_chat);
    s.add_global_callback(Event::Key(Key::Esc), actions::cancel_edit);
    s.add_global_callback(Event::Alt(Key::Up), |s| actions::cycle(s, -1));
    s.add_global_callback(Event::Alt(Key::Down), |s| actions::cycle(s, 1));
    s.add_global_callback(Event::Ctrl(Key::Up), |s| actions::cycle(s, -1));
    s.add_global_callback(Event::Ctrl(Key::Down), |s| actions::cycle(s, 1));
    for key in [Event::CtrlChar('h'), Event::Key(Key::F1)] {
        s.add_global_callback(key, help::show);
    }
    for key in [Key::PageUp, Key::PageDown, Key::F2] {
        s.set_on_pre_event(key, move |s| {
            if s.screen().len() != 1 {
                return;
            }
            s.call_on_name("feed", |v: &mut ScrollView<TextView>| {
                if key == Key::F2 {
                    v.set_scroll_strategy(ScrollStrategy::StickToBottom);
                    v.scroll_to_bottom();
                } else {
                    v.on_event(Event::Key(key));
                }
            });
            feed::acknowledge(s);
            dialog::chat_list(s);
        });
    }

    s.focus_name("input").ok();
    dialog::status(s);
}

pub fn set_panel_title(s: &mut Cursive, peer: &str) {
    s.call_on_name("chat_panel", |p: &mut Panel<ScrollView<TextView>>| {
        p.set_title(format!(" Переписка: {} ", clean_inline(peer)));
    });
}
