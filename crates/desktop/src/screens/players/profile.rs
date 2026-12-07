//! A player's profile (Phase 3): FM27 roles now and at potential, the development plan, the
//! attribute sheet. Spec: packages/ui/features/players/profile and crates/ui/src/features/players
//! on `rust-rewrite`. For now: name, position map, and the FM27 role grades.

use iced::widget::{column, row};
use iced::{Alignment, Element, Length};
use scoutreporter_core::fm27::player_scores::fm27_player_scores;

use crate::ctx::Ctx;
use crate::icons::Icon;
use crate::screens::Action;
use crate::widgets::button::{self, Kind, Size};
use crate::widgets::grade::{self, StampSize};
use crate::widgets::{self, page, page_header, panel, position_map};

#[derive(Debug, Default)]
pub struct State {}

#[derive(Clone, Debug)]
pub enum Message {
    /// Back to the list (handled by the Players screen).
    Back,
}

impl State {
    pub fn update(&mut self, msg: Message, _ctx: &mut Ctx) -> Action<Message> {
        match msg {
            Message::Back => Action::none(),
        }
    }

    pub fn view<'a>(&'a self, ctx: &'a Ctx, id: &str) -> Element<'a, Message> {
        let tr = &ctx.tr;
        let dir = ctx.dir;
        let back = button::with_icon(Icon::X, tr.t("common.close"), Kind::Ghost, Size::Sm, dir).on_press(Message::Back);
        let Some(p) = ctx.data.players.by_id(id) else {
            return page(column![back, widgets::para_muted(tr.t("players.notFound.title"), dir)].spacing(12), 1024.0);
        };
        let scores = fm27_player_scores(p);
        let roles = scores.roles().iter().map(|r| {
            let now: Element<'a, Message> = grade::stamp(r.current, StampSize::Sm);
            let pot: Element<'a, Message> = match r.potential {
                Some(v) => grade::stamp(v, StampSize::Sm),
                None => widgets::small("-").into(),
            };
            let name: Element<'a, Message> = widgets::sm(r.name).width(Length::Fixed(220.0)).into();
            dir.row([name, now, pot]).spacing(12).align_y(Alignment::Center).into()
        });
        let subtitle = widgets::para_muted(format!("{} · {}", p.raw.age, p.raw.position), dir).into();
        let content = column![
            back,
            page_header(p.raw.player.clone(), Some(subtitle), None, dir),
            panel(row![position_map::view(&p.raw.position, 102.0), column(roles).spacing(8)].spacing(24).padding(16)),
        ]
        .spacing(16);
        page(content, 1024.0)
    }
}
