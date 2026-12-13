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
use scoutreporter_core::fm27::profile_migration::StoredWeightConfig;
use scoutreporter_core::settings::{ActiveWeights, ColourConfig, HighlightConfig, Thresholds, profile_name};
use scoutreporter_core::{AttributeKey, WeightProfile};

use crate::i18n::Tr;
use crate::paths::AppPaths;
use crate::prefs::Prefs;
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
    /// Weight profiles, highlighted columns and attribute colours (prefs.rs).
    pub prefs: Prefs,
}

impl Ctx {
    /// Every weight profile (the FM27 built-ins included), in the user's order.
    pub fn weight_profiles(&self) -> &[WeightProfile] {
        &self.prefs.weights.profiles
    }

    /// The selected weight profile and its emphasis.
    pub fn active_weights(&self) -> &ActiveWeights {
        &self.prefs.active
    }

    /// A profile's name for display: the FM27 built-ins in the language, any other as typed.
    pub fn profile_name(&self, p: &WeightProfile) -> String {
        profile_name(p, |id| {
            let key = format!("fm.fm27Roles.{id}");
            self.tr.has(&key).then(|| self.tr.t(&key))
        })
    }

    /// The attributes the player list and Compare show as columns.
    pub fn highlighted(&self) -> &[AttributeKey] {
        &self.prefs.highlighted
    }

    /// The active attribute colour bands.
    pub fn thresholds(&self) -> Thresholds {
        self.prefs.thresholds
    }

    /// Save new weight profiles (Settings > Weights).
    pub fn set_weight_config(&mut self, config: StoredWeightConfig) {
        self.prefs.set_weights(config, &mut self.store);
    }

    pub fn set_highlights(&mut self, config: HighlightConfig) {
        self.prefs.set_highlights(config, &mut self.store);
    }

    pub fn set_colours(&mut self, config: ColourConfig) {
        self.prefs.set_colours(config, &mut self.store);
    }

    /// Every colour of the theme in use (for rich text spans and canvases).
    pub fn colors(&self) -> &'static Colors {
        if self.dark { &theme::DARK } else { &theme::LIGHT }
    }

    /// A scan's name in the language: the name you gave it, "Sample scan", or "Scan of 14 Aug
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
        self.tr.f("desktop.scanLabel.dated", &[("date", crate::i18n::s(self.tr.date_short(&date)))])
    }

    pub fn active_snapshot(&self) -> Option<&SnapshotInfo> {
        let id = self.active_id.as_deref()?;
        self.snapshots.iter().find(|s| s.id == id)
    }
}
