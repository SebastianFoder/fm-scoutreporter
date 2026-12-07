//! Growth between two scan databases, in SQL (port of scan/db/growth.ts). [`prepare_growth`] joins
//! the two scans on uid once (about two seconds for two full 400,000-player databases) into a small
//! `growth` table in a scratch in-memory database; [`query_growth`] then filters, sorts and pages
//! that table in milliseconds, so the Growth screen's filters stay quick. Same results as
//! `compare_scans` in core's scan::growth, which works on in-memory scans.
//!
//! The scan files are attached only while they are read, so they are never held open in between
//! (Windows cannot delete an open file).

use crate::error::{Error, Result};
use crate::read::{meta_from, players_by_uid};
use rusqlite::Connection;
use rusqlite::types::ToSql;
use scoutreporter_core::desktop::bridge::{GrowthPage, GrowthQuery};
use scoutreporter_core::scan::db_schema::{PLAYER_ATTRIBUTE_KEYS, attr_col};
use scoutreporter_core::scan::growth::{GrowthSort, SortDir, days_between, player_growth};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreparedGrowth {
    /// The later scan's file.
    pub newer: PathBuf,
    /// The earlier scan's file.
    pub older: PathBuf,
    /// Players in the later scan with no earlier scan.
    pub new_players: u64,
    pub days: Option<i64>,
}

/// Sum of every attribute's change (an attribute missing from either scan counts as no change).
fn attribute_change_sql() -> String {
    PLAYER_ATTRIBUTE_KEYS
        .iter()
        .map(|k| format!("COALESCE(n.{c} - o.{c}, 0)", c = attr_col(k)))
        .collect::<Vec<_>>()
        .join(" + ")
}

fn sort_sql(sort: GrowthSort) -> &'static str {
    match sort {
        GrowthSort::CaChange => "ca_change",
        GrowthSort::AttributeChange => "attribute_change",
        GrowthSort::PaChange => "pa_change",
        GrowthSort::Ca => "ca",
        GrowthSort::Age => "COALESCE(age, 0)",
        GrowthSort::Name => "name COLLATE NOCASE",
    }
}

/// `LIKE` pattern for a search text (case-insensitive for ASCII; % and _ are literal).
fn like_pattern(q: &str) -> String {
    let mut out = String::with_capacity(q.len() + 2);
    out.push('%');
    for c in q.chars() {
        if matches!(c, '\\' | '%' | '_') {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('%');
    out
}

/// Run `f` with `files` attached as schemas a0, a1, ..., detached afterwards.
fn with_attached<T>(db: &Connection, files: &[&Path], f: impl FnOnce(&[String]) -> Result<T>) -> Result<T> {
    let mut schemas: Vec<String> = Vec::new();
    let result = (|| {
        for file in files {
            // Attaching a missing file would create an empty one.
            if !file.exists() {
                return Err(Error::invalid("A scan's file is missing. It may have been deleted."));
            }
            let schema = format!("a{}", schemas.len());
            db.execute(&format!("ATTACH DATABASE ? AS {schema}"), [file.to_string_lossy()])?;
            schemas.push(schema);
        }
        f(&schemas)
    })();
    for schema in &schemas {
        let _ = db.execute_batch(&format!("DETACH DATABASE {schema}"));
    }
    result
}

/// Compare the scan databases at `file_a` and `file_b` (either order: the scan times decide which
/// is the earlier one) into a `growth` table in `db`, a scratch database such as `:memory:`.
pub fn prepare_growth(db: &Connection, file_a: &Path, file_b: &Path) -> Result<PreparedGrowth> {
    with_attached(db, &[file_a, file_b], |s| {
        let (a, b) = (&s[0], &s[1]);
        let meta_a = meta_from(db, &format!("{a}."))?;
        let meta_b = meta_from(db, &format!("{b}."))?;
        let a_is_older = meta_a.scanned_at <= meta_b.scanned_at;
        let (older, newer) = if a_is_older { (a, b) } else { (b, a) };
        db.execute_batch("DROP TABLE IF EXISTS growth")?;
        db.execute_batch(&format!(
            "CREATE TABLE growth AS
             SELECT n.uid AS uid, n.name AS name, n.age AS age, n.ca AS ca, c.name AS club,
                    n.ca - o.ca AS ca_change, n.pa - o.pa AS pa_change, ({}) AS attribute_change
             FROM {newer}.player n
             JOIN {older}.player o ON o.uid = n.uid
             LEFT JOIN {newer}.club c ON c.id = n.club_id",
            attribute_change_sql()
        ))?;
        let new_players: i64 = db.query_row(
            &format!("SELECT count(*) FROM {newer}.player n WHERE NOT EXISTS (SELECT 1 FROM {older}.player o WHERE o.uid = n.uid)"),
            [],
            |r| r.get(0),
        )?;
        let (early, late) = if a_is_older { (&meta_a, &meta_b) } else { (&meta_b, &meta_a) };
        Ok(PreparedGrowth {
            newer: if a_is_older { file_b } else { file_a }.to_path_buf(),
            older: if a_is_older { file_a } else { file_b }.to_path_buf(),
            new_players: new_players as u64,
            days: days_between(early.game_date.as_deref(), late.game_date.as_deref()),
        })
    })
}

/// One page of the prepared comparison, filtered and sorted.
pub fn query_growth(db: &Connection, prepared: &PreparedGrowth, query: &GrowthQuery) -> Result<GrowthPage> {
    let mut wheres: Vec<&str> = Vec::new();
    let mut params: Vec<Box<dyn ToSql>> = Vec::new();
    if let Some(m) = query.min_ca_gain {
        wheres.push("ca_change >= ?");
        params.push(Box::new(m));
    }
    if let Some(m) = query.max_age {
        wheres.push("COALESCE(age, 0) <= ?");
        params.push(Box::new(m));
    }
    if let Some(q) = query.query.as_deref().map(str::trim).filter(|q| !q.is_empty()) {
        wheres.push("(name LIKE ? ESCAPE '\\' OR club LIKE ? ESCAPE '\\')");
        params.push(Box::new(like_pattern(q)));
        params.push(Box::new(like_pattern(q)));
    }
    let where_sql = if wheres.is_empty() { String::new() } else { format!("WHERE {}", wheres.join(" AND ")) };
    let refs: Vec<&dyn ToSql> = params.iter().map(|p| p.as_ref()).collect();
    let total: i64 = db.query_row(&format!("SELECT count(*) FROM growth {where_sql}"), refs.as_slice(), |r| r.get(0))?;
    let dir = if query.dir == SortDir::Asc { "ASC" } else { "DESC" };
    let limit = query.limit as i64;
    let offset = query.offset.unwrap_or(0) as i64;
    let mut page_params = refs.clone();
    page_params.push(&limit);
    page_params.push(&offset);
    let mut st = db.prepare(&format!(
        "SELECT uid FROM growth {where_sql} ORDER BY {} {dir}, ca_change DESC, uid LIMIT ? OFFSET ?",
        sort_sql(query.sort)
    ))?;
    let uids: Vec<i64> = st.query_map(page_params.as_slice(), |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    drop(st);

    // The page's players in full, from both scans.
    let rows = with_attached(db, &[&prepared.newer, &prepared.older], |s| {
        let now: HashMap<i64, _> = players_by_uid(db, &format!("{}.", s[0]), &uids)?.into_iter().map(|p| (p.uid, p)).collect();
        let before: HashMap<i64, _> = players_by_uid(db, &format!("{}.", s[1]), &uids)?.into_iter().map(|p| (p.uid, p)).collect();
        Ok(uids
            .iter()
            .filter_map(|uid| match (now.get(uid), before.get(uid)) {
                (Some(p), Some(prev)) => Some(player_growth(prev, p)),
                _ => None,
            })
            .collect())
    })?;
    Ok(GrowthPage { rows, total: total as u64, new_players: prepared.new_players, days: prepared.days })
}

/// Prepare and query in one go (tests, one-off comparisons).
pub fn compare_scan_db_files(db: &Connection, file_a: &Path, file_b: &Path, query: &GrowthQuery) -> Result<GrowthPage> {
    let prepared = prepare_growth(db, file_a, file_b)?;
    query_growth(db, &prepared, query)
}
