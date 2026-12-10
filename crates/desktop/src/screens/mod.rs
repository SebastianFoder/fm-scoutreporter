//! The screens. Each is a module with its own `State`, `Message`, `update` and `view` (see
//! ARCHITECTURE.md, "Adding a screen"). They talk to the app through [`Action`]: a task that
//! yields more of their own messages, and [`Request`]s for what only the app can do.

pub mod backroom;
pub mod best_xi;
pub mod growth;
pub mod placeholder;
pub mod players;
pub mod scans;
pub mod settings;
pub mod squad;
pub mod staff;

use iced::Task;
use scoutreporter_core::desktop::bridge::{SnapshotLoadMode, SnapshotPatch};
use scoutreporter_core::position_slots::PositionSlot;
use scoutreporter_i18n::Locale;
use scoutreporter_reader::ScanScope;

use crate::theme::ThemeChoice;

/// The screens in the navigation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Route {
    Scans,
    Players,
    BestXi,
    Squad,
    Staff,
    Backroom,
    Growth,
    Settings,
}

impl Route {
    /// In the order of the navigation bar (Settings is the gear at the end).
    pub const NAV: [Route; 7] = [Route::Scans, Route::Players, Route::BestXi, Route::Squad, Route::Staff, Route::Backroom, Route::Growth];

    /// The label's message key.
    pub fn label_key(self) -> &'static str {
        match self {
            Route::Scans => "chrome.nav.scans",
            Route::Players => "chrome.nav.players",
            Route::BestXi => "fm.terms.bestXi",
            Route::Squad => "chrome.nav.squad",
            Route::Staff => "chrome.nav.staff",
            Route::Backroom => "staff.list.bestBackroom",
            Route::Growth => "chrome.nav.growth",
            Route::Settings => "settings.title",
        }
    }
}

/// What a screen asks of the app.
#[derive(Clone, Debug, PartialEq)]
pub enum Request {
    Navigate(Route),
    /// Show a player (Players' profile, Phase 3) by Unique ID.
    OpenPlayer(String),
    /// Players searched for targets at a squad position: its natural position, its role, and the
    /// starter as the reference (Squad's "Find targets", `/players?pos=&slot=&role=&ref=`).
    FindTargets { slot: PositionSlot, role: String, reference: Option<String> },
    /// Compare players on a slot's role, the first as the reference (`/players/compare?ids=..`).
    ComparePlayers { ids: Vec<String>, slot: PositionSlot, role: String },
    /// Try a scouted player in the squad (Squad analysis' trial, `/squad?trial=<id>`).
    TryInSquad(String),
    StartScan(ScanScope),
    LoadSample,
    LoadSnapshot { id: String, mode: SnapshotLoadMode },
    /// Load the scan in use again with its current mode (after a setting changed what loads).
    ReloadActive,
    DeleteSnapshot(String),
    UpdateSnapshot(String, SnapshotPatch),
    /// Change settings.json (the fields of a JSON object, as the Electron bridge took them).
    PatchSettings(serde_json::Value),
    SetTheme(ThemeChoice),
    /// None follows Windows.
    SetLanguage(Option<Locale>),
    OpenDataFolder,
    OpenUrl(String),
    CheckForUpdate,
    InstallUpdate,
    /// Hide the update banner until a newer version.
    DismissUpdate(String),
}

/// A screen's answer to a message: more work, and requests for the app.
pub struct Action<M> {
    pub task: Task<M>,
    pub requests: Vec<Request>,
}

impl<M> Action<M> {
    pub fn none() -> Self {
        Action { task: Task::none(), requests: Vec::new() }
    }

    pub fn task(task: Task<M>) -> Self {
        Action { task, requests: Vec::new() }
    }

    pub fn request(r: Request) -> Self {
        Action { task: Task::none(), requests: vec![r] }
    }

    /// Add a request.
    pub fn and(mut self, r: Request) -> Self {
        self.requests.push(r);
        self
    }

    pub fn map<N: Send + 'static>(self, f: impl Fn(M) -> N + Send + 'static) -> Action<N>
    where
        M: Send + 'static,
    {
        Action { task: self.task.map(f), requests: self.requests }
    }
}

impl<M> From<Task<M>> for Action<M> {
    fn from(task: Task<M>) -> Self {
        Action::task(task)
    }
}
