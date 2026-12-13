# Scout Reporter reader (`scoutreporter-reader`)

Reads the database of a running Football Manager 27 (or 26) from `fm.exe`'s memory and writes it as
a scan: a lines file (`scan.ndjson`) or a scan database. The Electron desktop app (`apps/desktop`)
ships the `scoutreporter-reader` binary in `resources/reader` and runs it when you press **Scan
search** (or F9), **Scan club**, or **Scan save**; the native desktop app (`crates/desktop`) will call
the library's `scan` function in-process. Adapted from
[FMSuperScout](https://github.com/mavarobli/FMSuperScout) (MIT), see `UPSTREAM.md`. This crate is the
Rust port of the C# reader (`reader/`), with the same command line, output and data; the C# reader is
no longer shipped and stays only as the reference for `scan-check` until the native app ships.

It only asks Windows for read access to `fm.exe` (`PROCESS_VM_READ | PROCESS_QUERY_INFORMATION`)
and never writes to the game.

## Use from the desktop app

```rust
use scoutreporter_reader::{scan, ScanOptions, ScanScope, DatabaseChoice, Progress, ScanSummary, ScanError, ErrorCode};

let summary: Result<ScanSummary, ScanError> = scan(
    ScanOptions {
        out_dir: scans_dir.join("latest"),      // diagnostics.txt (and scan.ndjson) go here
        scope: ScanScope::Search,               // Full | Search | Club
        db: DatabaseChoice::Men,                // Men | Women | Both
        previous_exists: true,                  // refuse a thinned-out scan when there is one to keep
        sqlite: Some(db_file),                  // an empty scan database with its tables (create it first)
        ..Default::default()
    },
    |p: Progress| { /* p.phase: "memory" | "clubs" | "people" | "writing", p.progress 0..1 */ },
    |line: &str| { /* the scan log */ },
);
```

`progress` is called from the scan's threads (it must be `Send`), `log` on the calling thread.
`ScanSummary` holds what the `done` line holds (file, players, staff, version ok, game, game version,
elapsed time, step timings); `ScanError` has a `code` (`ErrorCode`, with `as_str()` and
`exit_code()`) and the message for the user. One scan runs at a time, across processes (the named
mutex `Local\ScoutReporter-reader-scan`): a second one fails with `ErrorCode::Busy`.

With `sqlite` the scan is written into that database, whose tables the caller has created
(`scoutreporter_core::scan::db_schema::create_tables()`); the caller adds the indexes afterwards. A
whole-save scan is written while it is read.

## Command line

```bash
scoutreporter-reader scan --out <dir> [--db men|women|both] [--only-search|--only-club] [--previous-exists] [--sqlite <file>]
scoutreporter-reader version
```

`scan` writes `<dir>/scan.ndjson`, a lines file with one JSON object per line (format:
`packages/core/scan/README.md`), and `<dir>/diagnostics.txt`. With `--sqlite <file>` it writes the
scan into that scan database instead, which must exist with its tables: a whole save is over 700 MB
as JSON, and writing, reading back and importing it took longer than reading FM. A whole-save scan
is written while it is read. SQLite is bundled. It reports on stdout as JSON lines (`progress`, `log`,
`done`, `error`). Exit codes: 0 done, 2 FM not running, 3 a scan is already running, 4 FM runs as
administrator, 5 save not loaded, 6 nothing found, 7 too much memory unreadable, 8 no search result,
9 no managed club records, 64 usage, 1 other.

The scan also reads the result of FM's Player Search and Staff Search screens (every person FM
found with the filters set there, such as "Player's interest"): those people get `inSearch`, and
`meta.searchPlayers` / `meta.searchStaff` count them. See `SEARCH_SESSION_TYPE` in `src/fields.rs`
and `REPIN.md`.

With `--only-search` (how the desktop app scans by default) only those people are written, plus
your own club: its players and staff, and its players out on loan. The scan is then an export of
the search on screen (`meta.scope` is "search"). When FM has no search result, the scan fails with
`no-search`. **Scan club** passes `--only-club` and uses `meta.scope` "club". It reads the managed
club's staff and players, including players loaned in or out, and reports `no-club` when no
records for the managed club are found. With neither flag, the scan keeps the whole save.

Developer commands for finding things in FM's memory (plain text output, read-only like the scan):
`probe-chain --uids a,b,c,d,...` finds a list that leads to the given players in order (for example
the rows of a search on screen), `probe-peek --addr 0x... [--rtti] [--refs]` shows what is at an
address, the class name of a vtable and what refers to it, and `probe-lists` / `probe-find` list
arrays of players and references to players. `REPIN.md` shows how they were used. Also
`--force-retry` (do the snapshot retry, see `PERFORMANCE.md`), `--also-lines` (with `--sqlite`, write
scan.ndjson too) and the hidden `create-db <file>`, which makes an empty scan database with the app's
tables (replacing `<file>`), for testing and timing `--sqlite`.

Safety rules kept from upstream: a scan that finds nobody is never written; a scan that could not
read more than 10% of memory (even after retrying from a frozen snapshot) is refused when there is
an earlier scan to keep using (an existing `scan.ndjson`, or `--previous-exists`, which the app
passes when it has stored scans); and the file is written to a temp file, then moved into place.
When `game_plugin.dll`'s version is not one the offsets are verified on (`verified_minors` in
`src/fields.rs`), the scan still runs, but `meta.versionOk` is false and the app warns.

## Layout

| File | What |
|---|---|
| `src/lib.rs` | The library API: `scan`, `ScanOptions`, `Progress`, `ScanSummary`, `open_fm` |
| `src/main.rs` | The `scoutreporter-reader` binary: arguments and the JSON-lines protocol |
| `src/scanner.rs` | The scan: find pass, merge, contracts, squads, date, search result, reading people |
| `src/mem.rs` | Typed reads with the page cache, FM's strings, class recognition, RTTI lookup |
| `src/platform/` | Windows (`windows.rs`: ReadProcessMemory, regions, modules, snapshot, mutex); a stub elsewhere |
| `src/fields.rs` | The offsets per FM version |
| `src/decode.rs` | Pure decoding of FM's raw values |
| `src/dump_writer.rs`, `src/json.rs` | scan.ndjson |
| `src/sqlite.rs` | The scan database writer (`--sqlite`) and `create_scan_db` |
| `src/diagnostics.rs` | diagnostics.txt |
| `src/probe.rs` | The `probe-*` developer commands |
| `src/tests.rs` | Tests that do not need the game |

## Build and test

```bash
cargo build --release -p scoutreporter-reader   # target/release/scoutreporter-reader.exe
cargo test -p scoutreporter-reader
```

The tests cover what does not need the game: value decoding, version resolution, the RTTI lookup,
the JSON output, the scan database rows and the write rules. Reading a live FM is checked against a
reference scan: start FM27, load a save, and run `node reader/tools/scan-check.mjs --exe
target/release/scoutreporter-reader.exe --ref <reference scan.ndjson>` (see `PERFORMANCE.md`), and
compare a few players with the game (see `REPIN.md`, step 4).

The crate builds on other systems too (the Windows parts are behind `cfg(windows)`; elsewhere a scan
reports "not running"), so its pure parts can be tested anywhere.

Speed: every scan logs how long each step took (`Steps:` in the log and in diagnostics.txt, and the
`timings` of the summary); see [PERFORMANCE.md](PERFORMANCE.md).

## Supported versions

| Game | Verified on | Notes |
|---|---|---|
| FM27 | game_plugin 27.0.x, 27.1.x and 27.2 | Pinned on 27.0.1, verified upstream against FM 27.0 (02-11-2026); 27.1 confirmed by a user scan (17-11-2026); 27.2 confirmed against the C# reader on full, club and `--sqlite` scans and its search result against FM's Player Search (10-12-2026) |
| FM26 | game_plugin 26.3.x | From tdg6661's Cheat Engine tables |

After an FM patch, see `REPIN.md`.

## Mac (later)

On macOS one process cannot read another: upstream loads a module inside FM (`mac/` and
`core/MemScan.Mac.cs`, not ported), so the app has to start FM itself.
