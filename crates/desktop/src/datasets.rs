//! The data every screen works on: players, squad and staff from the stored scan in use (port of
//! loadSnapshot in packages/ui/desktop/DesktopProvider.tsx plus the three data providers).
//!
//! A load reads the scan database ([`scoutreporter_scan_db::load_scan_file`], by
//! [`DEFAULT_LOAD_SCOPE`] or club only), converts it with core's `scan::convert`, projects every
//! player's potential once ([`build_players`]) and finds every staff member's best roles once
//! ([`best_roles`]). Screens only sort, filter and show. Runs on a background thread
//! ([`load`] is blocking); the result is shared read-only through `Arc`s.
//!
//! Nothing here is stored: on the next start the app loads the same scan again (the
//! `desktopActiveSnapshot` key), which takes a fraction of a second.

use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use scoutreporter_core::desktop::bridge::{DEFAULT_LOAD_SCOPE, LoadScope, LoadedScan, ScanScope, SnapshotLoadMode};
use scoutreporter_core::fm27::potential::{CaModelSet, build_players};
use scoutreporter_core::scan::convert::{ScanFilter, scan_loaned_out, scan_players, scan_staff, scan_staff_columns};
use scoutreporter_core::staff::staff_attributes::StaffAttributeKey;
use scoutreporter_core::staff::staff_parser::StaffMember;
use scoutreporter_core::staff::staff_roles::{
    MIN_COVERAGE, STAFF_ROLES, StaffRoleScore, StaffScores, roles_for_job, score_staff, score_staff_role, staff_role_index,
};
use scoutreporter_core::storage::{ImportSource, ImportSourceKind};
use scoutreporter_core::{Player, PlayerAttributes};
use scoutreporter_scan_db::{SnapshotStore, load_scan_file};

/// A set of players with their potential projected (the Players screens' import, or the squad).
#[derive(Debug, Default)]
pub struct PlayersData {
    pub players: Vec<Player>,
    /// The CA model the projections used; None when the scan has no CA/PA (hidden attributes off).
    pub ca_models: Option<CaModelSet>,
    pub source: ImportSource,
}

impl PlayersData {
    /// Projects potentials (`PlayersImport.from_rows` in the web app).
    pub fn from_rows(rows: Vec<PlayerAttributes>, source: ImportSource) -> PlayersData {
        let any_ability = rows.iter().any(|p| p.current_ability.is_some() && p.potential_ability.is_some());
        let (players, models) = build_players(rows);
        let available = any_ability && players.iter().any(|p| p.potential.is_some());
        PlayersData { players, ca_models: available.then_some(models), source }
    }

    pub fn len(&self) -> usize {
        self.players.len()
    }

    pub fn is_empty(&self) -> bool {
        self.players.is_empty()
    }

    /// The player with this Unique ID.
    pub fn by_id(&self, id: &str) -> Option<&Player> {
        self.players.iter().find(|p| p.raw.unique_id == id)
    }
}

/// No role: none of its attributes known, or no role covers the preferred job.
pub const NO_ROLE: u8 = u8::MAX;

/// Staff with their best roles found (the Staff and Best backroom screens' import).
///
/// Role scores are not kept: one is a few multiplications ([`StaffData::role_score`]), while
/// keeping all 17 for 40,000 staff (as a list and a lookup, as `StaffScores` does) cost about
/// 70 MB. Only each member's best role and best preferred-job role are kept, two bytes.
#[derive(Debug, Default)]
pub struct StaffData {
    pub staff: Vec<StaffMember>,
    /// Per member, same order as `staff`: indices into `STAFF_ROLES` of the best role and of the
    /// best role covering the preferred job ([`NO_ROLE`] when none), as `score_staff` picks them.
    pub best: Vec<[u8; 2]>,
    /// Attributes the scan has (all of them).
    pub columns: Vec<StaffAttributeKey>,
    pub source: ImportSource,
}

/// `score_staff`'s best and preferred roles without building its lists: the highest score among
/// roles with enough of their weight known, else among all; ties go to the earlier role.
pub fn best_roles(s: &StaffMember) -> [u8; 2] {
    let job: Vec<usize> = roles_for_job(&s.preferred_job).iter().map(|r| staff_role_index(r)).collect();
    // Per list (all roles, the job's roles): the best with enough coverage, and the best of any.
    let mut picks = [[None::<(usize, f64)>; 2]; 2];
    for (i, role) in STAFF_ROLES.iter().enumerate() {
        let Some(r) = score_staff_role(s, role) else { continue };
        for (k, wanted) in [true, job.contains(&i)].into_iter().enumerate() {
            if !wanted {
                continue;
            }
            let p = &mut picks[k];
            if r.coverage >= MIN_COVERAGE && p[0].is_none_or(|(_, b)| r.score > b) {
                p[0] = Some((i, r.score));
            }
            if p[1].is_none_or(|(_, b)| r.score > b) {
                p[1] = Some((i, r.score));
            }
        }
    }
    picks.map(|p| p[0].or(p[1]).map_or(NO_ROLE, |(i, _)| i as u8))
}

impl StaffData {
    pub fn new(staff: Vec<StaffMember>, columns: Vec<StaffAttributeKey>, source: ImportSource) -> StaffData {
        let best = staff.iter().map(best_roles).collect();
        StaffData { staff, best, columns, source }
    }

    pub fn len(&self) -> usize {
        self.staff.len()
    }

    pub fn is_empty(&self) -> bool {
        self.staff.is_empty()
    }

    /// Member `i`'s score on `STAFF_ROLES[role]`.
    pub fn role_score(&self, i: usize, role: usize) -> Option<StaffRoleScore> {
        score_staff_role(&self.staff[i], STAFF_ROLES.get(role)?)
    }

    /// Member `i`'s best role (`StaffScores::best`).
    pub fn best(&self, i: usize) -> Option<StaffRoleScore> {
        self.role_score(i, self.best[i][0] as usize)
    }

    /// Member `i`'s best role covering their preferred job (`StaffScores::preferred`).
    pub fn preferred(&self, i: usize) -> Option<StaffRoleScore> {
        self.role_score(i, self.best[i][1] as usize)
    }

    /// Every score of member `i` (the detail panel).
    pub fn scores(&self, i: usize) -> StaffScores {
        score_staff(&self.staff[i])
    }

    /// The member with this Unique ID.
    pub fn index_of(&self, id: &str) -> Option<usize> {
        self.staff.iter().position(|s| s.unique_id == id)
    }
}

/// Everything loaded from one stored scan.
#[derive(Debug, Default)]
pub struct Datasets {
    /// Bumped on every load, so screens can tell new data from old (reset selections, caches).
    pub generation: u64,
    /// The stored scan these came from.
    pub snapshot_id: Option<String>,
    pub mode: SnapshotLoadMode,
    /// Only the managed club was loaded (asked for, or a club scan).
    pub club_only: bool,
    /// What the scan itself holds.
    pub scope: Option<ScanScope>,
    pub players: Arc<PlayersData>,
    /// Your club's players; None when the scan has no managed club.
    pub squad: Option<Arc<PlayersData>>,
    pub staff: Arc<StaffData>,
    /// How long the load took, for the measurements.
    pub load_ms: f64,
}

impl Datasets {
    pub fn is_empty(&self) -> bool {
        self.snapshot_id.is_none()
    }
}

/// What to load from a stored scan for `mode`.
pub fn load_scope(mode: SnapshotLoadMode) -> LoadScope {
    match mode {
        SnapshotLoadMode::Club => LoadScope { only_club: true, ..DEFAULT_LOAD_SCOPE },
        SnapshotLoadMode::Scouting => DEFAULT_LOAD_SCOPE,
    }
}

/// Remove what "hide hidden attributes" hides: CA, PA and Professionalism.
fn without_hidden(mut p: PlayerAttributes) -> PlayerAttributes {
    p.current_ability = None;
    p.potential_ability = None;
    p.professionalism = None;
    p
}

/// How the scan is named and marked in the screens.
#[derive(Clone, Debug, Default)]
pub struct LoadRequest {
    pub id: String,
    pub mode: SnapshotLoadMode,
    /// The scan's label in the window's language ("Scan of 14 August 2027").
    pub label: String,
    pub sample: bool,
    pub hide_hidden: bool,
    pub generation: u64,
}

/// Build the datasets from an already loaded scan.
pub fn from_loaded(scan: LoadedScan, req: &LoadRequest) -> Datasets {
    let club_only = req.mode == SnapshotLoadMode::Club || scan.scope == ScanScope::Club;
    let meta = &scan.meta;
    let source = ImportSource {
        kind: ImportSourceKind::Scan,
        label: req.label.clone(),
        snapshot_id: Some(req.id.clone()),
        scanned_at: Some(meta.scanned_at.clone()),
        game_date: meta.game_date.clone(),
        my_club: meta.my_club.clone(),
        game: Some(meta.game.clone()),
        manager: meta.manager.clone(),
        database: Some(meta.database.as_str().to_string()),
        scan_scope: Some(scan.scope),
        version_ok: Some(meta.version_ok),
        club_only: club_only.then_some(true),
        sample: req.sample.then_some(true),
        ..Default::default()
    };
    let hide = req.hide_hidden;
    let strip = |list: Vec<PlayerAttributes>| -> Vec<PlayerAttributes> { if hide { list.into_iter().map(without_hidden).collect() } else { list } };
    let my_club = meta.my_club.clone().filter(|c| !c.is_empty());
    let loaned_out = my_club.as_deref().map(|c| scan_loaned_out(&scan.players, c)).unwrap_or_default();
    let player_rows = strip(scan_players(&scan.players, &ScanFilter::default()));
    let squad_rows = match (&my_club, club_only) {
        (Some(club), false) => Some(strip(scan_players(&scan.players, &ScanFilter { club: Some(club.clone()) }))),
        _ => None,
    };
    let players_source = ImportSource {
        loaned_out: my_club.is_some().then(|| loaned_out.clone()),
        total: Some(scan.total_players),
        search: scan.by_search.players.then_some(scan.search_players),
        ..source.clone()
    };
    let staff_source = ImportSource {
        total: Some(scan.total_staff),
        search: scan.by_search.staff.then_some(scan.search_staff),
        ..source.clone()
    };
    let staff_rows = scan_staff(&scan.staff);
    let scope = scan.scope;
    drop(scan);

    // Players, the squad and staff are independent: build them side by side.
    let (players, squad, staff) = std::thread::scope(|s| {
        let staff = s.spawn(|| StaffData::new(staff_rows, scan_staff_columns().to_vec(), staff_source));
        let squad = squad_rows.map(|rows| {
            let src = source.clone();
            s.spawn(move || PlayersData::from_rows(rows, src))
        });
        let players = Arc::new(PlayersData::from_rows(player_rows, players_source));
        let squad = match (squad, &my_club) {
            (Some(h), _) => Some(Arc::new(h.join().unwrap_or_default())),
            // Club only: the squad is every loaded player, with the loans.
            (None, Some(_)) => Some(Arc::new(PlayersData::from_rows(
                players.players.iter().map(|p| p.raw.clone()).collect(),
                ImportSource { loaned_out: Some(loaned_out), ..source.clone() },
            ))),
            (None, None) => None,
        };
        (players, squad, Arc::new(staff.join().unwrap_or_default()))
    });
    Datasets {
        generation: req.generation,
        snapshot_id: Some(req.id.clone()),
        mode: req.mode,
        club_only,
        scope: Some(scope),
        players,
        squad,
        staff,
        load_ms: 0.0,
    }
}

/// Load a stored scan into datasets (blocking).
pub fn load(scans: &Path, req: &LoadRequest) -> Result<Datasets, String> {
    let started = Instant::now();
    let file = SnapshotStore::new(scans).scan_file(&req.id).map_err(|e| e.to_string())?;
    let loaded = load_scan_file(&file, &load_scope(req.mode)).map_err(|e| e.to_string())?;
    let read_ms = started.elapsed().as_secs_f64() * 1000.0;
    let mut data = from_loaded(loaded, req);
    data.load_ms = started.elapsed().as_secs_f64() * 1000.0;
    eprintln!(
        "Loaded scan {} in {:.0} ms (database {:.0} ms): {} players, {} staff",
        req.id,
        data.load_ms,
        read_ms,
        data.players.len(),
        data.staff.len()
    );
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paths::AppPaths;
    use crate::scan::load_sample;
    use scoutreporter_core::desktop::bridge::{DEFAULT_DESKTOP_SETTINGS, ScanOutcome};

    fn sample() -> (tempfile::TempDir, AppPaths, String) {
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::at(dir.path());
        let ScanOutcome::Ok { snapshot, .. } = load_sample(&paths, &DEFAULT_DESKTOP_SETTINGS) else { panic!() };
        (dir, paths, snapshot.id)
    }

    #[test]
    fn a_stored_scan_becomes_players_squad_and_staff() {
        let (_dir, paths, id) = sample();
        let req = LoadRequest { id: id.clone(), label: "Sample scan".into(), sample: true, generation: 7, ..Default::default() };
        let data = load(&paths.scans(), &req).unwrap();
        assert_eq!(data.generation, 7);
        assert_eq!(data.snapshot_id.as_deref(), Some(id.as_str()));
        assert!(!data.club_only);
        assert!(!data.players.is_empty());
        assert!(data.players.ca_models.is_some(), "the sample has CA and PA");
        assert!(data.players.players.iter().any(|p| p.potential.is_some()));
        assert_eq!(data.players.source.label, "Sample scan");
        assert_eq!(data.players.source.sample, Some(true));
        let club = data.players.source.my_club.clone().unwrap();
        let squad = data.squad.as_ref().unwrap();
        assert!(!squad.is_empty());
        assert!(squad.players.iter().all(|p| p.raw.player.is_empty() || data.players.by_id(&p.raw.unique_id).is_some()));
        assert!(squad.source.loaned_out.is_none());
        assert!(data.players.source.loaned_out.is_some());
        assert!(!club.is_empty());
        assert_eq!(data.staff.best.len(), data.staff.len());
        assert!(!data.staff.is_empty());
    }

    #[test]
    fn club_only_and_hidden_attributes() {
        let (_dir, paths, id) = sample();
        let req = LoadRequest { id, mode: SnapshotLoadMode::Club, hide_hidden: true, ..Default::default() };
        let data = load(&paths.scans(), &req).unwrap();
        assert!(data.club_only);
        assert!(data.players.ca_models.is_none());
        assert!(data.players.players.iter().all(|p| p.raw.current_ability.is_none() && p.raw.potential_ability.is_none()));
        let squad = data.squad.as_ref().unwrap();
        assert_eq!(squad.len(), data.players.len());
        assert!(squad.source.loaned_out.is_some());
    }

    /// The kept best roles are the ones `score_staff` picks (sample scan and the staff CSV).
    #[test]
    fn best_roles_match_score_staff() {
        let (_dir, paths, id) = sample();
        let data = load(&paths.scans(), &LoadRequest { id, ..Default::default() }).unwrap();
        let csv = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../packages/core/fixtures/staff.csv"));
        let parsed = scoutreporter_core::staff::staff_parser::parse_staff_csv(csv).staff;
        let mut members: Vec<&StaffMember> = data.staff.staff.iter().collect();
        members.extend(&parsed);
        assert!(members.len() > 50);
        let idx = |r: Option<StaffRoleScore>| r.map_or(NO_ROLE, |r| staff_role_index(r.role) as u8);
        for s in members {
            let full = score_staff(s);
            assert_eq!(best_roles(s), [idx(full.best), idx(full.preferred)], "{}", s.name);
        }
        for i in 0..data.staff.len() {
            let full = data.staff.scores(i);
            assert_eq!(data.staff.best(i), full.best);
            assert_eq!(data.staff.preferred(i), full.preferred);
            for r in &full.all {
                assert_eq!(data.staff.role_score(i, staff_role_index(r.role)), Some(*r));
            }
        }
    }

    #[test]
    fn a_missing_scan_is_an_error() {
        let (_dir, paths, _) = sample();
        assert!(load(&paths.scans(), &LoadRequest { id: "nope".into(), ..Default::default() }).is_err());
    }
}
