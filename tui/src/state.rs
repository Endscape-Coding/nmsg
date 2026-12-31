use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex},
};

use cursive::Cursive;
use n_core::{Client, Storage};

use crate::session::Command;
use crate::timeline::Timeline;

pub struct Chat {
    pub me: String,
    pub client: Client,
    pub storage: Arc<Mutex<Storage>>,
    pub peer: String,
    pub worker: Option<std::sync::mpsc::Sender<Command>>,
    pub generation: u64,
    pub sending: bool,
    pub online: bool,
    pub unread: bool,
    pub chats: Vec<ChatEntry>,
    pub timelines: HashMap<String, Timeline>,
    pub loaded: HashSet<String>,
    pub sync_cursor: i64,
    pub read_pending: bool,
    pub timeline: Timeline,
    pub drafts: HashMap<String, String>,
    pub editing: Option<String>,
}

#[derive(Clone, Default)]
pub struct ChatEntry {
    pub login: String,
    pub unread: bool,
    pub order: i64,
    pub stamp: String,
}

pub fn chat(s: &mut Cursive) -> &mut Chat {
    s.user_data::<Chat>().expect("chat screen")
}

impl Chat {
    pub fn index(&self) -> usize {
        self.chats
            .iter()
            .position(|e| e.login == self.peer)
            .unwrap_or(0)
    }

    pub fn by_index(&self, id: usize) -> Option<&String> {
        self.chats.get(id).map(|e| &e.login)
    }

    pub fn touch(&mut self, peer: &str, order: i64, unread: bool) {
        let unread = unread && peer != self.peer;
        if let Some(e) = self.chats.iter_mut().find(|e| e.login == peer) {
            e.order = e.order.max(order);
            e.unread |= unread;
        } else {
            self.chats.push(ChatEntry {
                login: peer.to_owned(),
                unread,
                order,
                stamp: String::new(),
            });
        }
    }

    pub fn sort(&mut self) {
        self.chats.sort_by_key(|e| std::cmp::Reverse(e.order));
    }

    pub fn set_stamp(&mut self, peer: &str, stamp: String) {
        if let Some(e) = self.chats.iter_mut().find(|e| e.login == peer) {
            e.stamp = stamp;
        }
    }

    pub fn keep_unread(&mut self) {
        if !self.unread {
            return;
        }
        if let Some(e) = self.chats.iter_mut().find(|e| e.login == self.peer) {
            e.unread = true;
        }
    }

    /// Пересобирает список чатов по локальной БД (порядок, превью, unread).
    pub fn reload_chats(&mut self) {
        let chats = self
            .storage
            .lock()
            .ok()
            .and_then(|storage| storage.chats(&self.me).ok());
        let Some(chats) = chats else {
            return;
        };
        let active = self.peer.clone();
        self.chats = chats
            .into_iter()
            .map(|summary| ChatEntry {
                unread: summary.unread > 0 && summary.peer != active,
                login: summary.peer,
                order: summary.order_seq,
                stamp: summary
                    .last_time
                    .and_then(|time| chrono::DateTime::parse_from_rfc3339(&time).ok())
                    .map(|time| {
                        time.with_timezone(&chrono::Local)
                            .format("%H:%M")
                            .to_string()
                    })
                    .unwrap_or_default(),
            })
            .collect();
        self.sort();
    }

    pub fn mark_sent(&mut self) {
        let pending = self.read_pending
            || self.unread
            || self.chats.iter().any(|e| e.login == self.peer && e.unread);
        if !pending {
            return;
        }

        self.unread = match &self.worker {
            Some(tx) => tx.send(Command::Read).is_err(),
            None => false,
        };
        if !self.unread {
            self.read_pending = false;
            if let Some(e) = self.chats.iter_mut().find(|e| e.login == self.peer) {
                e.unread = false;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(peer: &str) -> Chat {
        Chat {
            me: "me".into(),
            client: Client::new("localhost:1"),
            storage: Arc::new(Mutex::new(Storage::open_in_memory().unwrap())),
            peer: peer.into(),
            worker: None,
            generation: 0,
            sending: false,
            online: true,
            unread: false,
            chats: Vec::new(),
            timelines: Default::default(),
            loaded: Default::default(),
            sync_cursor: 0,
            read_pending: false,
            timeline: Default::default(),
            drafts: Default::default(),
            editing: None,
        }
    }

    #[test]
    fn unread_chat_moves_to_top() {
        let mut c = state("anna");
        c.touch("bob", 10, false);
        c.touch("anna", 20, false);
        c.sort();
        assert_eq!(c.chats[0].login, "anna");

        c.touch("bob", 30, true);
        c.sort();
        assert_eq!(c.chats[0].login, "bob");
        assert!(c.chats[0].unread);
    }

    #[test]
    fn active_chat_is_never_unread() {
        let mut c = state("bob");
        c.touch("bob", 30, true);
        c.sort();
        assert!(!c.chats[0].unread);
    }

    #[test]
    fn leaving_chat_keeps_unread() {
        let mut c = state("bob");
        c.chats.push(ChatEntry {
            login: "bob".into(),
            ..Default::default()
        });
        c.unread = true;
        c.keep_unread();
        assert!(c.chats[0].unread);
    }
}
