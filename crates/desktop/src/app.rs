//! The iced application: app-wide state ([`Ctx`]), the screens, the header and update banner, and
//! everything that is not a screen's business (port of apps/desktop/src/main.ts and
//! packages/ui/desktop/DesktopProvider.tsx): scans, loading a stored scan into the datasets,
//! stored-scan changes, settings, theme and language, tray, F9, close to tray, updates.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use iced::keyboard::{Key, Modifiers};
use iced::widget::{column, container};
use iced::window::{self, Mode};
use iced::{Element, Event, Length, Subscription, Task, Theme, event, keyboard};
use scoutreporter_core::desktop::bridge::{
    DesktopSettings, InstallPhase, InstallProgress, ScanOutcome, ScanProgress, SnapshotInfo, SnapshotLoadMode, SnapshotPatch, UpdateState,
};
use scoutreporter_core::desktop::releases::{DesktopRelease, compare_versions};
use scoutreporter_i18n::Locale;
use scoutreporter_reader::ScanScope;
use scoutreporter_scan_db::{GrowthCache, SnapshotStore, load_settings, save_settings};

use crate::ctx::{Ctx, ScanStatus};
use crate::datasets::{self, Datasets, LoadRequest};
use crate::i18n::Tr;
use crate::paths::AppPaths;
use crate::platform::{self, External};
use crate::rtl::Dir;
use crate::scan::{FmReader, load_sample, run_scan};
use crate::screens::{self, Action, Request, Route, backroom, best_xi, growth, players, scans, settings, squad, staff};
use crate::store::{LocalStore, keys};
use crate::theme::{self, ThemeChoice};
use crate::tray::{self, Hotkey};
use crate::update::{Ureq, download_installer, find_latest_release, start_installer};
use crate::{fonts, locale, work};

/// How often the app asks GitHub for a newer version while it runs.
const UPDATE_CHECK: Duration = Duration::from_secs(6 * 60 * 60);
/// The first check, after the window is up.
const FIRST_UPDATE_CHECK: Duration = Duration::from_secs(10);

mod header;
pub use header::{Menu, PAGE_MAX};

pub struct App {
    pub ctx: Ctx,
    route: Route,
    scans: scans::State,
    growth: growth::State,
    settings: settings::State,
    players: players::State,
    best_xi: best_xi::State,
    squad: squad::State,
    staff: staff::State,
    backroom: backroom::State,
    window: Option<window::Id>,
    tray: Option<tray_icon::TrayIcon>,
    hotkey: Hotkey,
    quitting: bool,
    /// Bumped per dataset load; an older load that finishes later is dropped.
    load_gen: u64,
    system_languages: String,
    /// The click that started the running scan (for the measurements).
    scan_clicked: Option<(Instant, ScanScope)>,
    first_frame: bool,
    /// Startup is "interactive" once the first frame is up and the scan in use is loaded.
    startup_load_pending: bool,
    /// The header menu that is open (language, or the tabs that did not fit).
    menu: Option<Menu>,
}

#[derive(Clone, Debug)]
pub enum Message {
    Go(Route),
    Request(Request),
    Scans(scans::Message),
    Growth(growth::Message),
    Settings(settings::Message),
    Players(players::Message),
    BestXi(best_xi::Message),
    Squad(squad::Message),
    Staff(staff::Message),
    Backroom(backroom::Message),
    Language(screens::settings::look::LanguageChoice),
    /// Open or close a header menu.
    Menu(Option<Menu>),
    /// A language from the header's menu.
    PickLanguage(Locale),
    Scan(ScanEvent),
    Loaded(u64, Result<Arc<Datasets>, String>),
    Snapshots(Vec<SnapshotInfo>),
    SnapshotError(String),
    UpdateChecked(Result<Option<DesktopRelease>, String>),
    Install(InstallEvent),
    UpdateTick,
    External(External),
    WindowReady(Option<window::Id>),
    CloseRequested(window::Id),
    RawWindow(u64),
    SystemTheme(iced::theme::Mode),
    Key(Key, Modifiers),
    Frame,
    Quit,
    None,
}

#[derive(Clone, Debug)]
pub enum ScanEvent {
    Progress(ScanProgress),
    Done(Box<ScanOutcome>),
}

#[derive(Clone, Debug)]
pub enum InstallEvent {
    Progress(f64),
    Done(Result<(), String>),
}

fn now_iso() -> String {
    scoutreporter_reader::date::DateTime::utc_now().iso_utc()
}

/// A line in the measurements log (stderr): milliseconds since the process started.
pub fn timing(what: &str) {
    eprintln!("[timing] {what}: {:.0} ms since start", platform::ms_since_process_start());
}

impl App {
    /// The first state and the tasks that run at start.
    pub fn boot(paths: AppPaths) -> (App, Task<Message>) {
        let settings = load_settings(&paths.settings_file());
        let mut store = LocalStore::open(&paths.user_data);
        crate::electron_import::import_once(&paths.user_data, &mut store);
        let system_languages = locale::system_languages();
        let loc = locale::resolve(settings.language.as_deref(), &system_languages);
        fonts::set_language(locale::font_language(loc));
        let tr = Tr::new(loc);
        let theme_choice = ThemeChoice::from_stored(store.get(keys::THEME));
        let snapshots = SnapshotStore::new(paths.scans()).list();
        let active = store.get(keys::ACTIVE_SNAPSHOT).map(str::to_string).filter(|id| snapshots.iter().any(|s| &s.id == id));
        let version: &'static str = env!("CARGO_PKG_VERSION");

        tray::install_event_handlers();
        let mut hotkey = Hotkey::new();
        hotkey.set(settings.hotkey);
        let tray = settings.keep_running.then(|| tray::create(loc)).flatten();

        let prefs = crate::prefs::Prefs::load(&store);
        let ctx = Ctx {
            dir: if tr.is_rtl() { Dir::RTL } else { Dir::LTR },
            tr,
            dark: theme_choice.is_dark(false),
            theme_choice,
            system_dark: false,
            settings,
            store,
            data: Arc::new(Datasets::default()),
            snapshots,
            active_id: None,
            loading: false,
            load_error: None,
            scan: ScanStatus::default(),
            update: UpdateState { current: version.to_string(), ..Default::default() },
            paths,
            growth: Arc::new(Mutex::new(GrowthCache::new())),
            version,
            prefs,
        };
        let mut app = App {
            ctx,
            route: Route::Scans,
            scans: Default::default(),
            growth: Default::default(),
            settings: Default::default(),
            players: Default::default(),
            best_xi: Default::default(),
            squad: Default::default(),
            staff: Default::default(),
            backroom: Default::default(),
            window: None,
            tray,
            hotkey,
            quitting: false,
            load_gen: 0,
            system_languages,
            scan_clicked: None,
            first_frame: false,
            startup_load_pending: active.is_some(),
            menu: None,
        };
        let mut tasks = vec![window::oldest().map(Message::WindowReady), iced::system::theme().map(Message::SystemTheme)];
        if let Some(id) = active {
            tasks.push(app.load(id, SnapshotLoadMode::Scouting));
        }
        if app.ctx.settings.check_updates {
            tasks.push(delay(FIRST_UPDATE_CHECK, Message::UpdateTick));
        }
        // An installer left from the last update has done its work.
        tasks.push(work::blocking(|| {
            let _ = std::fs::remove_dir_all(AppPaths::update_dir());
            Message::None
        }));
        timing("boot");
        (app, Task::batch(tasks))
    }

    pub fn title(&self) -> String {
        "Scout Reporter".to_string()
    }

    pub fn theme(&self) -> Theme {
        theme::theme(self.ctx.dark)
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let mut subs = vec![
            platform::subscription().map(Message::External),
            window::close_requests().map(Message::CloseRequested),
            iced::system::theme_changes().map(Message::SystemTheme),
            event::listen_with(|event, status, _window| match (event, status) {
                (Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }), event::Status::Ignored) => Some(Message::Key(key, modifiers)),
                // A focused text field takes Escape (it lets go of the focus); the screen still
                // gets it, to cancel what the field was for (a scan's new name).
                (Event::Keyboard(keyboard::Event::KeyPressed { key: key @ Key::Named(keyboard::key::Named::Escape), modifiers, .. }), event::Status::Captured) => {
                    Some(Message::Key(key, modifiers))
                }
                _ => None,
            }),
        ];
        if self.ctx.settings.check_updates {
            subs.push(iced::time::every(UPDATE_CHECK).map(|_| Message::UpdateTick));
        }
        if !self.first_frame {
            subs.push(window::frames().map(|_| Message::Frame));
        }
        Subscription::batch(subs)
    }

    // ---------- update ----------

    pub fn update(&mut self, msg: Message) -> Task<Message> {
        match msg {
            Message::Go(r) => self.navigate(r),
            Message::Request(r) => self.request(r),
            Message::Scans(m) => {
                let a = self.scans.update(m, &mut self.ctx);
                self.act(a, Message::Scans)
            }
            Message::Growth(m) => {
                let a = self.growth.update(m, &mut self.ctx);
                self.act(a, Message::Growth)
            }
            Message::Settings(m) => {
                let a = self.settings.update(m, &mut self.ctx);
                self.act(a, Message::Settings)
            }
            Message::Players(m) => {
                let a = self.players.update(m, &mut self.ctx);
                self.act(a, Message::Players)
            }
            Message::BestXi(m) => {
                let a = self.best_xi.update(m, &mut self.ctx);
                self.act(a, Message::BestXi)
            }
            Message::Squad(m) => {
                let a = self.squad.update(m, &mut self.ctx);
                self.act(a, Message::Squad)
            }
            Message::Staff(m) => {
                let a = self.staff.update(m, &mut self.ctx);
                self.act(a, Message::Staff)
            }
            Message::Backroom(m) => {
                let a = self.backroom.update(m, &mut self.ctx);
                self.act(a, Message::Backroom)
            }
            Message::Language(l) => self.request(Request::SetLanguage(Some(l.0))),
            Message::Menu(m) => {
                self.menu = m;
                Task::none()
            }
            Message::PickLanguage(l) => {
                self.menu = None;
                if l == self.ctx.tr.locale() { Task::none() } else { self.request(Request::SetLanguage(Some(l))) }
            }
            Message::Scan(e) => self.scan_event(e),
            Message::Loaded(generation, result) => self.loaded(generation, result),
            Message::Snapshots(list) => {
                self.ctx.snapshots = list;
                let relabel = self.relabel();
                let growth = if self.route == Route::Growth { self.growth.refresh(&self.ctx).map(Message::Growth) } else { Task::none() };
                Task::batch([relabel, growth])
            }
            Message::SnapshotError(e) => {
                self.ctx.load_error = Some(e);
                self.refresh_snapshots()
            }
            Message::UpdateChecked(result) => {
                let u = &mut self.ctx.update;
                u.checking = false;
                u.checked_at = Some(now_iso());
                match result {
                    Ok(latest) => {
                        u.available = latest.as_ref().is_some_and(|l| compare_versions(&l.version, &u.current) > 0.0);
                        u.latest = latest;
                    }
                    Err(e) => u.error = Some(format!("Could not check for updates: {e}")),
                }
                Task::none()
            }
            Message::Install(e) => self.install_event(e),
            Message::UpdateTick => self.check_update(),
            Message::External(e) => match e {
                External::SecondInstance | External::TrayClick => self.show_window(),
                External::Menu(id) if id == "open" => self.show_window(),
                External::Menu(id) if id == "quit" => self.quit(),
                External::Menu(_) => Task::none(),
                External::Hotkey => self.start_scan(ScanScope::Search),
                External::Auto(cmd) => self.automation(&cmd),
            },
            Message::WindowReady(id) => {
                self.window = id;
                match id {
                    Some(id) => window::raw_id::<Message>(id).map(Message::RawWindow),
                    None => Task::none(),
                }
            }
            Message::RawWindow(_) => Task::none(),
            Message::CloseRequested(id) => {
                // Kept running in the background: closing only hides the window, so the next open
                // is instant (and F9 keeps scanning).
                if self.ctx.settings.keep_running && !self.quitting {
                    window::set_mode(id, Mode::Hidden)
                } else {
                    self.quit()
                }
            }
            Message::SystemTheme(mode) => {
                self.ctx.system_dark = mode == iced::theme::Mode::Dark;
                self.ctx.dark = self.ctx.theme_choice.is_dark(self.ctx.system_dark);
                Task::none()
            }
            Message::Key(key, mods) => self.key(key, mods),
            Message::Frame => {
                if !self.first_frame {
                    self.first_frame = true;
                    timing("first frame");
                    if !self.startup_load_pending {
                        timing("interactive");
                    }
                }
                Task::none()
            }
            Message::Quit => self.quit(),
            Message::None => Task::none(),
        }
    }

    /// Run a screen's action: its task, mapped, then its requests.
    fn act<M: Send + 'static>(&mut self, a: Action<M>, wrap: fn(M) -> Message) -> Task<Message> {
        let mut tasks = vec![a.task.map(wrap)];
        for r in a.requests {
            tasks.push(self.request(r));
        }
        Task::batch(tasks)
    }

    fn navigate(&mut self, route: Route) -> Task<Message> {
        self.menu = None;
        // Settings is a drawer over the screen, not a screen.
        if route == Route::Settings {
            self.settings.show(None);
            return Task::none();
        }
        self.route = route;
        match route {
            Route::Growth => self.growth.refresh(&self.ctx).map(Message::Growth),
            Route::Players => {
                self.players.view = players::View::List;
                self.players.shown(&self.ctx);
                Task::none()
            }
            Route::BestXi => self.best_xi.shown(&self.ctx).map(Message::BestXi),
            Route::Squad => self.squad.shown(&self.ctx).map(Message::Squad),
            _ => Task::none(),
        }
    }

    fn request(&mut self, r: Request) -> Task<Message> {
        match r {
            Request::Navigate(route) => self.navigate(route),
            Request::OpenPlayer(id) => {
                self.route = Route::Players;
                self.players.open(id).map(Message::Players)
            }
            Request::PlayersSearch(q) => {
                self.route = Route::Players;
                self.players.search(&q, &self.ctx).map(Message::Players)
            }
            Request::ComparePlayers(q) => {
                self.route = Route::Players;
                self.players.compare_query(&q).map(Message::Players)
            }
            Request::OpenSettings(tab) => {
                self.settings.show(Some(tab));
                Task::none()
            }
            Request::TryInSquad(id) => {
                self.route = Route::Squad;
                self.squad.try_player(id, &self.ctx).map(Message::Squad)
            }
            Request::StartScan(scope) => self.start_scan(scope),
            Request::LoadSample => {
                let paths = self.ctx.paths.clone();
                let settings = self.ctx.settings.clone();
                work::blocking(move || load_sample(&paths, &settings)).map(|o| Message::Scan(ScanEvent::Done(Box::new(o))))
            }
            Request::LoadSnapshot { id, mode } => self.load(id, mode),
            Request::ReloadActive => match self.ctx.active_id.clone() {
                Some(id) => {
                    let mode = if self.ctx.data.snapshot_id.as_deref() == Some(id.as_str()) && self.ctx.data.club_only {
                        SnapshotLoadMode::Club
                    } else {
                        SnapshotLoadMode::Scouting
                    };
                    self.load(id, mode)
                }
                None => Task::none(),
            },
            Request::DeleteSnapshot(id) => {
                let scans = self.ctx.paths.scans();
                let growth = self.ctx.growth.clone();
                work::blocking(move || {
                    // A prepared comparison holds no file open, but drop it: its scan is going.
                    if let Ok(mut g) = growth.lock() {
                        g.clear();
                    }
                    let store = SnapshotStore::new(scans);
                    match store.delete(&id) {
                        Ok(()) => Message::Snapshots(store.list()),
                        Err(e) => Message::SnapshotError(e.to_string()),
                    }
                })
            }
            Request::UpdateSnapshot(id, patch) => self.update_snapshot(id, patch),
            Request::PatchSettings(patch) => self.patch_settings(&patch),
            Request::SetTheme(choice) => {
                match choice.stored() {
                    Some(v) => self.ctx.store.set(keys::THEME, v),
                    None => self.ctx.store.remove(keys::THEME),
                }
                self.ctx.theme_choice = choice;
                self.ctx.dark = choice.is_dark(self.ctx.system_dark);
                Task::none()
            }
            Request::SetLanguage(l) => {
                let v = l.map_or(serde_json::Value::Null, |l| serde_json::Value::String(l.code().to_string()));
                self.patch_settings(&serde_json::json!({ "language": v }))
            }
            Request::OpenDataFolder => {
                let dir = self.ctx.paths.scans();
                let _ = std::fs::create_dir_all(&dir);
                platform::open_folder(&dir);
                Task::none()
            }
            Request::OpenUrl(u) => {
                platform::open_url(&u);
                Task::none()
            }
            Request::CheckForUpdate => self.check_update(),
            Request::InstallUpdate => self.install_update(),
            Request::DismissUpdate(v) => {
                self.ctx.store.set(keys::UPDATE_DISMISSED, v);
                Task::none()
            }
        }
    }

    // ---------- scans ----------

    /// One scan at a time: a second request (button and F9 together) joins the running one.
    fn start_scan(&mut self, scope: ScanScope) -> Task<Message> {
        if self.ctx.scan.running {
            return Task::none();
        }
        self.ctx.scan.running = true;
        self.ctx.scan.progress = Some(ScanProgress { phase: "starting".into(), progress: 0.0 });
        self.scan_clicked = Some((Instant::now(), scope));
        let paths = self.ctx.paths.clone();
        let settings = self.ctx.settings.clone();
        work::streaming(move |send| {
            // The reader reports often: pass on phase changes and every half percent.
            let last = Mutex::new((String::new(), -1.0f64));
            let outcome = run_scan(&paths, &settings, scope, &FmReader, &|p: ScanProgress| {
                let Ok(mut l) = last.lock() else { return };
                if l.0 != p.phase || p.progress - l.1 >= 0.005 {
                    *l = (p.phase.clone(), p.progress);
                    send(ScanEvent::Progress(p));
                }
            });
            send(ScanEvent::Done(Box::new(outcome)));
        })
        .map(Message::Scan)
    }

    fn scan_event(&mut self, e: ScanEvent) -> Task<Message> {
        match e {
            ScanEvent::Progress(p) => {
                if self.ctx.scan.running {
                    self.ctx.scan.progress = Some(p);
                }
                Task::none()
            }
            ScanEvent::Done(outcome) => {
                self.ctx.scan.running = false;
                self.ctx.scan.progress = None;
                if let (Some((at, scope)), ScanOutcome::Ok { .. }) = (self.scan_clicked, outcome.as_ref()) {
                    eprintln!("[timing] {scope:?} scan stored: {:.0} ms after the click", at.elapsed().as_secs_f64() * 1000.0);
                }
                for line in match outcome.as_ref() {
                    ScanOutcome::Ok { log, .. } | ScanOutcome::Failed { log, .. } => log,
                } {
                    eprintln!("[scan] {line}");
                }
                self.ctx.snapshots = SnapshotStore::new(self.ctx.paths.scans()).list();
                let task = match outcome.as_ref() {
                    ScanOutcome::Ok { snapshot, .. } => self.load(snapshot.id.clone(), SnapshotLoadMode::Scouting),
                    // A failed scan is explained on the Scans page, so go there (F9 works anywhere).
                    ScanOutcome::Failed { .. } => {
                        self.scan_clicked = None;
                        self.navigate(Route::Scans)
                    }
                };
                self.ctx.scan.last = Some(*outcome);
                task
            }
        }
    }

    /// Load a stored scan into the datasets (the latest request wins).
    fn load(&mut self, id: String, mode: SnapshotLoadMode) -> Task<Message> {
        self.load_gen += 1;
        let generation = self.load_gen;
        self.ctx.loading = true;
        self.ctx.load_error = None;
        let info = self.ctx.snapshots.iter().find(|s| s.id == id);
        let req = LoadRequest {
            label: info.map(|s| self.ctx.scan_label(s)).unwrap_or_default(),
            sample: info.is_some_and(|s| s.sample),
            id,
            mode,
            hide_hidden: self.ctx.settings.hide_hidden,
            generation,
        };
        let scans = self.ctx.paths.scans();
        work::blocking(move || datasets::load(&scans, &req).map(Arc::new)).map(move |r| Message::Loaded(generation, r))
    }

    fn loaded(&mut self, generation: u64, result: Result<Arc<Datasets>, String>) -> Task<Message> {
        if generation != self.load_gen {
            return Task::none();
        }
        self.ctx.loading = false;
        match result {
            Ok(data) => {
                let id = data.snapshot_id.clone().unwrap_or_default();
                self.ctx.store.set(keys::ACTIVE_SNAPSHOT, id.clone());
                self.ctx.active_id = Some(id);
                self.ctx.data = data;
                if let Some((at, scope)) = self.scan_clicked.take() {
                    eprintln!(
                        "[timing] {scope:?} scan click to datasets loaded: {:.0} ms ({} players, {} staff; load {:.0} ms)",
                        at.elapsed().as_secs_f64() * 1000.0,
                        self.ctx.data.players.len(),
                        self.ctx.data.staff.len(),
                        self.ctx.data.load_ms
                    );
                }
                if self.startup_load_pending {
                    self.startup_load_pending = false;
                    timing("scan in use loaded");
                    if self.first_frame {
                        timing("interactive");
                    }
                }
                // Named while it loaded: a language change or rename since then shows at once.
                let relabel = self.relabel();
                Task::batch([self.datasets_changed(), relabel])
            }
            Err(e) => {
                if self.startup_load_pending && self.first_frame {
                    timing("interactive");
                }
                self.startup_load_pending = false;
                self.scan_clicked = None;
                self.ctx.load_error = Some(e);
                Task::none()
            }
        }
    }

    /// Tell every screen the datasets changed.
    fn datasets_changed(&mut self) -> Task<Message> {
        let c = &self.ctx;
        Task::batch([
            self.players.datasets_changed(c).map(Message::Players),
            self.best_xi.datasets_changed(c).map(Message::BestXi),
            self.squad.datasets_changed(c).map(Message::Squad),
            self.staff.datasets_changed(c).map(Message::Staff),
            self.backroom.datasets_changed(c).map(Message::Backroom),
        ])
    }

    /// Name the scan in use again ("Scan of 24 May 2036"): the name is set when the scan loads, so
    /// after a language change or a rename it would stay as it was. Swapped in place when nothing
    /// else holds the datasets, else the scan is loaded again.
    fn relabel(&mut self) -> Task<Message> {
        if self.ctx.loading {
            return Task::none();
        }
        let Some(info) = self.ctx.active_snapshot() else { return Task::none() };
        if self.ctx.data.snapshot_id.as_deref() != Some(info.id.as_str()) {
            return Task::none();
        }
        let label = self.ctx.scan_label(info);
        if self.ctx.data.players.source.label == label {
            return Task::none();
        }
        let generation = self.load_gen + 1;
        if set_label(&mut self.ctx.data, &label, generation) {
            self.load_gen = generation;
            return self.datasets_changed();
        }
        self.request(Request::ReloadActive)
    }

    fn refresh_snapshots(&self) -> Task<Message> {
        let scans = self.ctx.paths.scans();
        work::blocking(move || Message::Snapshots(SnapshotStore::new(scans).list()))
    }

    fn update_snapshot(&mut self, id: String, patch: SnapshotPatch) -> Task<Message> {
        let scans = self.ctx.paths.scans();
        work::blocking(move || {
            let store = SnapshotStore::new(scans);
            match store.update(&id, &patch) {
                Ok(_) => Message::Snapshots(store.list()),
                Err(e) => Message::SnapshotError(e.to_string()),
            }
        })
    }

    // ---------- settings ----------

    fn patch_settings(&mut self, patch: &serde_json::Value) -> Task<Message> {
        let before = self.ctx.settings.clone();
        match save_settings(&self.ctx.paths.settings_file(), &before, patch) {
            Ok(next) => {
                self.ctx.settings = next;
                self.apply_settings(&before)
            }
            Err(e) => {
                self.ctx.load_error = Some(e.to_string());
                Task::none()
            }
        }
    }

    /// F9, the tray, the language and update checks after a settings change.
    fn apply_settings(&mut self, before: &DesktopSettings) -> Task<Message> {
        let s = self.ctx.settings.clone();
        self.hotkey.set(s.hotkey);
        let loc = locale::resolve(s.language.as_deref(), &self.system_languages);
        let mut tasks = Vec::new();
        if loc != self.ctx.tr.locale() {
            self.set_locale(loc);
            tasks.push(self.relabel());
        }
        if s.keep_running && self.tray.is_none() {
            self.tray = tray::create(loc);
        } else if !s.keep_running {
            self.tray = None;
        }
        if s.check_updates && !before.check_updates {
            tasks.push(self.check_update());
        }
        Task::batch(tasks)
    }

    fn set_locale(&mut self, loc: Locale) {
        fonts::set_language(locale::font_language(loc));
        self.ctx.tr = Tr::new(loc);
        self.ctx.dir = if self.ctx.tr.is_rtl() { Dir::RTL } else { Dir::LTR };
        if let Some(t) = &self.tray {
            tray::set_language(t, loc);
        }
    }

    // ---------- updates ----------

    /// Ask GitHub for the newest desktop release. Only the request itself is sent.
    fn check_update(&mut self) -> Task<Message> {
        let u = &mut self.ctx.update;
        if u.checking || u.install.is_some() {
            return Task::none();
        }
        u.checking = true;
        u.error = None;
        let agent = format!("ScoutReporter-Desktop/{}", u.current);
        work::blocking(move || find_latest_release(&Ureq::default(), &agent)).map(Message::UpdateChecked)
    }

    /// Download the newest version, check it, and run its installer silently; the app closes so the
    /// installer can replace it, and the installer starts it again. Your data is not touched.
    fn install_update(&mut self) -> Task<Message> {
        let u = &mut self.ctx.update;
        if u.install.is_some() {
            return Task::none();
        }
        if cfg!(debug_assertions) {
            u.error = Some("Updates install only in the installed app.".into());
            return Task::none();
        }
        if self.ctx.scan.running {
            u.error = Some("A scan is running. Update when it has finished.".into());
            return Task::none();
        }
        let Some(latest) = u.latest.clone().filter(|_| u.available) else { return Task::none() };
        u.install = Some(InstallProgress { phase: InstallPhase::Downloading, progress: 0.0 });
        u.error = None;
        work::streaming(move |send| {
            let mut last = Instant::now() - Duration::from_secs(1);
            let result = download_installer(&latest, &AppPaths::update_dir(), &Ureq::default(), &mut |share| {
                if last.elapsed() >= Duration::from_millis(250) || share >= 1.0 {
                    last = Instant::now();
                    send(InstallEvent::Progress(share));
                }
            })
            .and_then(|file| start_installer(&file).map_err(|e| e.to_string()));
            send(InstallEvent::Done(result));
        })
        .map(Message::Install)
    }

    fn install_event(&mut self, e: InstallEvent) -> Task<Message> {
        let u = &mut self.ctx.update;
        match e {
            InstallEvent::Progress(share) => {
                let phase = if share < 1.0 { InstallPhase::Downloading } else { InstallPhase::Verifying };
                u.install = Some(InstallProgress { phase, progress: share });
                Task::none()
            }
            InstallEvent::Done(Ok(())) => {
                u.install = Some(InstallProgress { phase: InstallPhase::Starting, progress: 1.0 });
                // Give the installer a moment to start, then close so it can replace the files.
                delay(Duration::from_secs(1), Message::Quit)
            }
            InstallEvent::Done(Err(e)) => {
                u.install = None;
                u.error = Some(format!("The update could not be installed: {e}."));
                Task::none()
            }
        }
    }

    // ---------- window ----------

    /// Show the window (hidden in the background, or minimized) and bring it to the front.
    fn show_window(&mut self) -> Task<Message> {
        let Some(id) = self.window else { return Task::none() };
        Task::batch([
            window::set_mode(id, Mode::Windowed),
            window::minimize(id, false),
            window::gain_focus(id),
            window::raw_id::<Message>(id).map(|hwnd| {
                platform::bring_to_front(hwnd);
                Message::None
            }),
        ])
    }

    fn quit(&mut self) -> Task<Message> {
        self.quitting = true;
        self.tray = None;
        self.hotkey.set(false);
        iced::exit()
    }

    fn key(&mut self, key: Key, mods: Modifiers) -> Task<Message> {
        use iced::keyboard::key::Named;
        use iced::widget::operation;
        // Tab and Shift+Tab move the focus between text fields and the controls in the Tab order
        // (`widgets::focusable`).
        if key == Key::Named(Named::Tab) && !mods.command() && !mods.alt() {
            return if mods.shift() { operation::focus_previous() } else { operation::focus_next() };
        }
        if key == Key::Named(Named::Escape) && self.menu.is_some() {
            self.menu = None;
            return Task::none();
        }
        // The Settings drawer takes every key while open (Escape closes it).
        if self.settings.key(&key) {
            return Task::none();
        }
        // Ctrl+F: the screen's search field.
        if mods.command() && key.as_ref() == Key::Character("f") {
            return match self.route {
                Route::Players if self.players.view == players::View::List => self.players.list.focus_search().map(|m| Message::Players(players::Message::List(m))),
                Route::Staff => self.staff.focus_search().map(Message::Staff),
                _ => Task::none(),
            };
        }
        match self.route {
            Route::Scans => match self.scans.key(&key) {
                Some(m) => self.update(Message::Scans(m)),
                None => Task::none(),
            },
            Route::Growth => match crate::widgets::table::Nav::from_key(&key) {
                Some(nav) => self.growth.nav(nav).map(Message::Growth),
                None => Task::none(),
            },
            Route::Players => self.players.key(&key, &self.ctx).map(Message::Players),
            Route::Staff => self.staff.key(&key).map(Message::Staff),
            Route::Backroom => self.backroom.key(&key).map(Message::Backroom),
            Route::BestXi => self.best_xi.key(&key, &mut self.ctx).map(Message::BestXi),
            Route::Squad => self.squad.key(&key, &mut self.ctx).map(Message::Squad),
            _ if key == Key::Named(Named::Escape) => Task::none(),
            _ => Task::none(),
        }
    }

    /// A test command (feature `automation`): the same messages the buttons send.
    fn automation(&mut self, cmd: &str) -> Task<Message> {
        eprintln!("[auto] {cmd}");
        let (verb, arg) = cmd.split_once(' ').unwrap_or((cmd, ""));
        let route = |a: &str| match a {
            "players" => Some(Route::Players),
            "bestxi" => Some(Route::BestXi),
            "squad" => Some(Route::Squad),
            "staff" => Some(Route::Staff),
            "backroom" => Some(Route::Backroom),
            "growth" => Some(Route::Growth),
            "settings" => Some(Route::Settings),
            "scans" => Some(Route::Scans),
            _ => None,
        };
        let nth = |a: &str| a.parse::<usize>().ok().and_then(|i| self.ctx.snapshots.get(i)).map(|s| s.id.clone());
        let named = |a: &str| -> Option<Key> {
            use iced::keyboard::key::Named;
            Some(Key::Named(match a {
                "down" => Named::ArrowDown,
                "up" => Named::ArrowUp,
                "pagedown" => Named::PageDown,
                "pageup" => Named::PageUp,
                "home" => Named::Home,
                "end" => Named::End,
                "enter" => Named::Enter,
                "escape" => Named::Escape,
                "tab" => Named::Tab,
                "space" => Named::Space,
                _ => return None,
            }))
        };
        match verb {
            "go" => route(arg).map_or(Task::none(), |r| self.update(Message::Go(r))),
            "scan" => self.request(Request::StartScan(crate::scan::parse_scope(arg))),
            "sample" => self.request(Request::LoadSample),
            "use" => nth(arg).map_or(Task::none(), |id| self.request(Request::LoadSnapshot { id, mode: SnapshotLoadMode::Scouting })),
            "useclub" => nth(arg).map_or(Task::none(), |id| self.request(Request::LoadSnapshot { id, mode: SnapshotLoadMode::Club })),
            "theme" => self.request(Request::SetTheme(ThemeChoice::from_stored(Some(arg)))),
            "lang" => self.request(Request::SetLanguage(Locale::from_code(arg))),
            "settings" => {
                use screens::settings::Tab;
                let tab = match arg {
                    "weights" => Tab::Weights,
                    "columns" => Tab::Columns,
                    "look" => Tab::Look,
                    _ => Tab::App,
                };
                self.request(Request::OpenSettings(tab))
            }
            "row" => arg.parse().map_or(Task::none(), |i| {
                self.update(Message::Players(players::Message::List(players::list::Message::Table(crate::widgets::table::TableMsg::Click(i)))))
            }),
            "focus" => {
                self.route = Route::Players;
                self.players.list.focus_search().map(|m| Message::Players(players::Message::List(m)))
            }
            "search" => self.update(Message::Players(players::Message::List(players::list::Message::Search(arg.to_string())))),
            "key" => named(arg).map_or(Task::none(), |k| self.key(k, Modifiers::default())),
            // A key with Shift or Ctrl: `keymod shift tab`, `keymod ctrl f`.
            "keymod" => {
                let (m, k) = arg.split_once(' ').unwrap_or((arg, ""));
                let mods = match m {
                    "shift" => Modifiers::SHIFT,
                    "ctrl" => Modifiers::CTRL,
                    _ => Modifiers::default(),
                };
                let key = named(k).or_else(|| (k.chars().count() == 1).then(|| Key::Character(k.into())));
                key.map_or(Task::none(), |k| self.key(k, mods))
            }
            // Resize the window: `resize 1024 700`.
            "resize" => {
                let mut it = arg.split_whitespace().filter_map(|v| v.parse::<f32>().ok());
                match (self.window, it.next(), it.next()) {
                    (Some(id), Some(w), Some(h)) => window::resize(id, iced::Size::new(w, h)),
                    _ => Task::none(),
                }
            }
            // Open a header menu: `menu language`, `menu nav`, `menu none`.
            "menu" => self.update(Message::Menu(match arg {
                "language" => Some(Menu::Language),
                "nav" => Some(Menu::Nav),
                _ => None,
            })),
            // The staff screens' own commands (see their `automation`).
            "staff" => self.staff.automation(arg).map_or(Task::none(), |m| self.update(Message::Staff(m))),
            "growth" => self.growth.automation(arg).map_or(Task::none(), |m| self.update(Message::Growth(m))),
            "backroom" => self.backroom.automation(arg, &self.ctx).map_or(Task::none(), |m| self.update(Message::Backroom(m))),
            "players" => self.players.automation(arg, &self.ctx).map_or(Task::none(), |m| self.update(Message::Players(m))),
            // Players: a list query, a compare query, a profile, the active weight profile.
            "query" => self.request(Request::PlayersSearch(arg.to_string())),
            "compare" => self.request(Request::ComparePlayers(arg.to_string())),
            "open" => self.request(Request::OpenPlayer(arg.to_string())),
            // Set a web-app key (`store weightProfiles {...}`) and reload the shared settings.
            "store" => {
                let (key, value) = arg.split_once(' ').unwrap_or((arg, ""));
                self.ctx.store.set(key, value);
                let revs = (self.ctx.prefs.weights_rev, self.ctx.prefs.highlights_rev, self.ctx.prefs.colours_rev);
                self.ctx.prefs = crate::prefs::Prefs::load(&self.ctx.store);
                (self.ctx.prefs.weights_rev, self.ctx.prefs.highlights_rev, self.ctx.prefs.colours_rev) = (revs.0 + 1, revs.1 + 1, revs.2 + 1);
                Task::none()
            }
            "benchlist" => {
                let n: u32 = arg.parse().unwrap_or(50);
                let ms = self.players.list.bench(&self.ctx, iced::Size::new(1440.0, 860.0), n);
                eprintln!("[bench] player list widgets: {ms:.2} ms each over {n}");
                Task::none()
            }
            "weights" => {
                let started = Instant::now();
                let mut config = self.ctx.prefs.weights.clone();
                config.active_id = arg.to_string();
                self.ctx.set_weight_config(config);
                if self.route == Route::Players {
                    std::hint::black_box(self.players.list.derived(&self.ctx));
                }
                eprintln!("[timing] weight profile {arg}: {:.1} ms to rescore", started.elapsed().as_secs_f64() * 1000.0);
                Task::none()
            }
            "close" => self.window.map_or(Task::none(), |id| self.update(Message::CloseRequested(id))),
            "show" => self.show_window(),
            // Change settings.json: `setting {"keepRunning":false}`.
            "setting" => serde_json::from_str(arg).map_or(Task::none(), |v| self.request(Request::PatchSettings(v))),
            // Pretend GitHub has a newer version (the banner; installing it fails at the download).
            "fakeupdate" => {
                let base = format!("https://github.com/SebastianFoder/fm-scoutreporter/releases/download/desktop-v{arg}");
                self.ctx.update.latest = Some(DesktopRelease {
                    version: arg.to_string(),
                    page_url: format!("https://github.com/SebastianFoder/fm-scoutreporter/releases/tag/desktop-v{arg}"),
                    download_url: format!("{base}/Scout-Reporter-Setup-{arg}.exe"),
                    file_name: format!("Scout-Reporter-Setup-{arg}.exe"),
                    bytes: 1.0,
                    checksums_url: Some(format!("{base}/SHA256SUMS.txt")),
                    published_at: now_iso(),
                });
                self.ctx.update.available = true;
                Task::none()
            }
            "install" => self.request(Request::InstallUpdate),
            "check" => self.request(Request::CheckForUpdate),
            // Time building the screen's widgets (what every scroll step costs), n times.
            "bench" => {
                let n: u32 = arg.parse().unwrap_or(100);
                let started = Instant::now();
                for _ in 0..n {
                    std::hint::black_box(self.view());
                }
                eprintln!("[bench] view of {:?}: {:.2} ms each over {n}", self.route, started.elapsed().as_secs_f64() * 1000.0 / n as f64);
                Task::none()
            }
            // Print what Best XI, Squad analysis or the player list shows, to compare with the Electron app.
            "dump" => {
                match self.route {
                    Route::BestXi => eprintln!("[dump] best xi
{}", self.best_xi.describe(&self.ctx)),
                    Route::Squad => eprintln!("[dump] squad
{}", self.squad.describe()),
                    // The first n rows of the player list.
                    _ => {
                        for line in self.players.list.dump(&self.ctx, arg.parse().unwrap_or(100)) {
                            eprintln!("[dump] {line}");
                        }
                        eprintln!("[dump] end");
                    }
                }
                Task::none()
            }
            // Try a scouted player in the squad by Unique ID.
            "trial" => self.request(Request::TryInSquad(arg.to_string())),
            // Scroll the screen's page to `y` px.
            "scroll" => arg.parse::<f32>().map_or(Task::none(), |y| {
                use iced::widget::operation;
                operation::scroll_to(iced::widget::Id::new(crate::widgets::PAGE_ID), operation::AbsoluteOffset { x: None, y: Some(y) })
            }),
            // Save what the window shows as a PNG, drawn by the app's renderer (works off-screen,
            // where PrintWindow gets a stale or blank picture).
            "shot" => {
                let Some(id) = self.window else { return Task::none() };
                let path = std::path::PathBuf::from(arg);
                window::screenshot(id).map(move |shot| {
                    if let Err(e) = save_png(&path, &shot) {
                        eprintln!("[auto] shot {}: {e}", path.display());
                    }
                    Message::None
                })
            }
            "quit" => self.quit(),
            _ => Task::none(),
        }
    }

    // ---------- view ----------

    pub fn view(&self) -> Element<'_, Message> {
        let body: Element<'_, Message> = match self.route {
            Route::Scans => self.scans.view(&self.ctx).map(Message::Scans),
            Route::Growth => self.growth.view(&self.ctx).map(Message::Growth),
            Route::Settings => self.settings.view(&self.ctx).map(Message::Settings),
            Route::Players => self.players.view(&self.ctx).map(Message::Players),
            Route::BestXi => self.best_xi.view(&self.ctx).map(Message::BestXi),
            Route::Squad => self.squad.view(&self.ctx).map(Message::Squad),
            Route::Staff => self.staff.view(&self.ctx).map(Message::Staff),
            Route::Backroom => self.backroom.view(&self.ctx).map(Message::Backroom),
        };
        let mut col = column![self.header()];
        if let Some(b) = self.update_banner() {
            col = col.push(b);
        }
        let window = container(col.push(container(body).height(Length::Fill).width(Length::Fill))).style(theme::page).width(Length::Fill).height(Length::Fill).into();
        self.settings.drawer(&self.ctx, window, Message::Settings)
    }
}

/// Put a new scan label in every source, as a new generation (screens rebuild what they show from
/// it). False when another holder of the datasets keeps them from being changed in place.
fn set_label(data: &mut Arc<Datasets>, label: &str, generation: u64) -> bool {
    let Some(d) = Arc::get_mut(data) else { return false };
    let free = Arc::get_mut(&mut d.players).is_some() && Arc::get_mut(&mut d.staff).is_some() && d.squad.as_mut().is_none_or(|s| Arc::get_mut(s).is_some());
    if !free {
        return false;
    }
    if let Some(p) = Arc::get_mut(&mut d.players) {
        p.source.label = label.to_string();
    }
    if let Some(s) = Arc::get_mut(&mut d.staff) {
        s.source.label = label.to_string();
    }
    if let Some(s) = d.squad.as_mut().and_then(Arc::get_mut) {
        s.source.label = label.to_string();
    }
    d.generation = generation;
    true
}

/// A message after `d`.
fn delay(d: Duration, msg: Message) -> Task<Message> {
    work::blocking(move || {
        std::thread::sleep(d);
        msg
    })
}

/// Write a window screenshot as an RGBA PNG (test automation).
fn save_png(path: &std::path::Path, shot: &iced::window::Screenshot) -> Result<(), String> {
    let file = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), shot.size.width, shot.size.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
    writer.write_image_data(&shot.rgba).map_err(|e| e.to_string())
}
