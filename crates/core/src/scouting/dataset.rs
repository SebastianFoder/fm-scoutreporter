//! What the Players screen is searching (port of scouting/dataset.ts): where the rows came from, how
//! much of that source is loaded, and the career scope that shortlists are kept under.

use crate::scan_scope::ScanScope;
use crate::storage::{CsvOrigin, CsvOriginKind, ImportSource};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DatasetKind {
    /// The website's bundled test CSV.
    Sample,
    /// A CSV the user imported.
    Csv,
    /// The desktop app's bundled sample scan.
    ScanSample,
    /// A scan that kept only FM's Player Search result (plus your club).
    ScanSearch,
    /// The managed club and its loans, loaded from a stored scan.
    ScanClub,
    /// A whole-save scan, all of it loaded.
    ScanFull,
    /// A whole-save scan of which only part (best CA, young high PA, up to a limit) was loaded.
    ScanSubset,
    /// A CSV import from before origins were recorded.
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DatasetInfo {
    pub kind: DatasetKind,
    /// Rows loaded into the screens.
    pub loaded: u64,
    /// Rows in the whole source, when it is bigger than what is loaded.
    pub total: Option<u64>,
    /// FM's search result size, when the rows came from it.
    pub search: Option<u64>,
    /// Shortlists are kept per scope: the same FM ID in two careers is two different entries.
    pub scope: String,
    /// A name for the scope ("Sample data", "Career: Default", "FM27 · Jane Doe").
    pub scope_label: String,
    /// File name, scan label or fixture name.
    pub label: String,
    /// When the source was taken (import time, or scan time).
    pub taken_at: Option<String>,
    /// In-game date of a scan.
    pub game_date: Option<String>,
    /// A scan from a game version the reader is not verified on.
    pub unverified: bool,
}

pub const DEFAULT_CAREER: &str = "Default";

/// `s.replace(/\s+/g, " ").trim()`.
fn clean(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The career a scan belongs to: game, database and manager (club when the manager is unknown).
pub fn scan_scope(source: &ImportSource) -> String {
    if source.sample == Some(true) {
        return "scan-sample".into();
    }
    let mut who = clean(source.manager.as_deref().unwrap_or(""));
    if who.is_empty() {
        who = clean(source.my_club.as_deref().unwrap_or(""));
    }
    if who.is_empty() {
        who = "unknown".into();
    }
    format!(
        "scan:{}:{}:{}",
        source.game.as_deref().unwrap_or("FM"),
        source.database.as_deref().unwrap_or("men"),
        who.to_lowercase()
    )
}

pub fn csv_scope(origin: &CsvOrigin) -> String {
    match origin.kind {
        CsvOriginKind::Sample => format!("sample:{}", origin.name),
        CsvOriginKind::Csv => {
            let career = clean(&origin.career).to_lowercase();
            format!("csv:{}", if career.is_empty() { "default" } else { &career })
        }
    }
}

pub fn describe_dataset(loaded: u64, source: Option<&ImportSource>, origin: Option<&CsvOrigin>) -> DatasetInfo {
    if let Some(source) = source {
        let total = source.total;
        let search = source.search;
        let kind = if source.club_only == Some(true) || source.scan_scope == Some(ScanScope::Club) {
            DatasetKind::ScanClub
        } else if source.sample == Some(true) {
            DatasetKind::ScanSample
        } else if source.scan_scope == Some(ScanScope::Search) || search.is_some() {
            DatasetKind::ScanSearch
        } else if total.is_some_and(|t| t > loaded) {
            DatasetKind::ScanSubset
        } else {
            DatasetKind::ScanFull
        };
        let who = {
            let m = clean(source.manager.as_deref().unwrap_or(""));
            if m.is_empty() { clean(source.my_club.as_deref().unwrap_or("")) } else { m }
        };
        let scope_label: Vec<&str> =
            [source.game.as_deref().unwrap_or(""), who.as_str()].into_iter().filter(|s| !s.is_empty()).collect();
        return DatasetInfo {
            kind,
            loaded,
            total,
            search,
            scope: scan_scope(source),
            scope_label: scope_label.join(" · "),
            label: source.label.clone(),
            taken_at: source.scanned_at.clone(),
            game_date: source.game_date.clone(),
            unverified: source.version_ok == Some(false),
        };
    }
    if let Some(origin) = origin {
        let career = clean(&origin.career);
        return DatasetInfo {
            kind: match origin.kind {
                CsvOriginKind::Csv => DatasetKind::Csv,
                CsvOriginKind::Sample => DatasetKind::Sample,
            },
            loaded,
            total: None,
            search: None,
            scope: csv_scope(origin),
            scope_label: match origin.kind {
                CsvOriginKind::Sample => origin.name.clone(),
                CsvOriginKind::Csv if career.is_empty() => DEFAULT_CAREER.into(),
                CsvOriginKind::Csv => career,
            },
            label: origin.name.clone(),
            taken_at: Some(origin.imported_at.clone()),
            game_date: None,
            unverified: false,
        };
    }
    DatasetInfo {
        kind: DatasetKind::Unknown,
        loaded,
        total: None,
        search: None,
        scope: format!("csv:{}", DEFAULT_CAREER.to_lowercase()),
        scope_label: DEFAULT_CAREER.into(),
        label: String::new(),
        taken_at: None,
        game_date: None,
        unverified: false,
    }
}
