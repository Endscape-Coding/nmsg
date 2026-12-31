use cursive::{
    Cursive,
    traits::Nameable,
    view::ScrollStrategy,
    views::{EditView, NamedView, ScrollView, TextView},
};

use n_core::Message;

use crate::state::chat;
use crate::ui::dialog;

pub type Feed = ScrollView<TextView>;

pub fn feed() -> NamedView<Feed> {
    ScrollView::new(TextView::new(
        "\n  Ctrl+T Выберите собеседника, чтобы начать переписку.",
    ))
    .scroll_strategy(ScrollStrategy::StickToBottom)
    .with_name("feed")
}

pub fn update(s: &mut Cursive, batch: Vec<Message>, initial: bool) {
    {
        let c = chat(s);
        let (changed, incoming) = c.timeline.merge(&c.me, &c.peer, batch);
        c.unread |= incoming;
        c.reload_chats();

        if initial || changed {
            let content = c.timeline.render(&c.me);
            s.call_on_name("feed", |v: &mut Feed| {
                let follow = initial || v.is_at_bottom();
                v.get_inner_mut().set_content(content);
                if follow {
                    v.set_scroll_strategy(ScrollStrategy::StickToBottom);
                }
            });
        }
    }

    acknowledge(s);
    if initial {
        chat(s).mark_sent();
    }
    dialog::chat_list(s);
}

pub fn redraw(s: &mut Cursive) {
    let content = {
        let c = chat(s);
        c.reload_chats();
        c.timeline.render(&c.me)
    };
    s.call_on_name("feed", |v: &mut Feed| {
        v.get_inner_mut().set_content(content);
        v.set_scroll_strategy(ScrollStrategy::StickToBottom);
    });
    dialog::chat_list(s);
}

pub fn acknowledge(s: &mut Cursive) {
    if s.screen().len() == 1
        && s.call_on_name("feed", |v: &mut Feed| v.is_at_bottom()) == Some(true)
    {
        chat(s).mark_sent();
    }
}

pub fn save_draft(s: &mut Cursive) {
    let draft = crate::ui::field(s, "input");
    let c = chat(s);
    if !c.peer.is_empty() && !draft.is_empty() {
        c.drafts.insert(c.peer.clone(), draft.clone());
        if let Ok(storage) = c.storage.lock() {
            let _ = storage.set_draft(&c.peer, &draft);
        }
    } else if !c.peer.is_empty() {
        c.drafts.remove(&c.peer);
        if let Ok(storage) = c.storage.lock() {
            let _ = storage.clear_draft(&c.peer);
        }
    }
}

pub fn restore_draft(s: &mut Cursive, peer: &str) {
    let c = chat(s);
    let draft = c
        .drafts
        .remove(peer)
        .or_else(|| {
            c.storage
                .lock()
                .ok()
                .and_then(|storage| storage.draft(peer).ok())
        })
        .unwrap_or_default();
    s.call_on_name("input", |v: &mut EditView| v.set_content(draft));
}
