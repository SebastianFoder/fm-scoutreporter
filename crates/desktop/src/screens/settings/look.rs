//! Settings > Look: the theme (light, dark, or the system's) and the language; the attribute
//! colours below them are the `colours` tab module (Phase 3).

use iced::widget::{column, container, pick_list};
use iced::{Element, Length};
use scoutreporter_i18n::{LOCALES, Locale};

use crate::ctx::Ctx;
use crate::screens::settings::colours;
use crate::screens::{Action, Request};
use crate::theme::{self, ThemeChoice};
use crate::widgets::button::Size;
use crate::widgets::{self, panel, segmented};

#[derive(Debug, Default)]
pub struct State {
    pub colours: colours::State,
}

#[derive(Clone, Debug)]
pub enum Message {
    Theme(ThemeChoice),
    Language(LanguageChoice),
    Colours(colours::Message),
}

/// A language in the pickers, named in its own language.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LanguageChoice(pub Locale);

impl std::fmt::Display for LanguageChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0.name())
    }
}

/// The website's menu order: Latin-script languages A to Z by their own names, then Greek,
/// Cyrillic, Arabic, Japanese, Korean and Chinese.
pub fn language_choices() -> Vec<LanguageChoice> {
    let scripts = [Locale::El, Locale::Ru, Locale::Ar, Locale::Ja, Locale::Ko, Locale::Zh];
    let mut latin: Vec<Locale> = LOCALES.iter().copied().filter(|l| !scripts.contains(l)).collect();
    let key = |l: &Locale| l.info().short.unwrap_or(l.name()).to_lowercase();
    latin.sort_by_key(key);
    latin.into_iter().chain(scripts).map(LanguageChoice).collect()
}

/// The language select (also in the app bar).
pub fn language_picker<'a, M: Clone + 'a>(ctx: &Ctx, on: impl Fn(LanguageChoice) -> M + 'a, in_bar: bool) -> Element<'a, M> {
    let p = pick_list(language_choices(), Some(LanguageChoice(ctx.tr.locale())), on)
        .text_size(if in_bar { theme::SMALL } else { theme::SM })
        .padding(if in_bar { [4, 8] } else { [6, 10] })
        .menu_style(theme::menu);
    if in_bar { p.style(theme::bar_select).into() } else { p.style(theme::select).into() }
}

impl State {
    pub fn update(&mut self, msg: Message, ctx: &mut Ctx) -> Action<Message> {
        match msg {
            Message::Theme(t) => Action::request(Request::SetTheme(t)),
            Message::Language(l) => Action::request(Request::SetLanguage(Some(l.0))),
            Message::Colours(m) => self.colours.update(m, ctx).map(Message::Colours),
        }
    }

    pub fn view<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        let tr = &ctx.tr;
        let dir = ctx.dir;
        let theme_row = segmented::view(
            &[
                (ThemeChoice::Light, tr.t("settings.theme.light")),
                (ThemeChoice::Dark, tr.t("settings.theme.dark")),
                (ThemeChoice::System, tr.t("settings.theme.system")),
            ],
            ctx.theme_choice,
            Message::Theme,
            Size::Md,
            dir,
        );
        let start = |e: Element<'a, Message>| -> Element<'a, Message> { container(e).width(Length::Fill).align_x(dir.start()).into() };
        panel(
            column![
                start(widgets::section_title(tr.t("settings.look.theme")).into()),
                start(theme_row),
                widgets::hr(),
                start(widgets::section_title(tr.t("chrome.language.title")).into()),
                start(language_picker(ctx, Message::Language, false)),
                widgets::hr(),
                start(widgets::section_title(tr.t("settings.look.attributeColours")).into()),
                self.colours.view(ctx).map(Message::Colours),
            ]
            .spacing(12),
        )
        .padding([16, 20])
        .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn languages_in_the_websites_order() {
        let order = language_choices();
        assert_eq!(order.len(), 20);
        assert_eq!(order.last(), Some(&LanguageChoice(Locale::Zh)));
        assert_eq!(order[order.len() - 6], LanguageChoice(Locale::El));
        assert_eq!(order[0], LanguageChoice(Locale::Id), "Bahasa Indonesia sorts first");
    }
}
