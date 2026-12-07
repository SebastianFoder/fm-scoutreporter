//! The app-wide state every screen reads (and some write): language, theme, direction, the
//! desktop settings, the persisted web-app keys, the datasets from the scan in use, the stored
//! scans, and the running scan and update.
//!
//! Screens get `&Ctx` in `view` and `&mut Ctx` in `update`. They may write `ctx.store` (their own
//! keys) directly; anything that needs the app (navigation, scans, settings that change the
//! window) goes through a [`crate::screens::Request`].

use std::sync::{Arc, Mutex};

use scoutreporter_scan_db::GrowthCache;

use scoutreporter_core::desktop::bridge::{DesktopSettings, ScanOutcome, ScanProgress, SnapshotInfo, UpdateState};

use crate::datasets::Datasets;
use crate::i18n::Tr;
use crate::paths::AppPaths;
use crate::rtl::Dir;
use crate::store::LocalStore;
use crate::theme::{self, Colors, ThemeChoice};

/// The running scan and the last outcome (shown on the Scans page and in the header).
#[derive(Clone, Debug, Default)]
pub struct ScanStatus {
    pub running: bool,
    pub progress: Option<ScanProgress>,
    pub last: Option<ScanOutcome>,
}

pub struct Ctx {
    pub tr: Tr,
    pub dir: Dir,
    /// The theme in use (the choice resolved against the system's).
    pub dark: bool,
    pub theme_choice: ThemeChoice,
    pub system_dark: bool,
    /// settings.json.
    pub settings: DesktopSettings,
    /// The web app's localStorage keys (local-storage.json).
    pub store: LocalStore,
    /// Players, squad and staff from the scan in use.
    pub data: Arc<Datasets>,
    /// Stored scans, newest first.
    pub snapshots: Vec<SnapshotInfo>,
    /// The stored scan in use (also while it loads).
    pub active_id: Option<String>,
    /// A scan is being loaded into the datasets.
    pub loading: bool,
    pub load_error: Option<String>,
    pub scan: ScanStatus,
    pub update: UpdateState,
    pub paths: AppPaths,
    /// The last compared pair of scans (Growth queries it on a worker thread).
    pub growth: Arc<Mutex<GrowthCache>>,
    /// The app's version ("0.12.0").
    pub version: &'static str,
}

impl Ctx {
    /// Every colour of the theme in use (for rich text spans and canvases).
    pub fn colors(&self) -> &'static Colors {
        if self.dark { &theme::DARK } else { &theme::LIGHT }
    }

    /// A scan's name in the language: the name you gave it, "Sample scan", or "Scan of 14 August
    /// 2027" (its in-game date, else the day it was scanned).
    pub fn scan_label(&self, s: &SnapshotInfo) -> String {
        if let Some(name) = s.name.as_deref().filter(|n| !n.is_empty()) {
            return name.to_string();
        }
        self.scan_date_label(s)
    }

    /// The label without your own name.
    pub fn scan_date_label(&self, s: &SnapshotInfo) -> String {
        if s.sample {
            return self.tr.t("desktop.scanLabel.sample");
        }
        let date = s.game_date.clone().unwrap_or_else(|| s.scanned_at.chars().take(10).collect());
        self.tr.f("desktop.scanLabel.dated", &[("date", crate::i18n::s(self.tr.date(&date)))])
    }

    pub fn active_snapshot(&self) -> Option<&SnapshotInfo> {
        let id = self.active_id.as_deref()?;
        self.snapshots.iter().find(|s| s.id == id)
    }
}
