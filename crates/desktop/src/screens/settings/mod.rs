//! Settings (Settings.tsx): one side drawer over the screen for everything that applies across the
//! screens, with tabs Weights, Columns, Look and App. The screen stays visible behind it, so a
//! changed weight re-ranks the list as you type.
//!
//! - `app`: the desktop app's own settings (DesktopSettings.tsx).
//! - `look`: theme, language, and the attribute colours (`colours`).
//! - `weights`, `columns`, `colours`: each tab is its own module with its own State and Message.
//!
//! The app shows it with [`State::drawer`] over the whole window; [`State::open`] says whether it is
//! open (`Request::OpenSettings(tab)` and the gear open it).

pub mod app;
pub mod colours;
pub mod columns;
pub mod look;
pub mod profiles;
pub mod weights;

use iced::widget::{button, column, container, scrollable, space, text};
use iced::{Alignment, Element, Length, Theme};

use crate::ctx::Ctx;
use crate::fonts;
use crate::icons::Icon;
use crate::screens::Action;
use crate::theme::{self, colors};
use crate::widgets::button::{self as btn, Kind, Size};
use crate::widgets::{self, overlay};

/// The drawer's width (`max-w-md`).
pub const WIDTH: f32 = 448.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Weights,
    Columns,
    Look,
    App,
}

#[derive(Default)]
pub struct State {
    /// The drawer is shown.
    pub open: bool,
    pub tab: Tab,
    pub app: app::State,
    pub look: look::State,
    pub weights: weights::State,
    pub columns: columns::State,
}

#[derive(Clone, Debug)]
pub enum Message {
    Tab(Tab),
    Close,
    App(app::Message),
    Look(look::Message),
    Weights(weights::Message),
    Columns(columns::Message),
}

impl State {
    /// Open the drawer at `tab` (None: the tab it was last on).
    pub fn show(&mut self, tab: Option<Tab>) {
        if let Some(t) = tab {
            self.tab = t;
        }
        self.open = true;
    }

    pub fn update(&mut self, msg: Message, ctx: &mut Ctx) -> Action<Message> {
        match msg {
            Message::Tab(t) => {
                self.tab = t;
                Action::none()
            }
            Message::Close => {
                self.open = false;
                Action::none()
            }
            Message::App(m) => self.app.update(m, ctx).map(Message::App),
            Message::Look(m) => self.look.update(m, ctx).map(Message::Look),
            Message::Weights(m) => self.weights.update(m, ctx).map(Message::Weights),
            Message::Columns(m) => self.columns.update(m, ctx).map(Message::Columns),
        }
    }

    /// Keys while the drawer is open: Escape closes it. True when it took the key (it takes every
    /// key while open, so the screen behind does not move).
    pub fn key(&mut self, key: &iced::keyboard::Key) -> bool {
        if !self.open {
            return false;
        }
        if matches!(key, iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape)) {
            self.open = false;
        }
        true
    }

    /// `base` (the whole window) with the drawer over it when open.
    pub fn drawer<'a, M: Clone + 'a>(&'a self, ctx: &'a Ctx, base: Element<'a, M>, wrap: fn(Message) -> M) -> Element<'a, M> {
        if !self.open {
            return base;
        }
        overlay::side_panel(base, self.view(ctx).map(wrap), wrap(Message::Close), WIDTH, ctx.dir)
    }

    /// The drawer: title and close, the tabs, the tab's settings (scrolling).
    pub fn view<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        let tr = &ctx.tr;
        let dir = ctx.dir;
        let close = btn::icon(Icon::X, Kind::Icon, Size::Sm).on_press(Message::Close);
        let head = dir
            .row([text(tr.t("settings.title")).size(18).font(fonts::SEMIBOLD).width(Length::Fill).align_x(dir.text_start()).into(), close.into()])
            .spacing(16)
            .align_y(Alignment::Center);
        let tabs: Vec<Element<'a, Message>> = [(Tab::Weights, "weights"), (Tab::Columns, "columns"), (Tab::Look, "look"), (Tab::App, "app")]
            .into_iter()
            .map(|(t, key)| tab_button(tr.t(&format!("settings.tabs.{key}")), t == self.tab, Message::Tab(t)))
            .collect();
        let body: Element<'a, Message> = match self.tab {
            Tab::App => self.app.view(ctx).map(Message::App),
            Tab::Look => self.look.view(ctx).map(Message::Look),
            Tab::Weights => self.weights.view(ctx).map(Message::Weights),
            Tab::Columns => self.columns.view(ctx).map(Message::Columns),
        };
        column![
            container(head).padding([12, 20]),
            widgets::hr(),
            container(dir.row(tabs)).padding([0, 12]).width(Length::Fill),
            widgets::hr(),
            scrollable(container(body).padding([16, 20]).width(Length::Fill)).style(theme::scrollbars).height(Length::Fill),
        ]
        .height(Length::Fill)
        .into()
    }
}

/// An underlined tab (the website's settings tabs): accent underline and ink when active.
fn tab_button<'a>(label: String, active: bool, msg: Message) -> Element<'a, Message> {
    let label = text(label).size(theme::SM).font(if active { fonts::SEMIBOLD } else { fonts::REGULAR }).wrapping(text::Wrapping::None);
    let line = container(space()).height(2).width(Length::Fill).style(move |t: &Theme| container::Style {
        background: active.then(|| colors(t).accent.into()),
        ..Default::default()
    });
    button(column![container(label).padding([8, 12]), line].width(Length::Shrink))
        .padding(0)
        .style(move |t: &Theme, st| {
            let c = colors(t);
            let hovered = matches!(st, button::Status::Hovered | button::Status::Pressed);
            button::Style { text_color: if active || hovered { c.ink } else { c.muted }, ..Default::default() }
        })
        .on_press(msg)
        .into()
}
