# Plan: a native Rust desktop app (the website stays on Next.js)

Status: written 2026-12-07. Phase 0 done (crates, parity test, CI); Phase 1 built and checked on a
live save (the Electron app ships the Rust reader), not yet released. Phase 2 (app shell) and
Phase 3 (Players, Best XI, Squad, Staff, Best backroom, settings) done 2026-12-10: every screen
matches the Electron app on a live full scan; 91 MB private with the full scan loaded and every
screen visited. Phase 4 done 2026-12-10: settings import from Electron's Local Storage (checked
on a copy of real 0.11.0 data), NSIS installer (`crates/desktop/installer`, scripted test: 149
checks pass), release workflow `native-desktop-release.yml` (manual). Now: Phase 5 polish.

## Goal

Replace the Electron desktop app (`apps/desktop`) and the C# memory reader (`reader/`) with one native Rust
program: no webview, no Node, no .NET. The website (`apps/web`, `packages/ui`, `packages/core`) stays on
Next.js and React, unchanged.

People already on the Electron app do nothing differently: they press **Update** in the app as they do
today, and the next version they get is the native app, with their scans, settings, weights, formations,
shortlists, taskbar pin and shortcuts intact.

### Not in scope

- Rewriting the website. It keeps the TypeScript core and React screens.
- New features. The native app matches today's desktop app screen for screen; features come after the switch.
- macOS or Linux builds. Windows x64 only, as today (the reader reads FM's memory through Win32).

## Where things stand

The `rust-rewrite` branch (local only, never pushed) holds a full Rust port. It stays as the reference for
this work. This plan copies only the parts the desktop app needs; the rest stays on that branch for reference.

| Part | On `rust-rewrite` | In this plan |
|---|---|---|
| `crates/core`: parser, scoring, FM27 roles and potential, Best XI, squad, staff, scouting, scan format | Ported, 115 tests; matched the TS output value for value on 56 fixtures (except Chinese name order); 60k-player passes in ~225 ms vs ~750 ms | Keep |
| `crates/reader`: FM memory reader | Same CLI and output as the C# reader; identical data on 565,613 people; about 2x faster with a third of the memory | Keep |
| `crates/scan-db`: scan database, stored scans, settings file | Loads a 402k-player scan in 0.15 to 0.3 s vs 1.3 to 1.5 s | Keep |
| ICU message formatter, plural rules, number formats, locales (in `crates/ui/src/i18n`) | Ported, tested against Node's `Intl` | Keep, moved to its own crate |
| Desktop backend in `crates/desktop` (scan pipeline, updater, paths, growth query) | Written for the Tauri app | Keep the backend, drop Tauri |
| `crates/ui`, `crates/web` (Leptos website), Tauri glue, `crates/desktop/frontend` | Ported | Not copied; reference for porting the screens |
| `bench/baseline/` and `bench/ts/` | Baselines of the current app | Keep |

## Decisions

1. **UI toolkit: iced.** Its text engine (cosmic-text) shapes Arabic, handles mixed-direction text and CJK,
   and it suits large tables. Slint is better documented but weaker at right to left; egui is the simplest
   but renders Arabic poorly. Pin the iced version; it is pre-1.0 and changes API between releases.
2. **Two cores, guarded by parity tests (decided).** The website keeps `packages/core` (TS), the desktop app
   uses `crates/core` (Rust). A parity test runs both on every fixture and fails CI on any difference. A
   change to scoring or parsing is made in both cores in the same pull request.
3. **Ship the Rust reader inside Electron first (recommended).** It is a drop-in replacement and gives users the
   faster scans weeks before the native app.
4. **`rust-rewrite` stays as the reference (decided).** The branch is kept, not merged and not deleted. The
   crates this plan needs are copied from it, and its Leptos screens (`crates/ui/src/features`), Tauri desktop
   backend (`crates/desktop`), browser tests and measurements are the reference for porting each screen,
   next to the React originals.
5. **No code signing certificate (decided).** The app stays unsigned, as today. In-app updates are not
   affected (see "Update path"); fresh downloads from the website keep showing the SmartScreen warning
   ("More info", "Run anyway"), and the download page keeps explaining it.

## Architecture

```
crates/
  core/        pure logic (shared with nothing else; the website keeps packages/core)
  i18n/        ICU messages for 20 languages, read from packages/ui/i18n/messages (one source for both apps)
  reader/      FM memory reader, as a library (in-process scans) and a CLI (scan-check, Phase 1)
  scan-db/     scan.sqlite files, the stored-scans index, settings.json
  desktop/     the native app: iced UI, tray, F9, single instance, updater, installer
```

Inside `crates/desktop`:

- **State and messages:** one iced application; each screen is a module with its own `State`, `Message`,
  `update` and `view`, so screens can be built in parallel. App-wide state holds the loaded datasets (players,
  squad, staff from the active scan), the settings, the theme and the language.
- **Work off the UI thread:** scans, database loads, Growth queries, Best XI solves and update downloads run on
  background threads and report back as messages; the window never blocks.
- **Persistence:** everything the web app kept in localStorage (weight profiles, highlights, attribute colours,
  saved formations, Best XI, squad and backroom settings, shortlists, theme) lives in a JSON file in
  `%APPDATA%/Scout Reporter`, under the same keys and with the same JSON values as the web app.
  `settings.json`, `scans/` and `index.json` keep their current format.
- **Widgets:** a virtualised table (fixed row height, only visible rows built, sticky header, sorting, column
  widths, keyboard selection) for 40,000 rows; buttons, segmented control, side panel and modal, notice, grade
  stamp, attribute cell with colour bands, position map; pitch and charts drawn on a canvas.
- **Look:** the website's colours for light and dark (from `packages/ui/styles/globals.css`), following the
  system theme unless the user picks one; Sofia Sans bundled, system fonts as fallback for Arabic and CJK.
- **Right to left:** iced does not mirror layouts, so a small helper (row order, alignment, start/end
  padding) is used by every screen for Arabic; pitches, position maps and charts stay left to right.
- **Window behaviour:** single instance (named mutex, bring the existing window to front), tray icon and menu,
  F9 global hotkey for a search scan, close to tray as the Electron app does.

## Phases

Each phase ends with its exit criteria met and the measurements in "Measurements" taken.

### Phase 0: branch and shared crates (small)

- New branch from `master`. `rust-rewrite` is left as it is, as the reference.
- Copy from `rust-rewrite`: `crates/core`, `crates/reader`, `crates/scan-db`, the desktop backend modules,
  `bench/`, the root `Cargo.toml` (without the website profile) and `Cargo.lock`.
- Move the pure i18n code out of `crates/ui` into `crates/i18n`, reading the same message files as next-intl.
- Fixtures: the Rust tests read `packages/core/fixtures` (shared with the TS tests).
- CI: `cargo test`, `cargo clippy` and the parity test (below) next to the existing TS checks.

**Exit:** the workspace builds and tests on CI; the parity test passes.

### Phase 1: the Rust reader in the Electron app (small)

- Build `scoutreporter-reader.exe` and ship it in Electron's `resources/reader` in place of
  `ScoutReporter.Reader.exe`. Same arguments, same JSON lines, same scan database.
- Before release: `reader/tools/scan-check.mjs` against the C# reader on a paused save (full, search, club,
  `--sqlite`); no differences.
- Not released on its own (decided 2026-12-10): it ships with the native app in one release.

**Exit:** scans work with the Rust reader; no .NET needed any more.

Done so far (2026-12-07): the app, its build and CI use `crates/reader`; the C# reader is no longer built.
On a live FM27 save scan-check found no difference for full, search, club and `--sqlite` scans; the
smoke test passed on the packaged app with real scans; a search scan in the app takes 0.75 to 0.9 s from
click to players on screen (C# reader: 1.9 to 2.7 s). See `crates/reader/PERFORMANCE.md`.

Re-checked on FM 27.2 (2026-12-10, 392,635 players and 167,339 staff): scan-check found no difference
between the readers for full, club and `--sqlite` scans (no Player Search was on screen, so the search
result is not checked on 27.2 yet). The reader alone, Rust against C#: full scan 1.7 s against 5.0 to
6.0 s wall, full `--sqlite` 2.1 to 2.2 s against 4.9 to 5.5 s, club scan 0.71 to 0.76 s against 1.7
to 1.9 s. 27.2 is now in the verified list.

### Phase 2: native app shell and desktop-only screens (medium)

- The iced application, theming, fonts, 20 languages, the right-to-left helper, persistence, single instance,
  tray, F9, close to tray, the update banner.
- The table widget and shared widgets.
- Scans screen (stored scans: use, rename, star, delete; sample scan; scan settings; empty and error states),
  Growth, desktop settings (retention, hotkey, database, scan scope, language, theme, open data folder), scan
  progress and outcome.
- Loading a scan fills the app-wide datasets with core's conversion and potential projection.
- Text input with an IME (Japanese, Korean, Chinese) checked in the search fields now, not at the end.

**Exit:** real search and full scans on a loaded save, stored and loaded; Growth on two scans; every language
renders (Arabic right to left, Japanese, Chinese, Korean); first measurements taken.

### Phase 3: the feature screens (large; three parallel workstreams)

1. **Players:** list (columns, sorting, filters, search, paging and "All"), scouting criteria and saved filters,
   shortlists, side panel, player profile with FM27 roles, potential and development plan, compare, and the
   Settings tabs for weights, columns, attribute colours and highlights.
2. **Best XI and Squad:** Best XI with formations, the formation editor (drag, click and keyboard), roles per
   slot, budget, current or full-potential basis; Squad overview, depth chart, rest of the squad, upgrades,
   trial.
3. **Staff and Backroom:** staff list with role scores, filters and detail; Best backroom with presets, counts,
   locks and exclusions.

The React screens in `packages/ui` are the specification: same copy (from the message files), same
behaviour, same defaults. The Leptos ports on the `rust-rewrite` branch (`crates/ui/src/features/*`) are the
reference for how each screen maps onto the Rust core's API and for the performance work already done (for
example indices sorted instead of clones, scores computed once per import, windowed rows).

**Exit:** each screen side by side with the Electron app on the same scan shows the same numbers and the same
choices (a checklist per screen); every screen usable with the keyboard.

### Phase 4: migration, installer, updater, release pipeline (medium)

- **Settings import:** on first start, read the Electron app's Local Storage (Chromium LevelDB in
  `%APPDATA%/Scout Reporter/Local Storage/leveldb`, origin from `apps/desktop/src/app-origin.ts`) and copy the
  web-app keys into the new JSON file. Read only, never written. If it fails, start from defaults and keep
  the scans.
- **Installer:** NSIS, per user, built for the in-app update path described below.
- **Updater:** the same GitHub release check as today (newest `desktop-v*` release, `SHA256SUMS.txt`, silent
  install), now in Rust.
- **Release CI:** builds the native exe and installer, names it `Scout-Reporter-Setup-<version>.exe`, uploads it
  with `SHA256SUMS.txt` to a `desktop-v<version>` release.
- **Update test** (release blocker, see "Update path"): the scripted installer test on this PC, against a
  fake Electron install under a test registry key.

**Exit:** the installer test script passes every case.

### Phase 5: polish, test, switch, clean up (medium)

Decided 2026-12-10: no public beta. The app gets a polish pass (an audit of every screen against the
Electron app, then fixes), the user tests it, and then it ships.

- **Polish:** fix what the audit finds before release.
- **Test:** the user tests the release build on their own PC (with their own scans and settings).
- **Switch:** publish the native app as a normal release. From that moment every Electron user is offered it
  through the Update button.
- **Keep a way back for a while:** the last Electron installer stays linked on the download page.
- **Clean up** once the switch has settled: delete `apps/desktop`, `reader/` (C#), `packages/ui/desktop`, the
  website's desktop-only pages (`page.desktop.tsx`) and the desktop build target in `apps/web/next.config.ts`,
  and update the README, download page and release docs.

## Update path: Electron users press Update and get the native app

### How the Electron updater works (apps/desktop/src/update.ts)

1. Finds the newest GitHub release whose tag starts with `desktop-v` and that is not a draft or prerelease.
2. Takes its `.exe` asset and checks it against the release's `SHA256SUMS.txt`.
3. Runs it detached and quits:
   - desktop-v0.3.0 to v0.7.5: `installer.exe /S --force-run`
   - desktop-v0.8.0 and later: `installer.exe /S --updated --force-run`

   desktop-v0.1.0 and v0.2.0 have no Update button.

It does not look inside the installer, so the native app can arrive the same way.

### What the native installer does when run this way

1. **Waits for the Electron app to exit** (it quits right after starting the installer), with a timeout.
2. **Finds the existing install** from the registry, not a fixed path: the Electron installer let users choose
   the folder (`allowToChangeInstallationDirectory: true`). electron-builder writes the install location under
   the app's per-user uninstall key (derived from the app id `com.sebastianfoder.scoutreporter`).
3. **Replaces the program files in that folder:** removes Electron's files and installs the native
   `Scout Reporter.exe` with the same exe name. Pins and shortcuts point at the same path, so they keep
   working. The uninstall entry is rewritten in place (same key, new version and uninstaller), so Add/Remove
   Programs shows one Scout Reporter.
4. **Never touches the user data folder** (`%APPDATA%/Scout Reporter`): scans, `settings.json` and the Electron
   Local Storage the settings import reads from.
5. **Accepts every argument old updaters pass:** `/S` (silent), `--updated` (an update: keep shortcuts),
   `--force-run` (start the app when done); a plain run without them is a normal interactive install.
6. **Starts the native app** when `--force-run` is given.

The native exe sets the same Windows AppUserModelID (`com.sebastianfoder.scoutreporter`) as Electron, so a
taskbar pin groups with the running app.

The version number of the first native release is higher than the last Electron release, so the updater
offers it.

### Test matrix (optional)

Decided 2026-12-10: no VM run. The release gate is the scripted installer test (a fake Electron install
under a test registry key, run the way each updater version runs it), then the user's own testing. The full matrix below
stays as a checklist if a problem shows up in the field.

On a clean Windows VM, for each of: desktop-v0.3.0 (oldest with Update, old arguments), v0.7.5 (last with old
arguments), v0.8.0 (first with `--updated`), and the last Electron release; and for each of: default install
folder, a custom install folder:

1. Install that Electron version; pin it to the taskbar; make a desktop shortcut.
2. Run a sample scan (or copy real scans in), change weights, save a formation, add a shortlist.
3. Press Update.
4. Check: the native app starts by itself; scans, settings, weights, formations and shortlists are there; the
   taskbar pin and shortcut start the native app; Add/Remove Programs has one entry; uninstalling removes the
   program and keeps the user data.

If an older version's updater cannot make the switch, the fix is a "bridge" Electron release that updates
that updater first. Only needed if the matrix finds a problem.

### Limits

- **No Update button, no automatic switch:** desktop-v0.1.0 and v0.2.0 users download the installer once, as
  they would today.
- **No automatic rollback:** if the native app fails on someone's PC, the way back is the old Electron installer
  on the download page. The polish pass, the user's testing and the installer test are what keep this rare.
- **SmartScreen:** unchanged for updates. The app downloads the installer itself, so Windows does not mark it as
  downloaded from the internet and runs it without a prompt, as today. Fresh downloads from the website show
  the SmartScreen warning, as they do now (no certificate, see Decisions).

## Testing

- **Core parity (CI):** run `packages/core` (TS) and `crates/core` (Rust) on every fixture and compare parsed
  rows, `englishExport` output, potential projections, role scores, weighted scores, development plans, staff
  scores, backroom picks, squad analysis and money parsing. Any difference fails. Done: `bun run parity`
  (`scripts/parity/`, `crates/core/examples/parity.rs`; `.github/workflows/rust.yml`), numbers within 1e-9
  relative, everything else exact. Chinese name order, the one difference left, was settled in Rust:
  `text.rs` now sorts Han characters in ICU's root order (radical and stroke count) from a 55 KB rank
  table of U+3400 to U+9FFF (`han_ranks.bin`, made by `scripts/parity/han-ranks.ts` from `Intl.Collator`),
  so the website did not change. Supplementary-plane Han (never seen in FM names) sorts after the table.
- **Rust unit tests:** the ported tests in each crate.
- **Reader correctness:** `scan-check` against C# reference scans on a paused save until the C# reader is deleted.
- **Screens:** a per-screen checklist against the Electron app on the same scan; iced's test helpers for the
  table, settings and the scan flow where practical.
- **Update path:** the scripted installer test, before the switch.
- **Smoke test on every release build:** start, load the sample scan, open every screen, search scan with FM
  running if available, quit.

## Measurements

Taken with the existing scripts (`bench/`, `apps/desktop/scripts/time-scan.mjs` and its native counterpart) on
the same PC and save, at the end of Phases 2, 3 and 5.

| Metric | Electron + C# today | Target |
|---|---|---|
| Startup to window shown | 115 ms | under 100 ms |
| Startup to usable UI | 213 ms | under 150 ms |
| Idle memory, private bytes | 351 MB | under 120 MB |
| Idle memory, working set (all processes) | 489 MB | under 150 MB |
| Installer size | 335 MB | under 20 MB |
| Search scan, click to players on screen | 2.5 to 2.7 s | under 1 s |
| Full scan, click to scan finished | 5.6 to 7.4 s | under 3 s |
| Full scan, click to players on screen | 10.5 to 12.5 s | under 4 s |

For reference, the Tauri prototype on `rust-rewrite` measured 38 ms to window, 338 ms to usable UI (most of it
WebView2 starting), 217 MB private, a 4.1 MB installer, 0.9 s for a search scan and 2.75 to 3.1 s to finish a
full scan.

## Risks

| Risk | Mitigation |
|---|---|
| Two UIs: every new feature is built in React and in iced | Logic stays in the cores, screens stay thin; one message catalogue; a feature isn't done until both apps have it |
| Two cores drift apart | Parity test in CI |
| iced is pre-1.0 and changes API | Pin the version; upgrade on purpose, one release at a time |
| Right to left is manual in iced | The shared helper; an Arabic review pass per screen |
| IME and text input for Japanese, Korean, Chinese | Tested in Phase 2 |
| Screen reader support is weaker than the web's | Keyboard use everywhere; check iced's accessibility support at each upgrade |
| The switch breaks someone's install or loses settings | Read-only settings import with fallback; scripted installer test; polish pass and the user's own testing; old installer kept on the download page |
| A FM update moves memory offsets | Unchanged from today: the reader's re-pin process (`crates/reader/REPIN.md`) |

## Rough effort

| Phase | Size |
|---|---|
| 0: branch and shared crates | small |
| 1: Rust reader in Electron | small |
| 2: shell and desktop-only screens | medium (about the size of the Tauri port) |
| 3: feature screens | large (about 10k lines of UI, three parallel workstreams) |
| 4: migration, installer, updater, CI | medium |
| 5: polish, test, switch, clean up | medium |
