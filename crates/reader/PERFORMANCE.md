# Reader speed

How the reader spends its time, and how to check that a faster reader still reads the same data.

## Where the time goes

A scan has these steps. Each is timed: the times are in the reader's log (`Steps: ...`), in
diagnostics.txt, in the `timings` of `ScanSummary` and of the `done` line.

| Step | What it does |
|---|---|
| open | Lists FM's memory regions and finds its two modules, caches the module images |
| version | Reads game_plugin.dll's version, finds FM's search class (RTTI lookup in the image) |
| find | The scan pass: copies the heap in 32 MB pieces (workers share a queue) and notes every person in it (UID, address, CA/PA, contract, birth date), from the copied memory |
| merge | Joins the pieces' finds in a fixed order |
| contracts | Each player's contract club (the owner) |
| squads | Links players to the club whose squad they are in (clubs read in parallel) |
| date | The in-game date and season year |
| search | Finds the people in FM's search result |
| pick | Search and club scans only: picks the people to read (the search result and your club) |
| read people | Reads the picked people's fields: name, attributes, contract, club, personality |
| diagnostics | diagnostics.txt, and keeping only the search (`--only-search`) |
| write | Writes the scan database (`--sqlite`; a whole save is written while it is read, so this is the rest) or scan.ndjson |

Copying FM's memory is cheap: about 0.25 s per worker for 5 GB with 8 workers. A single small read
costs about 0.8 µs, because every one goes through Windows (ReadProcessMemory), and reading a person
takes 150 to 250 of them. So the speed comes from making fewer calls, not from the language:

- Small reads fetch the whole 4 KB page once and serve the rest from it (a per-thread page cache,
  1 MB, direct-mapped; Windows grants access per page, so the results are the same).
- The scan pass reads the values it needs from its own copied block, not from FM.
- The scan pass looks up each distinct vtable candidate in the cached module images once per
  worker (a hash map from the 8-byte value to its class offset), not once per word: most heap words
  that point into a module are the same few thousand values, and each image lookup was two cache
  misses into a 450 MB image. Checking went from about 340 to 115 ms per worker.
- A club candidate's name pointers come from the copied block; only the name itself is read.
- The RTTI lookup of FM's search class scans the image with a vectorised compare (40 ms, was
  150 ms with a plain loop).
- Nations and teams are read once per scan, not once per person (a team's club name, reputation
  and competition are several pages).
- A search scan reads only the people it keeps.
- scan.ndjson is serialised in parallel, in pieces of 1,024 people written in order (the same bytes
  as writing them one by one).
- The scan database is written by one thread while the people are read, in batches of 8,192; the
  reading threads work out each row's values, so the writing thread only binds them, through
  SQLite's C API on a connection without a mutex, in one transaction, with the bulk-load pragmas
  (`journal_mode = OFF`, `synchronous = OFF`, `temp_store = MEMORY`, `cache_size = -262144`).

## Rust against the C# reader, 2026-12-06

FM27 27.1.1 save, 402,282 players and 163,331 staff, a Player Search with 6,439 players (6,528
players and 104 staff kept with your club); FM running on one in-game day, 8 workers. Both readers
run alternately, three rounds; wall time is start to exit as `scan-check.mjs` measures it, "own" is
the reader's `elapsedMs` (scanning, before writing). Other builds were running on the PC at the
time, so both readers are slower than on a quiet PC (the C# reader's own time was 3.1 to 3.6 s for a
full scan earlier that day).

| | C# wall | Rust wall | C# own | Rust own |
|---|---|---|---|---|
| Search scan (`--only-search`) | 2.27 to 2.42 s | 1.01 to 1.12 s | 1.87 to 1.99 s | 0.95 to 1.05 s |
| Full scan, scan.ndjson | 6.7 to 7.6 s | 2.8 to 3.9 s | 4.5 to 5.0 s | 2.2 to 2.5 s |
| Full scan, `--sqlite` | 6.0 to 6.2 s | 3.2 to 3.3 s | 5.2 to 5.3 s | 2.7 to 2.8 s |

Median steps (ms):

```
search  C#:   open 157, version 96, find 717, merge 174, contracts 226, squads 310, date 33, search 14,
              pick 120, read people 70, diagnostics 27, write 147
search  Rust: open 106, version 35, find 353, merge 54, contracts 133, squads 185, date 1, search 10,
              pick 45, read people 43, diagnostics 0, write 9
full    C#:   open 174, version 104, find 776, merge 200, contracts 239, squads 346, date 36, search 16,
              read people 2796, diagnostics 24, write 1870
full    Rust: open 131, version 37, find 365, merge 50, contracts 142, squads 200, date 1, search 10,
              read people 1479, diagnostics 0, write 431
sqlite  C#:   open 150, version 94, find 713, merge 171, contracts 246, squads 337, date 33, search 14,
              read people 3459, diagnostics 28, write 425
sqlite  Rust: open 118, version 36, find 354, merge 54, contracts 150, squads 215, date 1, search 10,
              read people 1762, diagnostics 0, write 395
```

On a quiet PC the same Rust build read the full save in 1.5 to 1.7 s (find 350 to 400 ms, read
people 630 to 660 ms) and a search scan in 0.8 s. Peak memory of a full `--sqlite` scan: 1.35 GB
(the C# reader: 3.76 GB).

Writing scan.ndjson (780 MB) takes 0.4 to 0.5 s, but a second full scan right after the first can
take 1.4 to 3.6 s: Windows is still writing the first file to disk and holds the second back. The C#
reader shows the same (1.7 to 3.9 s). The app writes the scan database (`--sqlite`), which is smaller
and written while the people are read.

With `--sqlite`, reading people is held back by the one writing thread (SQLite inserts into the
uid-keyed tables): 1.7 to 1.8 s against 1.3 to 1.5 s without writing.

## In the Electron app, 2026-12-07

The same save (FM27 27.1.1, 402,282 players, 163,331 staff), a Player Search with 5,654 players
(5,743 players and 104 staff kept with your club), a quiet PC. `scan-check.mjs` found both readers'
scans identical: full (565,613 people), search (5,847), club (193), and the `--sqlite` databases
(every table, and the meta apart from the scan time and reader version).

`apps/desktop/scripts/time-scan.mjs --runs 5`, the packaged app, from clicking Scan search to the
players on screen; the C# run is the same app with the C# reader in `resources/reader`:

| | C# reader | Rust reader |
|---|---|---|
| Search scan, click to players on screen | 1.92 to 2.67 s | 0.75 to 0.90 s |
| The reader in it (start to finish, as the app logs it) | 1.89 to 2.33 s | 0.73 to 0.87 s |

The reader alone (`scan-check.mjs`): a full scan to scan.ndjson took 6.2 s (C#) against 1.7 s
(Rust) wall time; a full `--sqlite` scan 4.2 s against 1.7 s scanning (`elapsedMs`).

## FM 27.2, 2026-12-10

FM27 updated to 27.2 (game_plugin.dll 27.2); a save of 392,635 players and 167,339 staff, FM on
one in-game day, 8 workers, no Player Search on screen (so no search scan). Other builds and a game
were running on the PC. `scan-check.mjs` found both readers' scans identical: full (559,974 people)
and club (188), and the `--sqlite` databases (every table; the meta apart from the scan time and
reader version). Three alternating rounds, wall time from start to exit, "own" is `elapsedMs`:

| | C# wall | Rust wall | C# own | Rust own |
|---|---|---|---|---|
| Club scan (`--only-club`) | 1.66 to 1.94 s | 0.71 to 0.76 s | 1.40 to 1.65 s | 0.65 to 0.68 s |
| Full scan, scan.ndjson | 5.0 to 6.0 s | 1.69 to 1.73 s | 2.9 to 3.3 s | 1.14 to 1.22 s |
| Full scan, `--sqlite` | 4.9 to 5.5 s | 2.08 to 2.22 s | 4.0 to 4.5 s | 1.68 to 1.82 s |

Median steps (ms):

```
full    C#:   open 125, version 83, find 684, merge 116, contracts 154, squads 166, date 29, read people 1771, write 1885
full    Rust: open 72, version 28, find 306, merge 40, contracts 92, squads 76, date 1, read people 519, write 399
sqlite  C#:   open 119, version 72, find 727, merge 135, contracts 176, squads 176, date 30, read people 2891, write 440
sqlite  Rust: open 74, version 32, find 334, merge 43, contracts 100, squads 86, date 1, read people 1090, write 277
```

## The retry

When more than 10 % of FM's memory cannot be read live, the reader scans again from a frozen copy
of it (a VA clone snapshot). After the speed-ups this costs little: on 2026-11-14 a search scan with
a retry took 4.2 s with the C# reader (taking the snapshot 0.35 s, the second scan about 2 s), and its
output was identical to a normal scan. A full scan reads people more slowly from the snapshot, but
full scans are rare. `--force-retry` forces the retry, to test it:

```bash
scoutreporter-reader scan --out C:\tmp\retry --only-search --force-retry
node reader/tools/scan-check.mjs --compare C:\tmp\ref\scan.ndjson C:\tmp\retry\scan.ndjson
```

When Windows is low on memory the snapshot itself can fail (`PssCaptureSnapshot failed (Win32 1450:
Insufficient system resources ...)`); the retry then reads live memory again, and says so in the log.

A search scan could skip the retry when nothing it keeps was lost, but that cannot be told for
sure: your club's squad lists normally hold a few entries that match no player, and staff at your
club are found only through their contracts. So the retry stays.

## Checking a change

`node reader/tools/scan-check.mjs` runs a reader against the running FM, prints the wall time and
the steps, and with `--ref` compares the scan with a reference scan, person by person and field by
field.

```bash
# 1. A reference scan with the reader before the change (keep a copy of that exe):
node reader/tools/scan-check.mjs --exe C:\path\to\old\scoutreporter-reader.exe --out C:\tmp\ref

# 2. Build the changed reader and compare:
cargo build --release -p scoutreporter-reader
node reader/tools/scan-check.mjs --exe target/release/scoutreporter-reader.exe --out C:\tmp\new --ref C:\tmp\ref\scan.ndjson

# Add --only-search to both for a search scan (FM's Player Search must be on screen).
# Compare two files you already have:
node reader/tools/scan-check.mjs --compare C:\tmp\ref\scan.ndjson C:\tmp\new\scan.ndjson
```

For `--sqlite`, make two empty databases with `scoutreporter-reader create-db <file>` and fill one
with each reader; with the same memory layout (the same region count in the `Opening:` log line)
their tables are identical, ids included.

**Keep FM on one in-game day for the whole check: do not press Continue, and wait until FM has
finished processing.** Values, reputations, CA and attributes change as the game moves on, and the
comparison then shows those changes. Two scans of a game that holds still are identical. People
missing from one side of a comparison come from memory that was unreadable in that run; a field
that differs for someone found in both is a real difference. The order of the people in the file
follows FM's memory regions, so it can change between two runs of the same reader when FM's heap
changed; the comparison matches people by kind and UID.
