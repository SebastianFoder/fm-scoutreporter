# Upstream

The reader is adapted from [FMSuperScout](https://github.com/mavarobli/FMSuperScout) by mavarobli,
MIT licensed (see `LICENSE-FMSuperScout`). This crate is the Rust port of Scout Reporter's C# reader
(`reader/`), which was adapted from upstream as below.

Pinned upstream commit: `dbc8b33c84bc7bfc18a5f57483f5dc21768d2e1c` (main, 2026-11-12, FMSuperScout v1.7.3).

| Ours (`crates/reader/src`) | C# reader (`reader/src`) | Upstream | What changed |
|---|---|---|---|
| `fields.rs` | `Fields.cs` | `core/Fields.cs` | Translated to English. Attribute and staff keys renamed to the app's keys (`teamWork`, `workingWithYoungsters`...). Unused fields (deal table, home reputation, condition, morale) dropped. Added `Fields::resolve(major, minor)`. |
| `mem.rs` | `MemScan.cs` | `core/MemScan.cs` | Translated. Mac-only parts (own-buffer registration, exact RTTI classes) dropped. Page cache for small reads; vectorised RTTI lookup. |
| `platform/windows.rs` | `MemScan.Win.cs`, `Program.cs` (finding fm.exe) | `core/MemScan.Win.cs` | Translated. In-process (BepInEx) mode and the buffer pools dropped; clubs are always recognised by shape. |
| `scanner.rs` | `Scanner.cs` | `core/Dumper.cs` | Translated and trimmed: no transfer-deal scan, no status.json, no network-save manager list, no women-database config file (a `--db` flag instead). The two squad walks are merged into one. Same scan loop, snapshot retry, club linking, in-game date and safety checks. |
| `decode.rs` | `Decode.cs` | parts of `core/Dumper.cs` | Pure helpers pulled out so they can be unit-tested; job names in English. |
| `dump_writer.rs` | `DumpWriter.cs` | `WriteJson` in `core/Dumper.cs` | Writes our schema (`packages/core/scan/README.md`), not FMSuperScout's `dump.json`. |
| `json.rs` | `Json.cs` | `core/Json.cs` | Translated; writes into a byte buffer. |
| `lib.rs`, `main.rs` | `Program.cs` | `scanner/Program.cs` | `scan --out <dir>` and `version` only, progress as JSON lines on stdout, plus `diagnostics.txt`. No watcher and no F9 hook: the desktop app owns the hotkey. The scan is also a library call. |

Added (not from upstream):

- FM's search result: `SEARCH_SESSION_TYPE` and `search_list` / `search_entry_person` in `fields.rs`,
  `vtables_of_type` (class lookup by RTTI name) in `mem.rs` and `read_search_results` in
  `scanner.rs` mark the people in the result of FM's Player Search and Staff Search. Upstream
  estimates transfer interest instead; this reads the list FM itself filtered.
- `probe.rs` and the `probe-*` commands: developer tools that find lists of players in memory.
- Club reputation is written per person (`clubReputation`).
- `sqlite.rs`: the scan written straight into the app's scan database.

Left out for now:

- `core/MemScan.Mac.cs` and `mac/` (loader, host module, Swift app): the Mac reader loads inside FM
  and has to start FM itself. Needed for the Mac version of the desktop app.
- `plugin/` (the old BepInEx plugin): not needed, the external reader replaces it.
- `docs/repin-guide.md`: adapted as `REPIN.md`.

To update from upstream, diff upstream `core/Fields.cs` between the pinned commit and the new one
first: offset changes after an FM patch land there.
