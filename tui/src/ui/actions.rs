use cursive::{
    Cursive,
    traits::*,
    views::{Dialog, EditView},
};
use std::thread;

use crate::session;
use crate::state::chat;
use crate::timeline::clean_inline;
use crate::ui::{chat_ui, dialog, feed, valid_login};

const CACHED_CHATS: usize = 32;

pub fn open_dialog(s: &mut Cursive) {
    if s.screen().len() != 1 || chat(s).sending {
        return;
    }

    s.add_layer(
        Dialog::around(
            EditView::new()
                .on_submit(|s, _| submit(s))
                .with_name("peer")
                .fixed_width(32),
        )
        .title("Логин собеседника")
        .button("Открыть", submit)
        .button("Отмена", |s| {
            s.pop_layer();
        }),
    );
}

pub fn open_from_list(s: &mut Cursive, peer: &str) {
    let peer = peer.trim().to_owned();
    if peer.is_empty() || peer == chat(s).peer || peer == chat(s).me {
        return;
    }

    if chat(s).loaded.contains(&peer) {
        switch_chat(s, peer, Vec::new());
        return;
    }

    let me = chat(s).me.clone();
    let local = chat(s)
        .storage
        .lock()
        .ok()
        .and_then(|storage| storage.history(&me, &peer, 100).ok())
        .unwrap_or_default();
    switch_chat(s, peer.clone(), local);

    let mut client = chat(s).client.clone();
    let sink = s.cb_sink().clone();
    thread::spawn(move || {
        let Ok(history) = client.history(&peer, 100) else {
            return;
        };
        let _ = sink.send(Box::new(move |s| {
            if chat(s).peer != peer {
                return;
            }
            let storage = chat(s).storage.clone();
            if let Ok(mut storage) = storage.lock() {
                let _ = storage.put_messages(&history);
            }
            feed::update(s, history, false);
            chat(s).online = true;
            dialog::status(s);
        }));
    });
}

fn submit(s: &mut Cursive) {
    let peer = crate::ui::field(s, "peer").trim().to_owned();

    if !valid_login(&peer) {
        return dialog::error(s, "Логин: 4–32 байта, [a-zA-Z0-9_-]");
    }
    if peer == chat(s).me {
        return dialog::error(s, "Выберите другого пользователя");
    }

    let me = chat(s).me.clone();
    let local = chat(s)
        .storage
        .lock()
        .ok()
        .and_then(|storage| storage.history(&me, &peer, 100).ok())
        .unwrap_or_default();
    if !local.is_empty() {
        s.pop_layer();
        switch_chat(s, peer.clone(), local);
        let mut client = chat(s).client.clone();
        let sink = s.cb_sink().clone();
        thread::spawn(move || {
            let Ok(history) = client.history(&peer, 100) else {
                return;
            };
            let _ = sink.send(Box::new(move |s| {
                if chat(s).peer != peer {
                    return;
                }
                let storage = chat(s).storage.clone();
                if let Ok(mut storage) = storage.lock() {
                    let _ = storage.put_messages(&history);
                }
                feed::update(s, history, false);
                chat(s).online = true;
                dialog::status(s);
            }));
        });
        return;
    }

    let mut client = chat(s).client.clone();
    session::run(
        s,
        "Загрузка переписки…",
        move || {
            if !client.user_exists(&peer)? {
                return Err("Пользователь не найден".into());
            }
            let history = client.history(&peer, 100)?;
            Ok((peer, history))
        },
        |s, (peer, history)| {
            s.pop_layer();
            switch_chat(s, peer, history);
        },
    );
}

fn switch_chat(s: &mut Cursive, peer: String, history: Vec<n_core::Message>) {
    if let Ok(mut storage) = chat(s).storage.lock() {
        let _ = storage.put_messages(&history);
    }
    if chat(s).editing.take().is_some() {

    } else {
        feed::save_draft(s);
    }
    chat(s).worker = None;
    {
        let c = chat(s);
        if !c.peer.is_empty() {
            if c.timelines.len() >= CACHED_CHATS
                && let Some(key) = c.timelines.keys().find(|key| key.as_str() != peer).cloned()
            {
                c.timelines.remove(&key);
                c.loaded.remove(&key);
            }
            let old = std::mem::take(&mut c.timeline);
            c.timelines.insert(c.peer.clone(), old);
        }
    }

    chat_ui::set_panel_title(s, &peer);
    feed::restore_draft(s, &peer);
    session::spawn_worker(s, peer.clone(), history);

    s.focus_name("input").ok();
    log::info!("Открыт чат: {}", clean_inline(&peer));
    let id = chat(s).index();
    dialog::select_chat(s, id);
    dialog::status(s);
}

pub fn cycle(s: &mut Cursive, dir: i32) {
    let len = chat(s).chats.len();
    if len == 0 {
        return;
    }

    let id = (chat(s).index() as i32 + dir).rem_euclid(len as i32) as usize;
    jump(s, id);
}

pub fn jump(s: &mut Cursive, id: usize) {
    let Some(peer) = chat(s).by_index(id).cloned() else {
        return;
    };
    if peer == chat(s).peer {
        return;
    }

    open_from_list(s, &peer);
}

pub fn send(s: &mut Cursive, text: &str) {
    if chat(s).peer.is_empty() {
        return open_dialog(s);
    }
    if text.trim().is_empty() || chat(s).sending {
        return;
    }
    if text.chars().count() > 10000 {
        return dialog::error(s, "Максимальный размер сообщения — 10 000 символов");
    }

    let c = chat(s);
    let command = match c.editing.clone() {
        Some(id) => session::Command::Edit(id, text.to_owned()),
        None => session::Command::Send(text.to_owned()),
    };
    if let Some(tx) = &c.worker
        && tx.send(command).is_ok()
    {
        c.sending = true;
        dialog::status(s);
    }
}

pub fn start_edit(s: &mut Cursive) {
    if chat(s).sending {
        return;
    }
    let target = {
        let c = chat(s);
        c.timeline
            .last_own(&c.me)
            .map(|m| (m.id.to_string(), m.text.clone()))
    };
    let Some((id, text)) = target else {
        return dialog::error(s, "Нет своих сообщений для изменения");
    };

    feed::save_draft(s);
    chat(s).editing = Some(id);
    s.call_on_name("input", |v: &mut EditView| v.set_content(text));
    s.focus_name("input").ok();
    dialog::status(s);
}

pub fn cancel_edit(s: &mut Cursive) {
    if chat(s).sending {
        return;
    }
    if chat(s).editing.take().is_none() {
        return;
    }
    let peer = chat(s).peer.clone();
    feed::restore_draft(s, &peer);
    dialog::status(s);
}

pub fn delete_message(s: &mut Cursive) {
    if chat(s).sending {
        return;
    }
    let target = {
        let c = chat(s);
        if let Some(id) = &c.editing {
            c.timeline.find_id(id).map(|m| (m.id.to_string(), m.text.clone()))
        } else {
            c.timeline
                .last_own(&c.me)
                .map(|m| (m.id.to_string(), m.text.clone()))
        }
    };
    let Some((id, text)) = target else {
        return dialog::error(s, "Нет своих сообщений для удаления");
    };
    let preview: String = clean_inline(&text).chars().take(80).collect();
    s.add_layer(
        Dialog::text(format!("Удалить сообщение?\n\n{}", preview))
            .title("Удаление сообщения")
            .button("Удалить", move |s| {
                s.pop_layer();
                let c = chat(s);
                if let Some(tx) = &c.worker
                    && tx
                        .send(session::Command::DeleteMessage(id.clone()))
                        .is_ok()
                {
                    c.sending = true;
                    dialog::status(s);
                }
            })
            .button("Отмена", |s| {
                s.pop_layer();
            }),
    );
}

pub fn delete_chat(s: &mut Cursive) {
    let peer = chat(s).peer.clone();
    if peer.is_empty() || chat(s).sending {
        return;
    }
    s.add_layer(
        Dialog::text(format!(
            "Удалить всю переписку с {}?\nСообщения будут удалены у обоих участников.",
            clean_inline(&peer)
        ))
        .title("Удаление чата")
        .button("Удалить", move |s| {
            s.pop_layer();
            let c = chat(s);
            if let Some(tx) = &c.worker
                && tx.send(session::Command::DeleteChat).is_ok()
            {
                c.sending = true;
                dialog::status(s);
            }
        })
        .button("Отмена", |s| {
            s.pop_layer();
        }),
    );
}
