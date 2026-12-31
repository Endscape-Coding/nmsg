use std::sync::Arc;

use cursive::{
    Cursive, Rect,
    event::{Callback, Event, EventResult, Key, MouseButton, MouseEvent},
    style::PaletteStyle,
    utils::markup::StyledString,
    vec::Vec2,
    view::{
        Nameable, Resizable, View,
        scroll::{Scroller, draw, layout, on_event},
    },
    views::ScrollView,
};

use crate::timeline::{clean_inline, color};

const LOGIN_WIDTH: usize = 12;

type Submit = Arc<dyn Fn(&mut Cursive, &str) + Send + Sync>;

fn truncate(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        return s.to_owned();
    }
    let mut out: String = s.chars().take(n.saturating_sub(1)).collect();
    out.push('…');
    out
}

#[derive(Clone, Default)]
pub struct Entry {
    pub login: String,
    pub stamp: String,
    pub unread: bool,
    pub active: bool,
}

pub struct ChatListView {
    entries: Vec<Entry>,
    focus: usize,
    active: Option<String>,
    scroll_pending: bool,
    scroller: cursive::view::scroll::Core,
    submit: Option<Submit>,
    last_size: Vec2,
}

impl Default for ChatListView {
    fn default() -> Self {
        Self::new()
    }
}

impl ChatListView {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
            focus: 0,
            active: None,
            scroll_pending: false,
            scroller: Default::default(),
            submit: None,
            last_size: Vec2::zero(),
        }
    }

    pub fn set_entries(&mut self, entries: Vec<Entry>, active_login: &str) {
        let active_changed = self.active.as_deref() != Some(active_login);
        let selected = self.entries.get(self.focus).map(|e| e.login.clone());
        self.entries = entries;
        self.active = Some(active_login.to_owned());
        self.focus = if active_changed {
            self.position(active_login).unwrap_or(0)
        } else {
            selected
                .and_then(|login| self.position(&login))
                .or_else(|| self.position(active_login))
                .unwrap_or(0)
        };

        if active_changed {
            self.scroll_pending = true;
            self.scroll_to_focus();
        }
    }

    fn position(&self, login: &str) -> Option<usize> {
        self.entries.iter().position(|e| e.login == login)
    }

    fn scroll_to_focus(&mut self) {
        if self.scroller.is_enabled().any() {
            self.scroller.scroll_to_y(self.focus);
        }
    }

    pub fn set_on_submit<F>(&mut self, cb: F)
    where
        F: Fn(&mut Cursive, &str) + Send + Sync + 'static,
    {
        self.submit = Some(Arc::new(cb));
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn set_focus_index(&mut self, index: usize) {
        if !self.entries.is_empty() {
            self.focus = index.min(self.entries.len() - 1);
            self.scroll_pending = true;
            self.scroll_to_focus();
        }
    }

    fn submit(&mut self) -> EventResult {
        let Some(cb) = self.submit.clone() else {
            return EventResult::Ignored;
        };
        let Some(entry) = self.entries.get(self.focus) else {
            return EventResult::Ignored;
        };
        let login = entry.login.clone();
        EventResult::Consumed(Some(Callback::from_fn(move |s: &mut Cursive| {
            cb(s, &login);
        })))
    }
}

impl Scroller for ChatListView {
    fn get_scroller(&self) -> &cursive::view::scroll::Core {
        &self.scroller
    }

    fn get_scroller_mut(&mut self) -> &mut cursive::view::scroll::Core {
        &mut self.scroller
    }
}

impl View for ChatListView {
    fn draw(&self, printer: &cursive::Printer) {
        draw(self, printer, |s, printer| {
            for (i, entry) in s.entries.iter().enumerate() {
                let mut line = StyledString::new();
                if entry.active {
                    line.append_styled("▸ ", color("accent"));
                } else {
                    line.append_plain("  ");
                }

                let login = truncate(&clean_inline(&entry.login), LOGIN_WIDTH);
                if entry.unread {
                    line.append_styled(login.clone(), color("accent"));
                } else {
                    line.append_plain(login.clone());
                }
                if !entry.stamp.is_empty() {
                    line.append_plain(" ".repeat(LOGIN_WIDTH - login.chars().count() + 1));
                    line.append_styled(entry.stamp.clone(), color("dim"));
                }

                let row = printer.offset((0, i)).cropped((printer.size.x, 1));
                if i == s.focus {
                    row.with_style(PaletteStyle::HighlightInactive, |p| {
                        p.print_hline((0, 0), p.size.x, " ");
                    });
                }
                row.print_styled((0, 0), &line);
            }
        });
    }

    fn on_event(&mut self, event: Event) -> EventResult {
        on_event(self, event, Self::inner_on_event, |s, _| {
            Rect::from_size((0, s.focus), (s.last_size.x, 1))
        })
    }

    fn required_size(&mut self, _constraint: Vec2) -> Vec2 {
        Vec2::new(LOGIN_WIDTH + 12, self.entries.len())
    }

    fn layout(&mut self, size: Vec2) {
        self.last_size = size;
        let content = Vec2::new(size.x, self.entries.len());
        layout(self, size, true, |_, _| {}, |_, _| content);
        if self.scroll_pending {
            self.scroll_pending = false;
            self.scroll_to_focus();
        }
    }

    fn take_focus(
        &mut self,
        _source: cursive::direction::Direction,
    ) -> Result<EventResult, cursive::view::CannotFocus> {
        Ok(EventResult::Consumed(None))
    }

    fn important_area(&self, _size: Vec2) -> Rect {
        Rect::from_size((0, self.focus), (self.last_size.x, 1))
    }
}

impl ChatListView {
    fn inner_on_event(&mut self, event: Event) -> EventResult {
        let len = self.entries.len();
        match event {
            Event::Key(Key::Up) => {
                self.focus = self.focus.saturating_sub(1);
                EventResult::Consumed(None)
            }
            Event::Key(Key::Down) => {
                self.focus = (self.focus + 1).min(len.saturating_sub(1));
                EventResult::Consumed(None)
            }
            Event::Key(Key::Enter) => self.submit(),
            Event::Mouse {
                event: MouseEvent::Press(MouseButton::Left),
                position,
                offset,
            } => {
                let id = position.y.saturating_sub(offset.y);
                if id < len {
                    self.focus = id;
                    self.submit()
                } else {
                    EventResult::Consumed(None)
                }
            }
            _ => EventResult::Ignored,
        }
    }
}

pub type ChatList = ScrollView<ChatListView>;

pub fn scrollable() -> impl View {
    let mut view = ChatListView::new();
    view.set_on_submit(|s, login| {
        crate::ui::actions::open_from_list(s, login);
    });
    ScrollView::new(view)
        .scroll_x(false)
        .with_name("chats")
        .fixed_width(26)
}

pub fn refresh(s: &mut Cursive) {
    let peer = chat(s).peer.clone();
    let entries: Vec<Entry> = chat(s)
        .chats
        .iter()
        .map(|e| Entry {
            login: e.login.clone(),
            stamp: e.stamp.clone(),
            unread: e.unread,
            active: e.login == peer,
        })
        .collect();
    let active = peer;

    s.call_on_name("chats", |v: &mut ChatList| {
        v.get_inner_mut().set_entries(entries, &active);
    });
}

fn chat(s: &mut Cursive) -> &mut crate::state::Chat {
    s.user_data::<crate::state::Chat>().expect("chat screen")
}
