//! Plain-text report next to the scan (diagnostics.txt), written for every scan (also a failed one,
//! when it is needed most): the log, the class-offset peaks and a sample of players and staff. With
//! crates/reader/REPIN.md this is most of the work of re-pinning after an FM patch.

use std::fmt::Write as _;
use std::io;
use std::path::Path;

use crate::date::DateTime;
use crate::date::fmt::{n0, p1};
use crate::fields::Fields;
use crate::scanner::ScanResult;
use crate::util::StepTimer;

/// Line ends of the report: Windows' own (as the C# reader wrote it).
const NL: &str = if cfg!(windows) { "\r\n" } else { "\n" };

pub fn write_diagnostics(path: &Path, r: &ScanResult, reader_version: &str) -> io::Result<()> {
    std::fs::write(path, diagnostics_text(r, reader_version, DateTime::local_now()))
}

pub fn diagnostics_text(r: &ScanResult, reader_version: &str, now: DateTime) -> String {
    let mut w = String::with_capacity(8192);
    let mut line = |s: String| {
        w.push_str(&s);
        w.push_str(NL);
    };
    line(format!("Scout Reporter reader {reader_version} diagnostics, {}", now.plain()));
    line(format!(
        "Game: {} (game_plugin {}, offsets verified on {}, {})",
        r.game.as_deref().unwrap_or(""),
        r.game_version.as_deref().unwrap_or("?"),
        r.supported_version.as_deref().unwrap_or(""),
        if r.version_ok { "ok" } else { "DIFFERENT VERSION" }
    ));
    line(format!(
        "Players: {}  Staff: {}  Unreadable: {}  Snapshot: {}  Time: {} ms",
        n0((r.players.len() as i64).max(r.found_players)),
        n0((r.staff.len() as i64).max(r.found_staff)),
        p1(r.unread_fraction),
        if r.from_snapshot { "True" } else { "False" },
        r.elapsed_ms
    ));
    line(format!(
        "Manager: {}  Club: {}  In-game date: {} (year {})",
        r.manager.as_deref().unwrap_or("?"),
        r.my_club.as_deref().unwrap_or("?"),
        r.game_date.map(|d| d.iso()).unwrap_or_else(|| "not found".to_string()),
        r.game_year
    ));
    line(format!("FM search result: {} players, {} staff", n0(r.search_players), n0(r.search_staff)));
    line(format!("Steps: {}", StepTimer::format(&r.timings)));
    line(String::new());
    line("Log:".to_string());
    for l in &r.log {
        line(format!("  {l}"));
    }
    line(String::new());
    let major = r.supported_version.as_deref().and_then(|v| v.split('.').next()).and_then(|m| m.trim().parse().ok()).unwrap_or(27);
    let f = Fields::resolve(major, 0).0;
    line(format!(
        "Pinned class offsets: player=0x{:X} player+staff=0x{:X} staff=0x{:X} manager=0x{:X}",
        f.player_offset, f.player_staff_offset, f.staff_offset, f.human_manager_offset
    ));
    line("Class offsets (meta+4) with a plausible UID, top 15:".to_string());
    for (offset, count) in r.class_histogram.iter().take(15) {
        line(format!("  0x{offset:X} ({offset:>5}) : {}", n0(*count)));
    }
    line(String::new());
    line("Sample players:".to_string());
    for p in r.players.iter().take(12) {
        let pos = p.position_entries().filter(|(_, v)| *v >= 15).map(|(k, _)| k).collect::<Vec<_>>().join("/");
        line(format!(
            "  {} age={} CA={} PA={} pos={pos} club={} value={} expires={}",
            p.name.as_deref().unwrap_or(""),
            p.age,
            p.ca,
            p.pa,
            p.club.as_deref().unwrap_or(""),
            p.value,
            p.contract_expires.as_deref().unwrap_or("")
        ));
    }
    line(String::new());
    line("Sample staff:".to_string());
    for s in r.staff.iter().take(8) {
        line(format!(
            "  {} age={} CA={} PA={} job={} club={}",
            s.name.as_deref().unwrap_or(""),
            s.age,
            s.ca,
            s.pa,
            s.job.unwrap_or(""),
            s.club.as_deref().unwrap_or("")
        ));
    }
    w
}

/// What to look at when the game version differs from the pinned offsets (see crates/reader/REPIN.md).
pub fn repin_hint(r: &ScanResult) -> String {
    let mut top = String::new();
    for (i, (offset, count)) in r.class_histogram.iter().take(8).enumerate() {
        if i > 0 {
            top.push_str(", ");
        }
        let _ = write!(top, "0x{offset:X}={}", n0(*count));
    }
    format!(
        "Game version {} is not one of the verified versions ({}): check the data. Largest class-offset peaks: {top}. See crates/reader/REPIN.md.",
        r.game_version.as_deref().unwrap_or("?"),
        r.supported_version.as_deref().unwrap_or("")
    )
}
