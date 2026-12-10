//! The player side panel (PlayerPanel.tsx): a player's profile in a panel docked at the reading end,
//! over the screen. It is not modal (another row behind it can be clicked straight away); Escape or
//! the close button closes it, "Full page" opens the Players profile.
//!
//! Any screen can show it over itself:
//!
//! ```ignore
//! // State: panel: players::panel::Panel          Message: Panel(players::panel::Message)
//! // a click on a player:
//! Action::task(self.panel.open(id, Scoring::Fm27))
//! // update:
//! Message::Panel(m) => self.panel.update(m).map(Message::Panel),
//! // view (last, over everything else):
//! self.panel.view(ctx, screen, Message::Panel)
//! // key, before the screen's own keys:
//! if self.panel.key(key) { return Task::none(); }
//! // datasets_changed:
//! self.panel.datasets_changed(ctx);
//! ```

use iced::widget::{Id, column, container, opaque, operation, scrollable, space, stack};
use iced::{Element, Length, Task};

use super::profile::{self, Layout};
pub use super::profile::Scoring;
use crate::ctx::Ctx;
use crate::screens::{Action, Request};
use crate::theme;

/// Width of the panel (`max-w-[40rem]`).
pub const WIDTH: f32 = 640.0;

#[derive(Debug)]
pub struct Panel {
    /// The player shown, by Unique ID.
    id: Option<String>,
    scoring: Scoring,
    /// The attributes at full potential instead of now.
    potential: bool,
    scroll: Id,
}

impl Default for Panel {
    fn default() -> Self {
        Panel { id: None, scoring: Scoring::Fm27, potential: false, scroll: Id::unique() }
    }
}

#[derive(Clone, Debug)]
pub enum Message {
    Close,
    Potential(bool),
    /// The Players profile of the player shown.
    FullPage,
    OpenUrl(String),
}

impl Panel {
    /// Show a player (another one replaces the one shown), scrolled to the top.
    /// `scoring`: how the grades score (`Scoring::Profile` where the screen scores with the weight profile).
    pub fn open<T: Send + 'static>(&mut self, id: impl Into<String>, scoring: Scoring) -> Task<T> {
        let id = id.into();
        if self.id.as_deref() != Some(id.as_str()) {
            self.potential = false;
        }
        self.id = Some(id);
        self.scoring = scoring;
        operation::scroll_to(self.scroll.clone(), operation::AbsoluteOffset { x: None, y: Some(0.0) })
    }

    pub fn close(&mut self) {
        self.id = None;
    }

    pub fn is_open(&self) -> bool {
        self.id.is_some()
    }

    /// The player shown.
    pub fn id(&self) -> Option<&str> {
        self.id.as_deref()
    }

    pub fn update(&mut self, msg: Message) -> Action<Message> {
        match msg {
            Message::Close => self.close(),
            Message::Potential(on) => self.potential = on,
            Message::FullPage => {
                if let Some(id) = self.id.clone() {
                    return Action::request(Request::OpenPlayer(id));
                }
            }
            Message::OpenUrl(u) => return Action::request(Request::OpenUrl(u)),
        }
        Action::none()
    }

    /// Escape closes the panel; true when it did (the screen then ignores the key).
    pub fn key(&mut self, key: &iced::keyboard::Key) -> bool {
        let escape = matches!(key, iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape));
        if escape && self.is_open() {
            self.close();
            return true;
        }
        false
    }

    /// A new scan: close when the player is not in it.
    pub fn datasets_changed(&mut self, ctx: &Ctx) {
        if self.id.as_deref().is_some_and(|id| super::find_player(ctx, id).is_none()) {
            self.close();
        }
    }

    /// `screen` with the panel over it (just `screen` when closed or the player is not loaded).
    pub fn view<'a, M: Clone + 'static>(&'a self, ctx: &'a Ctx, screen: impl Into<Element<'a, M>>, wrap: impl Fn(Message) -> M + Clone + 'a) -> Element<'a, M> {
        let screen = screen.into();
        let Some(p) = self.id.as_deref().and_then(|id| super::find_player(ctx, id)) else { return screen };
        let on_potential = {
            let wrap = wrap.clone();
            move |on| wrap(Message::Potential(on))
        };
        let on_link = {
            let wrap = wrap.clone();
            move |u| wrap(Message::OpenUrl(u))
        };
        let body = profile::view_player(ctx, p, Layout::Panel, self.scoring, self.potential, on_potential, on_link);
        let body = container(body).padding(16).width(Length::Fill).style(|t: &iced::Theme| container::Style { background: Some(theme::colors(t).paper.into()), ..Default::default() });
        let side = column![
            profile::panel_bar(ctx, wrap(Message::FullPage), wrap(Message::Close)),
            scrollable(body).id(self.scroll.clone()).style(theme::scrollbars).height(Length::Fill),
        ];
        let side = container(side).width(WIDTH).height(Length::Fill).style(theme::side_panel);
        // Not modal: the screen behind stays clickable.
        stack![screen, ctx.dir.row([space().width(Length::Fill).into(), opaque(side)]).height(Length::Fill)].into()
    }
}
