# Scout Reporter reader (C#, reference only)

**Not shipped any more.** The desktop app runs the Rust reader in [`crates/reader`](../crates/reader/README.md)
(same command line, same output, same data), and the build and CI no longer build this one. It is kept,
unchanged, as the reference that `reader/tools/scan-check.mjs` compares the Rust reader with (see
[PERFORMANCE.md](PERFORMANCE.md), "Checking a change"), until the native desktop app ships
(`docs/native-desktop-plan.md`, Phase 5). Re-pin offsets in `crates/reader` (its `REPIN.md`); change this
one only to keep a reference for a new FM version.

A small Windows program that reads the database of a running Football Manager 27 (or 26) from
`fm.exe`'s memory and writes it as one JSON file. The desktop app (`apps/desktop`) runs it when you
press **Scan search** (or F9), **Scan club**, or **Scan save**. Adapted from [FMSuperScout](https://github.com/mavarobli/FMSuperScout) (MIT),
see `UPSTREAM.md`.

It only asks Windows for read access to `fm.exe` (`PROCESS_VM_READ | PROCESS_QUERY_INFORMATION`)
and never writes to the game.

## Use

```bash
ScoutReporter.Reader.exe scan --out <dir> [--db men|women|both] [--only-search|--only-club] [--previous-exists] [--sqlite <file>]
ScoutReporter.Reader.exe version
```

`scan` writes `<dir>/scan.ndjson`, a lines file with one JSON object per line (format:
`packages/core/scan/README.md`), and `<dir>/diagnostics.txt`. With `--sqlite <file>` (what the
desktop app uses) it writes the scan into that scan database instead, which the app has created
empty: a whole save is over 700 MB as JSON, and writing, reading back and importing it took longer
than reading FM. A whole-save scan is written while it is read. SQLite is Windows' own
(`winsqlite3.dll`). It reports on stdout as JSON lines (`progress`, `log`, `done`, `error`). Exit codes: 0 done, 2 FM
not running, 3 a scan is already running, 4 FM runs as administrator, 5 save not loaded, 6 nothing
found, 7 too much memory unreadable, 8 no search result, 9 no managed club records, 64 usage.

The scan also reads the result of FM's Player Search and Staff Search screens (every person FM
found with the filters set there, such as "Player's interest"): those people get `inSearch`, and
`meta.searchPlayers` / `meta.searchStaff` count them. See `Fields.SEARCH_*` and `REPIN.md`.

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
arrays of players and references to players. `REPIN.md` shows how they were used.

Safety rules kept from upstream: a scan that finds nobody is never written; a scan that could not
read more than 10% of memory (even after retrying from a frozen snapshot) is refused when there is
an earlier scan to keep using (an existing `scan.ndjson`, or `--previous-exists`, which the app
passes when it has stored scans); and the file is written to a temp file, then moved into place. When
`game_plugin.dll`'s version is not one the offsets are verified on (`Fields.VerifiedMinors`), the
scan still runs, but `meta.versionOk` is false and the app warns.

## Build and test

Needs the .NET 10 SDK. (`bun run reader:build` and `reader:test` build and test the Rust reader now.)

```bash
dotnet publish reader/ScoutReporter.Reader.csproj -c Release   # reader/dist/ScoutReporter.Reader.exe (single file, self-contained)
dotnet test reader/tests
```

The unit tests cover what does not need the game: value decoding, version resolution, the JSON
output and the write rules. Reading a live FM can only be checked by hand: start FM27, load a save,
run `scan`, and compare a few players with the game (see `REPIN.md`, step 4).

Speed: every scan logs how long each step took (`Steps:` in the log and in diagnostics.txt).
`bun run reader:check` times a scan against the running FM and compares it with a reference scan
field by field; see [PERFORMANCE.md](PERFORMANCE.md).

## Supported versions

| Game | Verified on | Notes |
|---|---|---|
| FM27 | game_plugin 27.0.x and 27.1.x | Pinned on 27.0.1, verified upstream against FM 27.0 (02-11-2026); 27.1 confirmed by a user scan (17-11-2026) |
| FM26 | game_plugin 26.3.x | From tdg6661's Cheat Engine tables |

After an FM patch, see `REPIN.md`.

## Mac (later)

On macOS one process cannot read another: upstream loads a module inside FM (`mac/` and
`core/MemScan.Mac.cs`, not copied here yet), so the app has to start FM itself.
