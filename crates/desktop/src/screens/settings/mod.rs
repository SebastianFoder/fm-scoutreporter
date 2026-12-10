//! Settings (the website's Settings dialog as a screen): tabs Weights, Columns, Look and App.
//!
//! - `app`: the desktop app's own settings (DesktopSettings.tsx): Phase 2, done.
//! - `look`: theme, language, and the attribute colours (`colours`, Phase 3 Players workstream).
//! - `weights`, `columns`, `colours`: Phase 3 Players workstream; each tab is its own module with
//!   its own State and Message, so they can be built without touching this file beyond wiring.

pub mod app;
pub mod colours;
pub mod columns;
pub mod look;
pub mod profiles;
pub mod weights;

use iced::widget::column;
use iced::{Element, Length};

use crate::ctx::Ctx;
use crate::screens::Action;
use crate::widgets::button::Size;
use crate::widgets::{page, segmented, title};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    Weights,
    Columns,
    Look,
    #[default]
    App,
}

#[derive(Default)]
pub struct State {
    pub tab: Tab,
    pub app: app::State,
    pub look: look::State,
    pub weights: weights::State,
    pub columns: columns::State,
}

#[derive(Clone, Debug)]
pub enum Message {
    Tab(Tab),
    App(app::Message),
    Look(look::Message),
    Weights(weights::Message),
    Columns(columns::Message),
}

impl State {
    pub fn update(&mut self, msg: Message, ctx: &mut Ctx) -> Action<Message> {
        match msg {
            Message::Tab(t) => {
                self.tab = t;
                Action::none()
            }
            Message::App(m) => self.app.update(m, ctx).map(Message::App),
            Message::Look(m) => self.look.update(m, ctx).map(Message::Look),
            Message::Weights(m) => self.weights.update(m, ctx).map(Message::Weights),
            Message::Columns(m) => self.columns.update(m, ctx).map(Message::Columns),
        }
    }

    pub fn view<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        let tr = &ctx.tr;
        let dir = ctx.dir;
        let tabs = segmented::view(
            &[
                (Tab::Weights, tr.t("settings.tabs.weights")),
                (Tab::Columns, tr.t("settings.tabs.columns")),
                (Tab::Look, tr.t("settings.tabs.look")),
                (Tab::App, tr.t("settings.tabs.app")),
            ],
            self.tab,
            Message::Tab,
            Size::Md,
            dir,
        );
        let body: Element<'a, Message> = match self.tab {
            Tab::App => self.app.view(ctx).map(Message::App),
            Tab::Look => self.look.view(ctx).map(Message::Look),
            Tab::Weights => self.weights.view(ctx).map(Message::Weights),
            Tab::Columns => self.columns.view(ctx).map(Message::Columns),
        };
        let header = title(tr.t("settings.title")).width(Length::Fill).align_x(dir.text_start());
        page(column![header, iced::widget::container(tabs).width(Length::Fill).align_x(dir.start()), body].spacing(16), 860.0)
    }
}
