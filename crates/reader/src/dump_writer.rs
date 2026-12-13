//! Writes a scan in Scout Reporter's format (schema "scoutreporter-scan" version 2, documented in
//! packages/core/scan/README.md): a lines file, one JSON object per line. Line 1 holds the schema,
//! version and meta; every further line is one player (`"kind":"player"`) or staff member
//! (`"kind":"staff"`). A full database is over 700 MB, more than one JavaScript string can hold, so
//! the desktop app reads it line by line.

use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};

use rayon::prelude::*;

use crate::date::DateTime;
use crate::date::fmt::round_even;
use crate::error::{ErrorCode, ScanError};
use crate::json::JsonWriter;
use crate::person::Person;
use crate::scanner::{DatabaseChoice, ScanResult, ScanScope};

pub const SCHEMA: &str = "scoutreporter-scan";
pub const SCHEMA_VERSION: i64 = 2;
pub const FILE_NAME: &str = "scan.ndjson";

/// Decide whether a scan may be written (None = write it). A loaded save always has players, so an
/// empty result means the scan failed (save not loaded, or offsets moved after an FM patch): never
/// write it. A scan that could not read more than 10% of memory, even after the snapshot retry, is
/// probably thinned out: it is refused when there is an earlier scan to keep using (an existing
/// file, or the app's stored scans, see --previous-exists), but with nothing yet it is better than
/// nothing. A search scan needs an FM search result. A club scan needs a managed club with records.
pub fn check(r: &ScanResult, existing_file: bool, scope: ScanScope) -> Option<ScanError> {
    // A scoped scan reads only the people it keeps; everyone it found is counted in found_*.
    if r.players.is_empty() && r.staff.is_empty() && r.found_players == 0 && r.found_staff == 0 {
        return Some(ScanError::new(
            ErrorCode::NothingFound,
            "The scan found no players. Is your save fully loaded? If it is, the reader may need an update for this FM version.",
        ));
    }
    if r.unread_fraction > 0.10 && existing_file {
        return Some(ScanError::new(
            ErrorCode::TooMuchUnread,
            format!(
                "The scan could not read {}% of FM's memory, even after a retry from a frozen snapshot. \
                 Windows is probably low on memory: close other apps or reboot, then scan again. Your previous scan was kept.",
                (r.unread_fraction * 100.0).round_ties_even()
            ),
        ));
    }
    if scope == ScanScope::Search && r.search_players == 0 && r.search_staff == 0 {
        return Some(ScanError::new(
            ErrorCode::NoSearch,
            "Football Manager has no search result to read. In FM, open Player Search (or Staff Search), set your filters, \
             leave the search on screen and scan again.",
        ));
    }
    if scope == ScanScope::Club && (r.my_club.as_deref().is_none_or(str::is_empty) || (r.players.is_empty() && r.staff.is_empty())) {
        return Some(ScanError::new(
            ErrorCode::NoClub,
            "The scan found no players or staff for your club. Load a save where you manage a club and try again.",
        ));
    }
    None
}

fn tmp_path(path: &Path) -> PathBuf {
    let mut s = path.as_os_str().to_os_string();
    s.push(".tmp");
    PathBuf::from(s)
}

/// People per piece serialised on one thread; pieces are written in order.
const PIECE: usize = 1024;
/// People serialised before their pieces are written out (bounds the memory held).
const GROUP: usize = 64 * PIECE;

/// Write atomically: to a .tmp file first, moved over the target only once complete. The people
/// are serialised in parallel, in pieces written in order, so the file is the same as writing them
/// one by one.
pub fn write_file(path: &Path, r: &ScanResult, reader_version: &str, db: DatabaseChoice, scanned_at: DateTime) -> io::Result<()> {
    let tmp = tmp_path(path);
    {
        let mut out = BufWriter::with_capacity(1 << 20, File::create(&tmp)?);
        let mut j = JsonWriter::new();
        write_head(&mut j, r, reader_version, db, scanned_at);
        out.write_all(j.bytes())?;
        write_people(&mut out, &r.players, true)?;
        write_people(&mut out, &r.staff, false)?;
        out.flush()?;
    }
    std::fs::rename(&tmp, path)
}

fn write_people(out: &mut impl Write, people: &[Person], players: bool) -> io::Result<()> {
    for group in people.chunks(GROUP) {
        let pieces: Vec<Vec<u8>> = group
            .par_chunks(PIECE)
            .map(|piece| {
                let mut j = JsonWriter::with_capacity(piece.len() * 2048);
                for p in piece {
                    if players { write_player(&mut j, p) } else { write_staff(&mut j, p) }
                    j.new_line();
                }
                j.into_bytes()
            })
            .collect();
        for piece in pieces {
            out.write_all(&piece)?;
        }
    }
    Ok(())
}

/// The whole scan into a JSON writer (tests).
pub fn write(j: &mut JsonWriter, r: &ScanResult, reader_version: &str, db: DatabaseChoice, scanned_at: DateTime) {
    write_head(j, r, reader_version, db, scanned_at);
    // Then one person per line.
    for p in &r.players {
        write_player(j, p);
        j.new_line();
    }
    for s in &r.staff {
        write_staff(j, s);
        j.new_line();
    }
}

/// Line 1: schema, version and meta.
fn write_head(j: &mut JsonWriter, r: &ScanResult, reader_version: &str, db: DatabaseChoice, scanned_at: DateTime) {
    j.begin_obj();
    j.prop_str("schema", Some(SCHEMA));
    j.prop_i64("schemaVersion", SCHEMA_VERSION);
    j.key("meta");
    write_meta(j, r, reader_version, db, scanned_at);
    j.end_obj();
    j.new_line();
}

/// The meta object alone, as JSON (the scan database keeps it in its meta table).
pub fn meta_json(r: &ScanResult, reader_version: &str, db: DatabaseChoice, scanned_at: DateTime) -> String {
    let mut j = JsonWriter::new();
    write_meta(&mut j, r, reader_version, db, scanned_at);
    j.into_string()
}

fn write_meta(j: &mut JsonWriter, r: &ScanResult, reader_version: &str, db: DatabaseChoice, scanned_at: DateTime) {
    j.begin_obj();
    j.prop_str("scannedAt", Some(&scanned_at.iso_utc()));
    j.prop_str("readerVersion", Some(reader_version));
    j.prop_str("game", r.game.as_deref());
    j.prop_str("gameVersion", r.game_version.as_deref());
    j.prop_str("supportedVersion", r.supported_version.as_deref());
    j.prop_bool("versionOk", r.version_ok);
    match r.game_date {
        Some(gd) => {
            j.prop_str("gameDate", Some(&gd.iso()));
            j.prop_str("gameDateSource", Some(r.game_date_source.as_str()));
        }
        None => {
            j.prop_null("gameDate");
            j.prop_str("gameDateSource", Some("none"));
        }
    }
    j.prop_i64("gameYear", r.game_year as i64);
    j.prop_str("manager", r.manager.as_deref());
    j.prop_str("myClub", r.my_club.as_deref());
    j.prop_str("database", Some(db.as_str()));
    j.prop_str("currency", Some("GBP"));
    j.prop_f64("unreadFraction", round_even(r.unread_fraction, 4));
    // People in FM's player/staff search at scan time ("inSearch" on each); 0 = no search found.
    j.prop_i64("searchPlayers", r.search_players);
    j.prop_i64("searchStaff", r.search_staff);
    j.prop_str("scope", Some(r.scope.as_str()));
    j.end_obj();
}

fn write_common(j: &mut JsonWriter, p: &Person) {
    j.prop_i64("uid", p.uid as i64);
    j.prop_str("name", Some(p.name.as_deref().unwrap_or("?")));
    j.prop_str("birthDate", p.birth_date().as_deref());
    j.prop_positive("age", p.age as i64);
    j.prop_str("nationality", p.nationality.as_deref());
    if p.nation_id != 0 {
        j.prop_i64("nationId", p.nation_id as i64);
    }
    if p.gender == 1 {
        j.prop_bool("female", true);
    }
    if p.in_search {
        j.prop_bool("inSearch", true);
    }
    j.prop_str("club", p.club.as_deref());
    j.prop_str("division", p.division.as_deref());
    if p.club_rep > 0 {
        j.prop_i64("clubReputation", p.club_rep as i64); // the club's reputation (~0..10000)
    }
    j.prop_i64("ca", p.ca as i64);
    j.prop_i64("pa", p.pa as i64);
    j.prop_positive("wage", p.wage);
    j.prop_str("contractExpires", p.contract_expires.as_deref());
    j.key("personality");
    j.begin_obj();
    for (key, v) in [
        ("ambition", p.ambition),
        ("loyalty", p.loyalty),
        ("professionalism", p.professionalism),
        ("adaptability", p.adaptability),
        ("pressure", p.pressure),
        ("sportsmanship", p.sportsmanship),
        ("temperament", p.temperament),
        ("controversy", p.controversy),
    ] {
        if v > 0 { j.prop_i64(key, v as i64) } else { j.prop_null(key) }
    }
    j.end_obj();
    j.key("reputation");
    j.begin_obj();
    j.prop_i64("current", p.cur_rep as i64);
    j.prop_i64("world", p.world_rep as i64);
    j.end_obj();
}

fn write_map(j: &mut JsonWriter, key: &str, entries: impl Iterator<Item = (&'static str, i32)>) {
    j.key(key);
    j.begin_obj();
    for (k, v) in entries {
        j.prop_i64(k, v as i64);
    }
    j.end_obj();
}

fn write_player(j: &mut JsonWriter, p: &Person) {
    j.begin_obj();
    j.prop_str("kind", Some("player"));
    write_common(j, p);
    // Owner only when it differs from where the player plays now (a loan).
    if let Some(owner) = &p.owner_club
        && Some(owner) != p.club.as_ref()
    {
        j.prop_str("ownerClub", Some(owner));
    }
    if p.team_type >= 0 {
        j.prop_i64("teamType", p.team_type as i64);
    }
    write_map(j, "positions", p.position_entries());
    j.key("foot");
    j.begin_obj();
    j.prop_i64("left", p.foot_left as i64);
    j.prop_i64("right", p.foot_right as i64);
    j.end_obj();
    j.prop_positive("height", p.height as i64);
    j.prop_positive("value", p.value);
    j.prop_positive("askingPrice", p.asking_price);
    j.key("transferStatus");
    j.begin_obj();
    j.prop_bool("listed", p.listed);
    j.prop_bool("loanListed", p.loan_listed);
    j.prop_bool("notForSale", p.not_for_sale);
    j.prop_bool("setForRelease", p.set_for_release);
    j.end_obj();
    write_map(j, "attributes", p.attribute_entries());
    write_map(j, "hidden", p.hidden_entries());
    j.end_obj();
}

fn write_staff(j: &mut JsonWriter, s: &Person) {
    j.begin_obj();
    j.prop_str("kind", Some("staff"));
    write_common(j, s);
    j.prop_str("job", s.job);
    if s.job_id > 0 {
        j.prop_i64("jobId", s.job_id as i64);
    }
    j.key("preferredJobs");
    j.begin_arr();
    for g in &s.preferred_jobs {
        j.val_i64(*g as i64);
    }
    j.end_arr();
    match &s.job_preferences {
        Some(prefs) => {
            j.key("jobPreferences");
            j.begin_arr();
            for v in prefs {
                j.val_i64(*v as i64);
            }
            j.end_arr();
        }
        None => j.prop_null("jobPreferences"),
    }
    write_map(j, "attributes", s.staff_attribute_entries());
    j.end_obj();
}
