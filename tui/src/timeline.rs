use std::collections::BTreeMap;

use cursive::{style::ColorStyle, utils::markup::StyledString};
use n_core::Message;

pub fn color(name: &str) -> ColorStyle {
    let scheme = &crate::theme::SCHEMES[0];
    ColorStyle::front(cursive::style::Color::from(match name {
        "accent" => scheme.accent,
        "mine" => scheme.accent2,
        "ok" => scheme.ok,
        "warn" => scheme.warn,
        "err" => scheme.err,
        _ => scheme.dim,
    }))
}

fn is_invisible(ch: char) -> bool {
    matches!(
        ch,
        '\u{00ad}'
            | '\u{061c}'
            | '\u{200b}'..='\u{200f}'
            | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}'
            | '\u{feff}'
            | '\u{fff9}'..='\u{fffb}'
            | '\u{e0000}'..='\u{e007f}'
    )
}

pub(crate) fn clean_inline(text: &str) -> String {
    text.chars()
        .filter(|&ch| !ch.is_control() && !is_invisible(ch))
        .collect()
}

fn clean(text: &str) -> String {
    text.replace("\r\n", "\n")
        .replace('\t', "    ")
        .chars()
        .filter(|&ch| ch == '\n' || !(ch.is_control() || is_invisible(ch)))
        .collect()
}

#[derive(Default)]
pub struct Timeline(BTreeMap<i64, Message>);

impl Timeline {
    pub fn merge(&mut self, me: &str, peer: &str, batch: Vec<Message>) -> (bool, bool) {
        let mut changed = false;
        let mut incoming = false;

        for m in batch {
            let theirs = m.from_login == peer && m.to_login == me;
            if !(theirs || m.from_login == me && m.to_login == peer) {
                continue;
            }

            if m.deleted_at.is_some() {
                let keys: Vec<i64> = self
                    .0
                    .iter()
                    .filter(|(_, old)| old.id == m.id && old.revision <= m.revision)
                    .map(|(key, _)| *key)
                    .collect();
                for key in keys {
                    self.0.remove(&key);
                    changed = true;
                }
                continue;
            }

            if let Some(old) = self.0.get(&m.seq) {
                if old.id != m.id || m.revision < old.revision {
                    continue;
                }
                let read_changed = m.read_at.is_some() && old.read_at.is_none();
                let content_changed = m.revision > old.revision
                    && (m.text != old.text
                        || m.edited_at != old.edited_at
                        || m.deleted_at != old.deleted_at);
                if !read_changed && !content_changed {
                    continue;
                }
            } else {
                incoming |= theirs && m.read_at.is_none();
            }

            self.0.insert(m.seq, m);
            changed = true;
        }

        while self.0.len() > 500 {
            self.0.pop_first();
        }

        (changed, incoming)
    }

    pub fn last(&self) -> Option<&Message> {
        self.0.values().next_back()
    }

    pub fn last_own(&self, me: &str) -> Option<&Message> {
        self.0.values().rev().find(|m| m.from_login == me)
    }

    pub fn find_id(&self, id: &str) -> Option<&Message> {
        self.0.values().find(|m| m.id.to_string() == id)
    }

    pub fn render(&self, me: &str) -> StyledString {
        let mut out = StyledString::new();

        if self.0.is_empty() {
            out.append_styled(
                "\n  Здесь пока нет сообщений. Напишите первым!",
                color("dim"),
            );
        }

        let mut day = String::new();
        for m in self.0.values() {
            let date = m.local_date();
            if date != day {
                out.append_styled(format!("  ── {date} ──\n\n"), color("accent"));
                day = date;
            }

            let mine = m.from_login == me;
            if mine {
                out.append_styled("  Вы", color("mine"));
            } else {
                out.append_styled(format!("  {}", clean_inline(&m.from_login)), color("warn"));
            }
            if m.is_secret {
                out.append_styled(" ✱", color("accent"));
            }
            out.append_styled(format!("   {}", m.local_time()), color("dim"));
            if m.edited_at.is_some() {
                out.append_styled("  изм.", color("dim"));
            }

            if mine {
                if m.read_at.is_some() {
                    out.append_styled("  ✓✓", color("ok"));
                } else {
                    out.append_styled("  ✓", color("dim"));
                }
            }

            out.append_plain(format!("\n  {}\n\n", clean(&m.text).replace('\n', "\n  ")));
        }

        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multiline_terminal_text() {
        assert_eq!(
            clean("Привет\r\n世界\x1b[31m\u{202e}\u{200f}\u{e0041}\x07"),
            "Привет\n世界[31m"
        );
        assert_eq!(clean_inline("anna\n\x1b\u{202e}"), "anna");
    }

    #[test]
    fn merges_receipts_without_duplicates() {
        let mut m = Message {
            id: Default::default(),
            client_msg_id: Default::default(),
            from_login: "anna".into(),
            to_login: "john".into(),
            text: "one".into(),
            seq: 1,
            is_secret: false,
            created_at: Default::default(),
            read_at: None,
            revision: 1,
            edited_at: None,
            deleted_at: None,
        };
        let mut later = m.clone();
        later.seq = 2;
        later.revision = 2;
        later.text = "two".into();

        let mut t = Timeline::default();
        t.merge("anna", "john", vec![later, m.clone()]);

        let stale = m.clone();
        m.read_at = Some(m.created_at);
        t.merge("anna", "john", vec![m, stale]);

        let rendered = t.render("anna");
        let text = rendered.source();
        assert_eq!(text.matches("one").count(), 1);
        assert!(text.contains("✓✓") && text.find("one").unwrap() < text.find("two").unwrap());
    }
}
