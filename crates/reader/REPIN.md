# Re-pinning the offsets after an FM patch

Adapted from FMSuperScout's `docs/repin-guide.md` (MIT).

The reader reads FM's memory at fixed places (offsets in `src/fields.rs`, one layout per FM
version). A big patch (a new minor version such as 27.2) or a new edition (FM28) can move them, though
many patches move nothing (27.1 and 27.2 did not). Signs: the scan has rubbish or (almost) nothing in it.
The app also shows the "game version differs" warning, but it shows that for every version not
yet marked as verified, also one where the data is fine. With the
hints in `diagnostics.txt` this is usually hours of work, not days.

## Step 0: if nothing moved, mark the version as verified

Scan the new version first (step 1) and check the data as in step 4, point 2. If it is right,
no re-pin is needed: add the new minor to the layout's `verified_minors` in `src/fields.rs` (for
27.2 that was `verified_minors: &[0, 1, 2]`), add a case to the `Fields::resolve` tests in
`src/tests.rs`, and update the support tables in `README.md` and `crates/reader/README.md`.
Then do step 4, points 3 and 4.

## Step 1: scan the new version

Start FM on the new patch, load a save and run
`scoutreporter-reader scan --out <dir>`, or press Scan save in the app (its files are
in the app's data folder under `scans/latest`). No game restart or mod is needed. Open
`diagnostics.txt`: it lists the pinned class offsets and the class-offset histogram.

## Step 2: pin the class offsets (`src/fields.rs`)

A new edition gets its own layout with only the fields that moved, plus a line in
`Fields::for_version`. FM27 only moved the manager offset:

```rust
pub static FM27: Fields = Fields {
    game: "FM27",
    supported_major: 27,
    verified_minors: &[0, 1, 2],
    human_manager_offset: 0x440,
    ..FM26_LAYOUT
};
```

For a patch within the same edition, change that layout's values. If an older minor of the
edition is still played and the offsets differ between them, give the patch its own layout
instead, and choose between the two in `Fields::resolve`.

Read the histogram "Class offsets (meta+4) with a plausible UID". Patterns that held on 26.3 and
very likely come back:

- **Every class shows as two peaks exactly 0x28 apart** (for example 0x288/0x2B0). Take the lower
  one of the pair.
- **Staff facet** (`staff_offset`, was 0x100): the biggest peak of all, about the number of people
  in the database.
- **Pure player** (`player_offset`, was 0x288): the second big peak, a bit smaller than staff.
- **Player who is also staff** (`player_staff_offset`, was 0x380): a medium peak, about 5-10% of
  the player peak.
- **Human manager** (`human_manager_offset`, was 0x450, FM27 0x440): a tiny peak counting your own
  managers (usually 1 or 2).

Change the four offsets, run `cargo build --release -p scoutreporter-reader` and scan again. In
`diagnostics.txt` the player and staff counts should be back in the tens of thousands.

## Step 3: check the field offsets (CA/PA first)

Class offsets move more often than field offsets, so you are often done now. Check the sample
players in `diagnostics.txt`: are names, ages, CA/PA and clubs right?

- **Rubbish CA/PA** (all 1, or huge): `plao_ca`/`plao_pa` moved. Find them again with a known
  player: CA and PA are two u16s next to each other, so scan a star's player block (high CA, higher
  PA) for plausible pairs. tdg6661's Cheat Engine tables (the source of the original pins) are
  usually updated soon after a patch; copying from them is faster than searching.
- **Broken names**: `pero_first_name`/`pero_second_name` (nested strings) moved.
- **Broken contract or wage**: `pero_full_contract` or the `con_*` offsets.
- **Odd attributes**: the `plao_attrs` base moved. Values are stored x5, so a known Pace 18 is the
  byte 90.

## Step 4: finish

1. Update `supported_major`/`verified_minors` of the layout in `src/fields.rs`: the minors the
   new offsets are checked on (drop the old minors if the offsets moved).
2. Run a full scan and spot-check it in the app (known players, clubs, values, loans). Put an FM
   squad screen next to the app: age, contract, nationality and wage must match exactly (FM shows
   your currency, the scan is in GBP). Compare attribute profiles per position (GK/ST/DC) with the
   previous version: they should show the same pattern.
3. `cargo test -p scoutreporter-reader` and the app's tests, then a walk through the app.
4. Build a new desktop release.

## FM's search result (`SEARCH_SESSION_TYPE`, `search_*` in `src/fields.rs`)

The scan reads the result of FM's Player Search and Staff Search from an object of the class
`PERSON_SEARCH_EDIT_SESSION`. The class is found by its RTTI name, so a patch that only moves code
does not break it. Two offsets are pinned (found on FM 27.0.1): `search_list` (0x10), a vector
(begin and end pointer) of pointers to entries, and `search_entry_person` (0x00), the pointer to
the person at the start of each entry. 27.2 changed the entry: it now starts with a small vector
(begin, end, capacity), and the person's UID is a u32 at +0x24 (`search_entry_uid`). The scan
tries the two pinned links, then every pointer and UID place in the first 0x60 bytes of the entry,
and takes the link that reaches the most known people; a link that is not pinned is logged
("update search_entry_* in fields.rs"). A list where fewer than 90% of the entries are known
people is ignored, so a wrong offset gives "no search result", not wrong data.

The list holds exactly the rows FM shows, after its filters ("4 Players Found (Filtered)" was a
4-entry list on 27.2; the unfiltered result is not kept next to it). Pointers past the list's end
lead to entries of earlier searches (probe-chain walks into them, 30 players for a 4-row search),
so the list must be read from begin to end, never by walking until the slots stop leading to
people. Only one session object was live on 27.2; when there are several, the scan logs "FM has N
search lists" and the longest list of each kind (players, staff) wins.

Check after a patch: open Player Search in FM, note "N players found", scan, and compare with
"FM search result: N players" in the reader's log (`diagnostics.txt`). If it is 0 or differs:

1. In FM, show the Unique ID column in the search and note the first five or more rows' IDs, in order.
2. `scoutreporter-reader probe-chain --uids id1,id2,id3,id4,id5` prints each list that leads to
   those players in that order: its address, the slot size and the offsets from a slot to the
   player (`pointer via offsets [0x0]` means slot -> entry, entry + 0x0 -> person). The search
   result is the long one. It can run past the real end into entries of an earlier search.
3. `probe-peek --addr <list address> --refs` shows what holds the list: the owning object has the
   list's begin and end pointer next to each other (end = begin + 8 x players found). The value two
   slots before the begin pointer is the object's vtable.
4. `probe-peek --addr <vtable> --rtti` prints the class name. Update `SEARCH_SESSION_TYPE`,
   `search_list` (begin pointer minus object start) and `search_entry_person` / `search_entry_uid`.

The log line "A search list of N entries (session 0x...) was ignored" gives the session address
directly: when N matches FM's "N players found", only the entry link moved. `probe-peek --addr
<session> --count 4` shows the list's begin pointer at +0x10, `probe-peek --addr <begin>` the entry
pointers and `probe-peek --addr <entry> --count 12` an entry. In `probe-chain`'s output the link is
the list with 8-byte slots: `uid via offsets [0x24]` means the UID is at entry + 0x24 and `pointer
via offsets [0x0]` a person pointer at entry + 0x0.

## FM's current date (`TRANSFER_MANAGER_TYPE`, `transfer_today` in `src/fields.rs`)

Ages are worked out on the scan's game date, so a wrong date makes players near their birthday a
year too young or too old. FM's own date is in its transfer manager (one per save): an FM date at
`transfer_today` (0x7F4 on 27.2) and the same date again 4 bytes later. Before 12-12-2026 the reader
used the managed team's fixture schedule, which held the last match (28 Jan with FM on 1 Feb).

Check it: `diagnostics.txt` prints "In-game date", and the scan file's `gameDateSource` is `game`
when it came from the transfer manager. The log line "FM's transfer manager: N found, M usable
dates" means the class or the offset moved (the scan falls back to the schedule).

Find it again (FM running, a save loaded; it needs one day of play):

1. `scoutreporter-reader probe-date --date <FM's date> --save before.txt --show 0`: every place
   holding today's date (hundreds of thousands, most of them old news and history).
2. Let FM go on one day (Continue).
3. `scoutreporter-reader probe-date --date <the new date> --keep before.txt --show 5000`: the places
   that changed with the day, each with the class of the object around it. Most sit in big tables
   (`PLAYING_DATA`); look for a single object, like `TRANSFER_MANAGER +0x7F4` on 27.2.

## Reference: what pins where

| Field (`src/fields.rs`) | Meaning | Moves |
|---|---|---|
| `player_offset` and the other class offsets (meta+4) | class recognition in the scan | often (FM27: manager only) |
| `plao_*` | player block (CA/PA/attributes/positions/value) | sometimes |
| `pero_*` | person block (name/birth date/contract pointer) | rarely |
| `con_*` | contract block (wage/expiry/status flags) | rarely |
| `team_*` / `comp_*` / `club_*` | team, club and competition chain | rarely |
| `transfer_today` | FM's current date (ages) | not seen yet |

Every scan on a broken version is free measurement data, and the scan itself (vtable detection) is
designed to survive patches.
