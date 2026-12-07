//! The tray icon while the app keeps running in the background (the keepRunning setting): closing
//! the window only hides it, so opening the app again shows the same window at once. A click shows
//! the window; the menu shows it or quits (port of apps/desktop/src/tray.ts).
//!
//! Also the F9 global hotkey (Scan search from anywhere, also inside FM).
//!
//! Both must be created on the thread that runs the window's event loop (the main thread): they
//! receive their Win32 messages there. Their events go to the app through [`crate::platform`].

use global_hotkey::hotkey::{Code, HotKey};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use scoutreporter_i18n::Locale;
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

use crate::platform::{External, send};

/// The tray menu in every language (the menu is native, so not from the message files).
pub fn labels(locale: Locale) -> (&'static str, &'static str) {
    match locale {
        Locale::En => ("Open Scout Reporter", "Quit"),
        Locale::Fr => ("Ouvrir Scout Reporter", "Quitter"),
        Locale::De => ("Scout Reporter öffnen", "Beenden"),
        Locale::Es | Locale::Es419 => ("Abrir Scout Reporter", "Salir"),
        Locale::Pt => ("Abrir o Scout Reporter", "Sair"),
        Locale::It => ("Apri Scout Reporter", "Esci"),
        Locale::Nl => ("Scout Reporter openen", "Afsluiten"),
        Locale::Da => ("Åbn Scout Reporter", "Afslut"),
        Locale::Sv => ("Öppna Scout Reporter", "Avsluta"),
        Locale::Nb => ("Åpne Scout Reporter", "Avslutt"),
        Locale::Pl => ("Otwórz Scout Reporter", "Zakończ"),
        Locale::Tr => ("Scout Reporter'ı aç", "Çık"),
        Locale::El => ("Άνοιγμα του Scout Reporter", "Έξοδος"),
        Locale::Ru => ("Открыть Scout Reporter", "Выход"),
        Locale::Ar => ("فتح Scout Reporter", "خروج"),
        Locale::Id => ("Buka Scout Reporter", "Keluar"),
        Locale::Ja => ("Scout Reporter を開く", "終了"),
        Locale::Ko => ("Scout Reporter 열기", "종료"),
        Locale::Zh => ("打开 Scout Reporter", "退出"),
    }
}

/// Route the tray's, the menu's and the hotkey's events to the app. Called once.
pub fn install_event_handlers() {
    TrayIconEvent::set_event_handler(Some(|e: TrayIconEvent| {
        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
            send(External::TrayClick);
        }
    }));
    MenuEvent::set_event_handler(Some(std::sync::Arc::new(|e: MenuEvent| send(External::Menu(e.id().0.clone())))));
    GlobalHotKeyEvent::set_event_handler(Some(|e: GlobalHotKeyEvent| {
        if e.state() == HotKeyState::Pressed {
            send(External::Hotkey);
        }
    }));
}

fn menu(locale: Locale) -> Menu {
    let (open, quit) = labels(locale);
    let menu = Menu::new();
    let _ = menu.append_items(&[
        &MenuItem::with_id("open", open, true, None),
        &PredefinedMenuItem::separator(),
        &MenuItem::with_id("quit", quit, true, None),
    ]);
    menu
}

/// The tray icon (the exe's icon resource 1, see build.rs).
pub fn create(locale: Locale) -> Option<TrayIcon> {
    let icon = tray_icon::Icon::from_resource(1, Some((32, 32))).ok();
    let mut builder = TrayIconBuilder::new().with_tooltip("Scout Reporter").with_menu(Box::new(menu(locale))).with_menu_on_left_click(false);
    if let Some(icon) = icon {
        builder = builder.with_icon(icon);
    }
    match builder.build() {
        Ok(t) => Some(t),
        Err(e) => {
            eprintln!("Could not show the tray icon: {e}");
            None
        }
    }
}

/// The menu in another language.
pub fn set_language(tray: &TrayIcon, locale: Locale) {
    tray.set_menu(Some(Box::new(menu(locale))));
}

/// F9: registered while the setting is on. Another app may hold F9 (an older Scout Reporter): the
/// buttons still work then.
pub struct Hotkey {
    manager: Option<GlobalHotKeyManager>,
    key: HotKey,
    registered: bool,
}

impl Hotkey {
    pub fn new() -> Hotkey {
        let manager = GlobalHotKeyManager::new().map_err(|e| eprintln!("No global hotkeys: {e}")).ok();
        Hotkey { manager, key: HotKey::new(None, Code::F9), registered: false }
    }

    /// Register or unregister F9. Returns false when F9 could not be taken.
    pub fn set(&mut self, on: bool) -> bool {
        let Some(m) = &self.manager else { return !on };
        if on && !self.registered {
            match m.register(self.key) {
                Ok(()) => self.registered = true,
                Err(e) => {
                    eprintln!("F9 is taken by another app: {e}");
                    return false;
                }
            }
        } else if !on && self.registered {
            let _ = m.unregister(self.key);
            self.registered = false;
        }
        true
    }

    pub fn is_registered(&self) -> bool {
        self.registered
    }
}

impl Default for Hotkey {
    fn default() -> Self {
        Hotkey::new()
    }
}

impl Drop for Hotkey {
    fn drop(&mut self) {
        self.set(false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use scoutreporter_i18n::LOCALES;

    #[test]
    fn every_language_has_tray_labels() {
        for l in LOCALES {
            let (open, quit) = labels(l);
            assert!(open.contains("Scout Reporter") && !quit.is_empty());
        }
    }
}
