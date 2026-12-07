//! Players (Phase 3, workstream 1): the list (columns, sorting, filters, search, paging and "All"),
//! scouting criteria and saved filters, shortlists, the side panel, the profile with FM27 roles,
//! potential and development plan, and compare. Spec: packages/ui/features/players and
//! packages/ui/components/PlayerPanel.tsx (React); crates/ui/src/features/players on
//! `rust-rewrite` (Leptos).
//!
//! Three views, each its own module: `list` (with the side panel), `profile`, `compare`.
//! `Request::OpenPlayer(id)` from any screen lands in [`State::open`].

pub mod compare;
pub mod list;
pub mod profile;

use iced::{Element, Task};

use crate::ctx::Ctx;
use crate::screens::Action;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum View {
    #[default]
    List,
    /// A player's profile, by Unique ID.
    Profile(String),
    Compare,
}

#[derive(Default)]
pub struct State {
    pub view: View,
    pub list: list::State,
    pub profile: profile::State,
    pub compare: compare::State,
}

#[derive(Clone, Debug)]
pub enum Message {
    List(list::Message),
    Profile(profile::Message),
    Compare(compare::Message),
    Show(View),
}

impl State {
    /// Show a player's profile (from any screen).
    pub fn open(&mut self, id: String) -> Task<Message> {
        self.view = View::Profile(id);
        Task::none()
    }

    pub fn update(&mut self, msg: Message, ctx: &mut Ctx) -> Action<Message> {
        match msg {
            Message::List(list::Message::Open(id)) => {
                self.view = View::Profile(id);
                Action::none()
            }
            Message::List(m) => self.list.update(m, ctx).map(Message::List),
            Message::Profile(profile::Message::Back) => {
                self.view = View::List;
                Action::none()
            }
            #[allow(unreachable_patterns)]
            Message::Profile(m) => self.profile.update(m, ctx).map(Message::Profile),
            Message::Compare(m) => self.compare.update(m, ctx).map(Message::Compare),
            Message::Show(v) => {
                self.view = v;
                Action::none()
            }
        }
    }

    /// Keys no text field took (arrows move the list's selection).
    pub fn key(&mut self, key: &iced::keyboard::Key) -> Task<Message> {
        match self.view {
            View::List => self.list.key(key).map(Message::List),
            View::Profile(_) => match key {
                iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape) => {
                    self.view = View::List;
                    Task::none()
                }
                _ => Task::none(),
            },
            View::Compare => Task::none(),
        }
    }

    pub fn datasets_changed(&mut self, ctx: &Ctx) -> Task<Message> {
        if matches!(&self.view, View::Profile(id) if ctx.data.players.by_id(id).is_none()) {
            self.view = View::List;
        }
        self.list.datasets_changed(ctx).map(Message::List)
    }

    pub fn view<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        match &self.view {
            View::List => self.list.view(ctx).map(Message::List),
            View::Profile(id) => self.profile.view(ctx, id).map(Message::Profile),
            View::Compare => self.compare.view(ctx).map(Message::Compare),
        }
    }
}
