use std::{sync::mpsc, thread, time::Duration};

use cursive::Cursive;
use n_core::{Client, Message, SendResult};

use crate::state::chat;
use crate::timeline::clean_inline;
use crate::ui::{dialog, feed};

pub enum Command {
    Send(String),
    Edit(String, String),
    DeleteMessage(String),
    DeleteChat,
    Read,
}

enum Outcome {
    Sent(n_core::Result<SendResult>, String),
    Edited(n_core::Result<Message>, String),
    Deleted(n_core::Result<Message>),
    ChatDeleted(n_core::Result<()>),
}

struct WorkerContext {
    client: Client,
    me: String,
    storage: std::sync::Arc<std::sync::Mutex<n_core::Storage>>,
    peer: String,
    cursor: i64,
    generation: u64,
}

pub fn run<T: Send + 'static>(
    s: &mut Cursive,
    label: &str,
    work: impl FnOnce() -> n_core::Result<T> + Send + 'static,
    done: impl FnOnce(&mut Cursive, T) + Send + 'static,
) {
    dialog::busy_open(s, label);
    let sink = s.cb_sink().clone();

    thread::spawn(move || {
        let result = work();
        let _ = sink.send(Box::new(move |s| {
            dialog::busy_close(s);
            match result {
                Ok(data) => done(s, data),
                Err(e) => dialog::error(s, e),
            }
        }));
    });
}

pub fn spawn_worker(s: &mut Cursive, peer: String, history: Vec<Message>) {
    let (tx, rx) = mpsc::channel();
    let c = chat(s);
    c.worker = Some(tx);
    c.generation += 1;
    c.keep_unread();
    c.peer = peer.clone();
    c.loaded.insert(peer.clone());
    c.timeline = c.timelines.remove(&peer).unwrap_or_default();
    c.unread = false;
    c.read_pending = true;
    c.sending = false;
    c.editing = None;
    c.online = true;

    let generation = c.generation;
    let client = c.client.clone();
    let cursor = c.sync_cursor;
    let storage = c.storage.clone();
    let me = c.me.clone();

    if let Some(last) = history.last() {
        let stamp = last.local_time();
        c.set_stamp(&peer, stamp);
    }

    feed::update(s, history, true);

    let sink = s.cb_sink().clone();
    thread::spawn(move || {
        worker(
            WorkerContext {
                client,
                me,
                storage,
                peer,
                cursor,
                generation,
            },
            rx,
            sink,
        )
    });
}

fn apply_outcome(s: &mut Cursive, outcome: Outcome) {
    match outcome {
        Outcome::Sent(result, text) => {
            let mut clear_input = false;
            {
                let c = chat(s);
                c.sending = false;
                if result.is_ok() {
                    let peer = c.peer.clone();
                    c.drafts.remove(&peer);
                    clear_input = true;
                }
            }
            match result {
                Ok(_) => {
                    if clear_input && crate::ui::field(s, "input") == text {
                        s.call_on_name("input", |v: &mut cursive::views::EditView| {
                            v.set_content("");
                        });
                    }
                }
                Err(e) => dialog::error(s, format!("Не удалось отправить: {e}")),
            }
            dialog::status(s);
        }
        Outcome::Edited(result, text) => match result {
            Ok(m) => {
                let clear_input = {
                    let c = chat(s);
                    c.sending = false;
                    c.editing = None;
                    let peer = c.peer.clone();
                    c.drafts.remove(&peer);
                    if let Ok(storage) = c.storage.lock() {
                        let _ = storage.clear_draft(&peer);
                    }
                    true
                };
                if clear_input && crate::ui::field(s, "input") == text {
                    s.call_on_name("input", |v: &mut cursive::views::EditView| {
                        v.set_content("");
                    });
                }
                let active = chat(s).peer.clone();
                if m.from_login == active || m.to_login == active {
                    feed::update(s, vec![m], false);
                } else {
                    chat(s).reload_chats();
                    dialog::chat_list(s);
                }
                dialog::status(s);
            }
            Err(e) => {
                chat(s).sending = false;
                dialog::error(s, format!("Не удалось изменить: {e}"));
                dialog::status(s);
            }
        },
        Outcome::Deleted(result) => match result {
            Ok(m) => {
                let (was_editing, peer) = {
                    let c = chat(s);
                    c.sending = false;
                    let id = m.id.to_string();
                    let was_editing = c.editing.as_deref() == Some(id.as_str());
                    if was_editing {
                        c.editing = None;
                    }
                    (was_editing, c.peer.clone())
                };
                let active = chat(s).peer.clone();
                if m.from_login == active || m.to_login == active {
                    feed::update(s, vec![m], false);
                } else {
                    chat(s).reload_chats();
                    dialog::chat_list(s);
                }
                if was_editing {
                    feed::restore_draft(s, &peer);
                }
                dialog::status(s);
            }
            Err(e) => {
                chat(s).sending = false;
                dialog::error(s, format!("Не удалось удалить сообщение: {e}"));
                dialog::status(s);
            }
        },
        Outcome::ChatDeleted(result) => match result {
            Ok(()) => {
                let peer = {
                    let c = chat(s);
                    c.sending = false;
                    c.editing = None;
                    c.timeline = Default::default();
                    c.timelines.remove(&c.peer);
                    let peer = c.peer.clone();
                    c.loaded.remove(&peer);
                    c.drafts.remove(&peer);
                    if let Ok(mut storage) = c.storage.lock() {
                        let _ = storage.delete_chat(&c.me, &peer);
                    }
                    c.reload_chats();
                    peer
                };
                s.call_on_name("input", |v: &mut cursive::views::EditView| v.set_content(""));
                feed::redraw(s);
                log::info!("Чат удалён: {}", clean_inline(&peer));
                dialog::status(s);
            }
            Err(e) => {
                chat(s).sending = false;
                dialog::error(s, format!("Не удалось удалить чат: {e}"));
                dialog::status(s);
            }
        },
    }
}

fn worker(context: WorkerContext, rx: mpsc::Receiver<Command>, sink: cursive::CbSink) {
    let WorkerContext {
        mut client,
        me,
        storage,
        peer,
        mut cursor,
        generation,
    } = context;
    let mut tick = 0;
    let mut read = false;

    loop {
        let mut outcome = None;
        match rx.recv_timeout(Duration::from_secs(1)) {
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Ok(Command::Read) => read = true,
            Ok(Command::Send(text)) => {
                log::info!("Отправка сообщения: {}", clean_inline(&peer));
                let result = client.send_message(&peer, &text, false);
                if result.is_ok()
                    && let Ok(storage) = storage.lock()
                {
                    let _ = storage.clear_draft(&peer);
                }
                outcome = Some(Outcome::Sent(result, text));
            }
            Ok(Command::Edit(id, text)) => {
                log::info!("Изменение сообщения: {}", clean_inline(&peer));
                let result = client.edit_message(&id, &text);
                if let Ok(message) = &result
                    && let Ok(mut storage) = storage.lock()
                {
                    let _ = storage.put_messages(std::slice::from_ref(message));
                }
                outcome = Some(Outcome::Edited(result, text));
            }
            Ok(Command::DeleteMessage(id)) => {
                log::info!("Удаление сообщения: {}", clean_inline(&peer));
                let result = client.delete_message(&id);
                if let Ok(message) = &result
                    && let Ok(mut storage) = storage.lock()
                {
                    let _ = storage.put_messages(std::slice::from_ref(message));
                }
                outcome = Some(Outcome::Deleted(result));
            }
            Ok(Command::DeleteChat) => {
                log::info!("Удаление чата: {}", clean_inline(&peer));
                let result = client.delete_chat(&peer).map(|_| ());
                if result.is_ok()
                    && let Ok(mut storage) = storage.lock()
                {
                    let _ = storage.delete_chat(&me, &peer);
                }
                outcome = Some(Outcome::ChatDeleted(result));
            }
        }

        if read && client.read_msg(&peer).is_ok() {
            if let Ok(storage) = storage.lock() {
                let _ = storage.mark_read(&me, &peer);
            }
            read = false;
        }

        let result = client.sync(cursor);
        let online = result.is_ok();
        let mut batch = result.unwrap_or_default();
        if let Some(last) = batch.iter().map(|m| m.revision).max() {
            cursor = cursor.max(last);
        }

        tick += 1;
        if tick == 10 {
            tick = 0;
            if let Ok(recent) = client.history(&peer, 100) {
                batch.extend(recent);
            }
        }

        if !batch.is_empty()
            && let Ok(mut storage) = storage.lock()
        {
            let _ = storage.put_messages(&batch);
        }

        let next_cursor = cursor;
        let mut active_batch = Vec::new();
        let delivered = sink
            .send(Box::new(move |s| {
                if chat(s).generation != generation {
                    return;
                }

                if let Some(outcome) = outcome {
                    apply_outcome(s, outcome);
                }

                let mut sidebar_changed = false;
                let online_changed;
                {
                    let c = chat(s);
                    online_changed = c.online != online;
                    c.sync_cursor = next_cursor;
                    c.online = online;

                    let me = c.me.clone();
                    let active = c.peer.clone();
                    for m in batch {
                        if m.from_login == active || m.to_login == active {
                            active_batch.push(m);
                            continue;
                        }

                        let other = if m.from_login == me {
                            m.to_login.clone()
                        } else {
                            m.from_login.clone()
                        };
                        if let Some(timeline) = c.timelines.get_mut(&other) {
                            timeline.merge(&me, &other, vec![m]);
                        }
                        sidebar_changed = true;
                    }
                    if sidebar_changed || !active_batch.is_empty() {
                        c.reload_chats();
                    }
                }

                if !active_batch.is_empty() {
                    feed::update(s, active_batch, false);
                } else if sidebar_changed || online_changed {
                    dialog::chat_list(s);
                }
            }))
            .is_ok();
        if !delivered {
            break;
        }
    }
}
