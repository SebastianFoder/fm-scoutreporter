//! Reading a scan database (port of scan/db/read.ts): the meta, the players and staff the screens
//! load (a "load scope", so a 400,000-player database does not have to fit in the window), and rows
//! turned back into the same ScanPlayer / ScanStaff records the JSON scan had.
//!
//! Rows are read by column index from an explicit column list (no per-row maps) and built straight
//! into records.

use crate::error::{Error, Result};
use crate::write::{PLAYER_ATTR_SLOTS, count};
use rusqlite::types::{ToSql, ValueRef};
use rusqlite::{Connection, OptionalExtension, Row};
use scoutreporter_core::desktop::bridge::{BySearch, LoadScope, LoadedScan};
use scoutreporter_core::scan::db_schema::{
    HIDDEN_KEYS, PERSONALITY_KEYS, PLAYER_ATTRIBUTE_KEYS, POSITION_KEYS, SCAN_DB_VERSION, STAFF_ATTRIBUTE_KEYS, column_name,
    player_columns, staff_columns,
};
use scoutreporter_core::scan::schema::{
    SCAN_SCHEMA, ScanFoot, ScanMeta, ScanPersonality, ScanPlayer, ScanReputation, ScanScope, ScanStaff, ScanTransferStatus,
};

/// Errs unless `db` is a scan database this version of the app can read.
pub fn assert_scan_db(db: &Connection) -> Result<()> {
    let version: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    // No meta table: not a scan database.
    let schema: Option<String> = db
        .query_row("SELECT value FROM meta WHERE key = 'schema'", [], |r| r.get(0))
        .optional()
        .ok()
        .flatten();
    if schema.as_deref() != Some(SCAN_SCHEMA) {
        return Err(Error::invalid("Not a Scout Reporter scan database."));
    }
    if version != SCAN_DB_VERSION as i64 {
        return Err(Error::invalid(format!(
            "Scan database version {version} is not supported (expected {SCAN_DB_VERSION}). Scan again."
        )));
    }
    Ok(())
}

pub(crate) fn meta_from(db: &Connection, schema: &str) -> Result<ScanMeta> {
    let value: Option<String> =
        db.query_row(&format!("SELECT value FROM {schema}meta WHERE key = 'meta'"), [], |r| r.get(0)).optional()?;
    let Some(value) = value else { return Err(Error::invalid("The scan database has no meta.")) };
    Ok(serde_json::from_str(&value)?)
}

pub fn read_scan_meta(db: &Connection) -> Result<ScanMeta> {
    meta_from(db, "")
}

pub fn scan_db_counts(db: &Connection) -> Result<crate::ScanDbCounts> {
    Ok(crate::ScanDbCounts { players: count(db, "player")?, staff: count(db, "staff")? })
}

// Column positions in the selects below. The person columns come first in both tables.
const PERSON: usize = 15;
const PER: usize = PERSON; // personality, 8 columns
const P_OWNER: usize = PER + 8;
const P_TEAM_TYPE: usize = P_OWNER + 1;
const P_FOOT_LEFT: usize = P_OWNER + 2;
const P_FOOT_RIGHT: usize = P_OWNER + 3;
const P_HEIGHT: usize = P_OWNER + 4;
const P_VALUE: usize = P_OWNER + 5;
const P_ASKING: usize = P_OWNER + 6;
const P_FLAGS: usize = P_OWNER + 7;
const P_POS: usize = P_OWNER + 8;
const P_ATTR: usize = P_POS + POSITION_KEYS.len();
const P_HIDDEN: usize = P_ATTR + PLAYER_ATTRIBUTE_KEYS.len();
const P_END: usize = P_HIDDEN + HIDDEN_KEYS.len();
const S_JOB: usize = PER + 8;
const S_ATTR: usize = S_JOB + 4;
const S_END: usize = S_ATTR + STAFF_ATTRIBUTE_KEYS.len();

/// The player select with every column in table order, then club, division, club reputation,
/// owner club and nation names. `schema` is "" or an attached schema with its dot ("a0.").
pub(crate) fn player_select(schema: &str) -> String {
    let cols: Vec<String> = player_columns().iter().map(|c| format!("p.{}", column_name(c))).collect();
    debug_assert_eq!(cols.len(), P_END);
    debug_assert!(player_columns()[PER].starts_with("per_") && player_columns()[P_OWNER].starts_with("owner_club_id"));
    format!(
        "SELECT {}, c.name, c.division, c.reputation, oc.name, n.name
FROM {schema}player p
LEFT JOIN {schema}club c ON c.id = p.club_id
LEFT JOIN {schema}club oc ON oc.id = p.owner_club_id
LEFT JOIN {schema}nation n ON n.id = p.nation_id",
        cols.join(", ")
    )
}

/// The staff select: every column in table order, then club, division, club reputation and nation.
pub(crate) fn staff_select(schema: &str) -> String {
    let cols: Vec<String> = staff_columns().iter().map(|c| format!("s.{}", column_name(c))).collect();
    debug_assert_eq!(cols.len(), S_END);
    format!(
        "SELECT {}, c.name, c.division, c.reputation, n.name
FROM {schema}staff s
LEFT JOIN {schema}club c ON c.id = s.club_id
LEFT JOIN {schema}nation n ON n.id = s.nation_id",
        cols.join(", ")
    )
}

#[inline]
fn int(row: &Row, i: usize) -> Option<i64> {
    match row.get_ref_unwrap(i) {
        ValueRef::Integer(n) => Some(n),
        ValueRef::Real(f) => Some(f.round() as i64),
        ValueRef::Text(t) => std::str::from_utf8(t).ok().and_then(|s| s.trim().parse::<f64>().ok()).map(|f| f.round() as i64),
        ValueRef::Null | ValueRef::Blob(_) => None,
    }
}

#[inline]
fn small<T: TryFrom<i64>>(row: &Row, i: usize) -> Option<T> {
    int(row, i).and_then(|n| T::try_from(n).ok())
}

#[inline]
fn text(row: &Row, i: usize) -> Option<String> {
    match row.get_ref_unwrap(i) {
        ValueRef::Text(t) | ValueRef::Blob(t) => Some(String::from_utf8_lossy(t).into_owned()),
        ValueRef::Integer(n) => Some(n.to_string()),
        ValueRef::Real(f) => Some(f.to_string()),
        ValueRef::Null => None,
    }
}

fn personality(row: &Row) -> ScanPersonality {
    let mut v = [None; 8];
    for (k, slot) in v.iter_mut().enumerate() {
        *slot = small(row, PER + k);
    }
    debug_assert_eq!(PERSONALITY_KEYS.len(), 8);
    ScanPersonality::from_values(v)
}

fn list(s: Option<String>) -> Vec<u8> {
    match s {
        None => Vec::new(),
        Some(s) if s.is_empty() => Vec::new(),
        Some(s) => s.split(',').map(|n| n.trim().parse().unwrap_or(0)).collect(),
    }
}

/// A row of [`player_select`] as a record.
pub(crate) fn row_to_player(row: &Row) -> ScanPlayer {
    let mut p = ScanPlayer {
        uid: int(row, 0).unwrap_or(0),
        name: text(row, 1).unwrap_or_default(),
        birth_date: text(row, 2),
        age: small(row, 3),
        nationality: text(row, P_END + 4),
        nation_id: int(row, 5),
        female: int(row, 6) == Some(1),
        club: text(row, P_END),
        division: text(row, P_END + 1),
        club_reputation: small(row, P_END + 2),
        in_search: int(row, 14) == Some(1),
        ca: small(row, 8).unwrap_or(0),
        pa: small(row, 9).unwrap_or(0),
        wage: int(row, 10),
        contract_expires: text(row, 11),
        personality: personality(row),
        reputation: ScanReputation { current: small(row, 12).unwrap_or(0), world: small(row, 13).unwrap_or(0) },
        owner_club: text(row, P_END + 3),
        team_type: small(row, P_TEAM_TYPE),
        foot: ScanFoot { left: small(row, P_FOOT_LEFT).unwrap_or(0), right: small(row, P_FOOT_RIGHT).unwrap_or(0) },
        height: small(row, P_HEIGHT),
        value: int(row, P_VALUE),
        asking_price: int(row, P_ASKING),
        transfer_status: ScanTransferStatus::from_flags(int(row, P_FLAGS).unwrap_or(0)),
        ..Default::default()
    };
    for (k, v) in p.positions.0.iter_mut().enumerate().take(POSITION_KEYS.len()) {
        *v = small(row, P_POS + k);
    }
    for (k, &slot) in PLAYER_ATTR_SLOTS.iter().enumerate() {
        p.attributes.0[slot] = small(row, P_ATTR + k);
    }
    for (k, v) in p.hidden.0.iter_mut().enumerate().take(HIDDEN_KEYS.len()) {
        *v = small(row, P_HIDDEN + k);
    }
    p
}

/// A row of [`staff_select`] as a record.
pub(crate) fn row_to_staff(row: &Row) -> ScanStaff {
    let mut s = ScanStaff {
        uid: int(row, 0).unwrap_or(0),
        name: text(row, 1).unwrap_or_default(),
        birth_date: text(row, 2),
        age: small(row, 3),
        nationality: text(row, S_END + 3),
        nation_id: int(row, 5),
        female: int(row, 6) == Some(1),
        club: text(row, S_END),
        division: text(row, S_END + 1),
        club_reputation: small(row, S_END + 2),
        in_search: int(row, 14) == Some(1),
        ca: small(row, 8).unwrap_or(0),
        pa: small(row, 9).unwrap_or(0),
        wage: int(row, 10),
        contract_expires: text(row, 11),
        personality: personality(row),
        reputation: ScanReputation { current: small(row, 12).unwrap_or(0), world: small(row, 13).unwrap_or(0) },
        job: text(row, S_JOB),
        job_id: int(row, S_JOB + 1),
        preferred_jobs: list(text(row, S_JOB + 2)),
        job_preferences: text(row, S_JOB + 3).map(|s| list(Some(s))),
        ..Default::default()
    };
    for (k, v) in s.attributes.0.iter_mut().enumerate().take(STAFF_ATTRIBUTE_KEYS.len()) {
        *v = small(row, S_ATTR + k);
    }
    s
}

fn query<T>(db: &Connection, sql: &str, params: &[&dyn ToSql], map: fn(&Row) -> T) -> Result<Vec<T>> {
    let mut st = db.prepare_cached(sql)?;
    let mut rows = st.query(params)?;
    let mut out = Vec::new();
    while let Some(row) = rows.next()? {
        out.push(map(row));
    }
    Ok(out)
}

/// Players by uid (any order); missing uids are skipped. `schema` as in [`player_select`].
pub(crate) fn players_by_uid(db: &Connection, schema: &str, uids: &[i64]) -> Result<Vec<ScanPlayer>> {
    if uids.is_empty() {
        return Ok(Vec::new());
    }
    let sql = format!("{} WHERE p.uid IN (SELECT value FROM json_each(?))", player_select(schema));
    // Not cached: the attached schema names point at other files next time.
    let mut st = db.prepare(&sql)?;
    let mut rows = st.query([serde_json::to_string(uids)?])?;
    let mut out = Vec::with_capacity(uids.len());
    while let Some(row) = rows.next()? {
        out.push(row_to_player(row));
    }
    Ok(out)
}

/// Every player (tests and small scans only: a full database does not fit in memory as records).
pub fn all_players(db: &Connection) -> Result<Vec<ScanPlayer>> {
    query(db, &format!("{} ORDER BY p.uid", player_select("")), &[], row_to_player)
}

pub fn all_staff(db: &Connection) -> Result<Vec<ScanStaff>> {
    query(db, &format!("{} ORDER BY s.uid", staff_select("")), &[], row_to_staff)
}

fn count_in_search(db: &Connection, table: &str) -> Result<u64> {
    Ok(db.query_row(&format!("SELECT count(*) FROM {table} WHERE in_search = 1"), [], |r| r.get::<_, i64>(0))? as u64)
}

/// One side of a load: your club first, then the pool (cut down by `worth_it` when it is over the
/// limit), best CA first.
struct LoadPart<'a> {
    select: String,
    /// The table alias, "p" or "s".
    t: &'static str,
    by_search: bool,
    pool_size: u64,
    limit: u32,
    worth_it: &'static str,
    worth_it_params: &'a [i64],
}

/// The sort key of a loaded person: club, CA, uid.
type SortKey<T> = for<'x> fn(&'x T) -> (Option<&'x str>, i16, i64);

fn load_part<T>(db: &Connection, my_club: Option<&str>, part: LoadPart, map: fn(&Row) -> T, key: SortKey<T>) -> Result<Vec<T>> {
    let LoadPart { select, t, by_search, pool_size, limit, worth_it, worth_it_params } = part;
    let pool = if by_search { format!("{t}.in_search = 1") } else { "1".to_string() };
    let fits = pool_size <= limit as u64;
    let wanted = if fits { pool } else { format!("{pool} AND ({worth_it})") };
    // "At your club" by club id rather than through the joined club name: a condition on the
    // person's own columns is checked before the joins, so the rows left out are never joined.
    let sql = format!("{select} WHERE {t}.club_id IN (SELECT id FROM club WHERE name = ?) OR ({wanted})");
    let mut params: Vec<&dyn ToSql> = vec![&my_club];
    if !fits {
        params.extend(worth_it_params.iter().map(|p| p as &dyn ToSql));
    }
    let mut out = query(db, &sql, &params, map)?;
    // `ORDER BY mine DESC, ca DESC, uid LIMIT ?`, sorted here: SQLite would carry every column of
    // every matching row through its sorter, which took about as long as reading them.
    let mine = |c: Option<&str>| my_club.is_some() && c == my_club;
    out.sort_unstable_by(|a, b| {
        let (ca, ka, ua) = key(a);
        let (cb, kb, ub) = key(b);
        mine(cb).cmp(&mine(ca)).then(kb.cmp(&ka)).then(ua.cmp(&ub))
    });
    out.truncate(limit as usize);
    Ok(out)
}

fn player_key(p: &ScanPlayer) -> (Option<&str>, i16, i64) {
    (p.club.as_deref(), p.ca, p.uid)
}

fn staff_key(s: &ScanStaff) -> (Option<&str>, i16, i64) {
    (s.club.as_deref(), s.ca, s.uid)
}

/// What the screens get from a scan: your club, plus a pool of other people.
///
/// The pool is the whole scan, or, with `scope.only_search` and a scan that has one, the result of
/// FM's search (the players FM found with the filters on its Player Search screen, such as
/// "Player's interest"; staff likewise). A scan that kept only the search (`meta.scope` search) is
/// its own pool: everything in it is wanted. A pool that fits under the limit is loaded whole. A
/// bigger one (a full FM database is about 400,000 players) keeps every player at or above
/// `min_ca`, plus young players (up to `young_max_age`) with a PA of at least `young_min_pa`, best
/// CA first, up to `max_players`; and for staff everyone at or above `staff_min_ca`, up to
/// `max_staff`.
pub fn load_scan(db: &Connection, scope: &LoadScope) -> Result<LoadedScan> {
    let meta = read_scan_meta(db)?;
    let totals = scan_db_counts(db)?;
    let search_scan = meta.scope == Some(ScanScope::Search);
    let source_scope = match meta.scope {
        Some(ScanScope::Club) => ScanScope::Club,
        Some(ScanScope::Search) => ScanScope::Search,
        _ => ScanScope::Full,
    };
    let club_only = scope.only_club || source_scope == ScanScope::Club;
    let my_club = meta.my_club.clone();
    let club = my_club.as_deref();
    if club_only && club.is_none() {
        return Err(Error::invalid("This scan has no managed club."));
    }

    // On a file, the independent queries run on more connections at the same time: counting FM's
    // search result (a scan of both tables), and the staff next to the players.
    let file = db.path().filter(|p| !p.is_empty()).map(str::to_string);
    let other_db = || crate::open_scan_db(std::path::Path::new(file.as_deref().unwrap_or_default()));
    let search_counts = |c: &Connection| -> Result<(u64, u64)> { Ok((count_in_search(c, "player")?, count_in_search(c, "staff")?)) };
    // The counts decide the pools only when the search result matters.
    let counts_decide = !club_only && (search_scan || scope.only_search);

    let player_params = [scope.min_ca as i64, scope.young_max_age as i64, scope.young_min_pa as i64];
    let staff_params = [scope.staff_min_ca as i64];

    std::thread::scope(|sc| -> Result<LoadedScan> {
        let mut counts = None;
        let mut counts_job = None;
        if counts_decide || file.is_none() {
            counts = Some(search_counts(db)?);
        } else {
            counts_job = Some(sc.spawn(|| search_counts(&other_db()?)));
        }
        let (search_players, search_staff) = counts.unwrap_or((0, 0));

        let (players, staff, by_search) = if let (true, Some(club)) = (club_only, club) {
            // Match the current club (including loans in) or the contract club (loans out).
            let players_sql = format!("{} WHERE c.name = ? OR oc.name = ? ORDER BY p.ca DESC, p.uid", player_select(""));
            let players = query(db, &players_sql, &[&club, &club], row_to_player)?;
            let staff_sql = format!("{} WHERE c.name = ? ORDER BY s.ca DESC, s.uid", staff_select(""));
            (players, query(db, &staff_sql, &[&club], row_to_staff)?, BySearch::default())
        } else {
            // A search scan holds nothing but the search and your club, so it needs no filter.
            let players_by_search = (search_scan || scope.only_search) && search_players > 0;
            let filter_players = players_by_search && !search_scan;
            let staff_by_search = (search_scan || scope.only_search) && search_staff > 0;
            let filter_staff = staff_by_search && !search_scan;
            let by_search = BySearch { players: players_by_search, staff: staff_by_search };

            let player_part = LoadPart {
                select: player_select(""),
                t: "p",
                by_search: filter_players,
                pool_size: if filter_players { search_players } else { totals.players },
                limit: scope.max_players,
                worth_it: "p.ca >= ? OR (p.age <= ? AND p.pa >= ?)",
                worth_it_params: &player_params,
            };
            let staff_part = LoadPart {
                select: staff_select(""),
                t: "s",
                by_search: filter_staff,
                pool_size: if filter_staff { search_staff } else { totals.staff },
                limit: scope.max_staff,
                worth_it: "s.ca >= ?",
                worth_it_params: &staff_params,
            };
            if file.is_some() {
                let staff_job = sc.spawn(|| load_part(&other_db()?, club, staff_part, row_to_staff, staff_key));
                let players = load_part(db, club, player_part, row_to_player, player_key)?;
                let staff = staff_job.join().unwrap_or_else(|_| Err(Error::invalid("Loading the staff failed.")))?;
                (players, staff, by_search)
            } else {
                let players = load_part(db, club, player_part, row_to_player, player_key)?;
                (players, load_part(db, club, staff_part, row_to_staff, staff_key)?, by_search)
            }
        };

        let (search_players, search_staff) = match counts_job {
            Some(job) => job.join().unwrap_or_else(|_| Err(Error::invalid("Counting the search result failed.")))?,
            None => (search_players, search_staff),
        };
        Ok(LoadedScan {
            meta,
            players,
            staff,
            total_players: totals.players,
            total_staff: totals.staff,
            search_players,
            search_staff,
            by_search,
            scope: source_scope,
        })
    })
}
