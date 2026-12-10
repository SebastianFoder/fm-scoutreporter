# Scout Reporter desktop (native): architecture

The brief for everyone building screens in `crates/desktop` (Phase 3 of
`docs/native-desktop-plan.md`). The app is one iced 0.14 application; logic lives in
`crates/core`, scans in `crates/reader` and `crates/scan-db`, copy in `crates/i18n`. This crate is
the window: state, screens, widgets, and the Windows glue.

```
cargo run -p scoutreporter-desktop                     # debug, your real data folder
cargo run -p scoutreporter-desktop -- --user-data-dir=target/ud-dev    # a throwaway folder
cargo build --release -p scoutreporter-desktop         # target/release/scout-reporter.exe
```

The installer installs `scout-reporter.exe` as `Scout Reporter.exe` (Cargo allows no spaces in
binary names): `bun run desktop:native:dist`, see `installer/README.md`.

## Files

| Path | What |
|---|---|
| `src/lib.rs` | `run()`: renderer choice, single instance, AppUserModelID, window and iced settings |
| `src/app.rs` | `App`: app-wide state, messages, scans, loads, settings, tray, F9, updates, keyboard routing, test automation |
| `src/app/header.rs` | the header (fits any width: see its module comment) and the update banner |
| `src/ctx.rs` | `Ctx`: what every screen reads (language, theme, direction, settings, store, datasets, stored scans, scan and update status) |
| `src/datasets.rs` | players, squad and staff from a stored scan (`Datasets`, `PlayersData`, `StaffData`) |
| `src/screens/` | one module per screen (below) |
| `src/widgets/` | shared widgets (below) |
| `src/theme.rs`, `fonts.rs`, `icons.rs` | colours and style functions, Sofia Sans, Lucide icons |
| `src/i18n.rs`, `rtl.rs` | copy, numbers and dates in the language; right to left |
| `src/store.rs` | the web app's localStorage keys in `local-storage.json` |
| `src/electron_import/` | the Electron app's Local Storage copied into the store on the first start (`mod.rs`), with a read-only LevelDB reader (`leveldb.rs`) |
| `src/work.rs` | running work on a thread and getting the result back as a message |
| `src/scan.rs`, `update.rs`, `paths.rs`, `locale.rs`, `tray.rs`, `platform.rs` | scans, updates, data folder, language, tray and F9, Win32 |
| `vendor/iced_graphics` | iced_graphics 0.14.0 with fixes for one-line right-to-left text (see the comments in `src/text.rs`; drop it when iced releases a fix) |
| `vendor/iced_tiny_skia` | iced_tiny_skia 0.14.1 with shadows clipped to the redrawn area, damage that covers shadows and glyph edges, and text clipped to its layer (a pick list's label in a scrolled page drew over the header) (comments marked "Scout Reporter patch" in `src/engine.rs`, `src/layer.rs`, `src/text.rs`; test `tests/software_text_clip.rs`); without it the side panel darkened with every arrow key in the software renderer |
| `installer/` | the NSIS installer, its build script and its tests (`installer/README.md`) |
| `scripts/` | test tools: `run.sh`, `drive.sh`, `startup.sh`, `shot.ps1`, `mem.ps1`, `wheel.ps1`, `window.ps1`, `tray.ps1`, `type.ps1`; `make-fonts.py` |

## State and messages

`App` (app.rs) owns a `Ctx` and one `State` per screen. Each screen module has:

```rust
pub struct State { .. }                   // Default
#[derive(Clone, Debug)] pub enum Message { .. }
impl State {
    pub fn update(&mut self, msg: Message, ctx: &mut Ctx) -> Action<Message>;
    pub fn view<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message>;
    pub fn datasets_changed(&mut self, ctx: &Ctx) -> Task<Message>;   // after every scan load
    pub fn key(&mut self, key: &Key) -> ..;                            // keys no text field took
}
```

`Action<M>` (screens/mod.rs) is a `Task<M>` that yields more of the screen's own messages plus
`Request`s for the app: `Navigate(Route)`, `OpenPlayer(id)`, `StartScan(scope)`, `LoadSnapshot`,
`ReloadActive`, `PatchSettings(json)`, `SetTheme`, `SetLanguage`, `OpenUrl`, ... A screen never
touches another screen's state; to show a player from Growth it requests `OpenPlayer`.

Keyboard: `App::key` gets every key press no widget captured (a focused text field keeps its
arrows) and passes it to the screen on show (`Route`). Arrow keys, Page Up/Down, Home, End and
Enter drive the table (`table::Nav::from_key`). Escape reaches the screen even when a text field
took it (the field lets go of the focus first), so it can cancel what the field was for. App-wide:

- Tab and Shift+Tab move the focus (`operation::focus_next` / `focus_previous`). iced can focus
  only text fields; wrap any other control in `widgets::focusable(control, Message::Act)` to put
  it in the Tab order: it draws a focus ring and sends the message on Enter or Space. The header,
  the language menu and sortable table headers do. Limits: a focused control below the fold is not
  scrolled into view; pick lists and checkboxes cannot be focused.
- Ctrl+F focuses the screen's search field (`focus_search()`; routed in `App::key` for Players
  and Staff; a screen that gets a search adds a line there).

The app wires each screen once (`App::update`, `App::view`, `App::key`, `App::loaded`). Phase 3
work stays inside the screen's own files; a new `Request` or key route is a small change to
app.rs.

Settings is not a screen but a drawer over the whole window (Settings.tsx): `settings::State::drawer`
wraps the window in `App::view`, `Request::OpenSettings(tab)` and the gear (`Route::Settings`, which
`App::navigate` turns into opening the drawer) show it, and `settings::State::key` takes every key
while it is open (Escape closes it), so the screen behind stays visible but does not move.

## Player side panel

A click on a player shows them in a side panel over the screen (PlayerPanel.tsx), not the full
profile. `screens::players::panel::Panel` is that panel for any screen to show over itself; it is
not modal (rows behind stay clickable), Escape and its close button close it, "Full page" sends
`Request::OpenPlayer(id)` (the Players profile):

```rust
use crate::screens::players::panel::{self, Panel, Scoring};
// State: panel: Panel                         Message: Panel(panel::Message)
// a click on a player (Scoring::Profile where the screen scores with the weight profile):
Message::OpenPlayer(id) => Action::task(self.panel.open(id, Scoring::Fm27)),
Message::Panel(m) => self.panel.update(m).map(Message::Panel),
// view, last:      self.panel.view(ctx, screen, Message::Panel)
// key, first:      if self.panel.key(&key) { return Task::none(); }
// datasets_changed: self.panel.datasets_changed(ctx);
```

`is_open()`, `id()` and `close()` are there too. The player list and Compare use it.

## Datasets

`ctx.data: Arc<Datasets>` holds what the scan in use loaded (`datasets.rs`), built on a worker
thread with core's conversion:

- `data.players: Arc<PlayersData>`: `Vec<Player>` with `potential` projected (`build_players`),
  `ca_models` (None without CA/PA, that is with "hidden attributes" off), `source: ImportSource`
  (label, snapshot id, my club, loaned out, totals, search sizes, ...).
- `data.squad: Option<Arc<PlayersData>>`: your club's players, projected separately (as the web
  app's squad import); None without a managed club.
- `data.staff: Arc<StaffData>`: `staff`, `best` (each member's best and preferred-job role, two bytes; role scores are computed on demand with `role_score`, `best`, `preferred`, `scores`), `columns`.
- `generation` (bumped per load), `snapshot_id`, `club_only`, `scope`, `load_ms`.

A big scan loads by `DEFAULT_LOAD_SCOPE` (your club, CA 100+, young PA 130+, at most 40,000 players
and staff). Datasets are not stored: the next start loads the same scan again
(`desktopActiveSnapshot`), 0.1 to 0.3 s. Keep per-screen derived data (sorted indices, scores) in
the screen's `State` and rebuild it in `datasets_changed`; never clone the player list.

## Work off the UI thread

`update` and `view` run on the UI thread and must stay quick. Anything slow goes through
`work::blocking(move || ...)` (one result) or `work::streaming(move |send| ...)` (progress, then a
result); both return a `Task` that yields messages. Guard against stale answers with a counter
(see `growth.rs`, `request`; `App::load`, `load_gen`). Examples: Growth queries, dataset loads,
scans, update downloads; in Phase 3 the Best XI solver and the backroom pick.

## Persistence

- `ctx.store: LocalStore` (store.rs): the web app's localStorage, same keys and the same string
  values (`store::keys`: `weightProfiles`, `highlightProfiles`, `attributeColorProfiles`,
  `savedFormations`, `bestXiSettings`, `squadAnalysisSettings`, `bestBackroomSettings`,
  `scoutReporterScouting`, `theme`, ...). `get(key) -> Option<&str>`, `set(key, string)`,
  `get_json::<T>(key)`, `set_json(key, &T)`, `remove(key)`. Every change is written at once
  (temporary file, then rename). Use core's loaders to read them (`settings::load_weight_config`,
  `ColourConfig::load`, `HighlightConfig::load`, ...), so values the web app wrote load the same.
  `prefill` is for the Electron import and never overwrites.
- Electron import (`electron_import/`): in `App::boot`, before `Prefs::load`, unless
  `desktopElectronImport` is set. Reads `<user data>/Local Storage/leveldb` (Chromium's
  localStorage, LevelDB) read only and without its `LOCK`, so it works while Electron runs; takes the
  items of `scoutreporter://app` (the origin since desktop 0.3.0; before that each launch had its
  own `http://127.0.0.1:<port>`, and the most recently written of those is used when there is no
  `scoutreporter://app`); skips `imported*` (CSV imports) and `umami.*`; fills only keys not set yet
  and sets `desktopElectronImport` (the time) in the same write. A folder it cannot read is logged
  and tried again on the next start; damaged records and blocks are skipped. Key format
  `_<origin>\0<key>`, key and value each with a format byte (0 UTF-16LE, 1 Latin-1). Tests build
  LevelDB folders in code and read one Electron 45 wrote (`tests/fixtures/electron-local-storage`,
  made by `make-electron-local-storage.cjs`); `electron_local_storage_summary` (ignored, needs
  `SR_ELECTRON_LS=<folder>`) prints the key names and sizes of a real copy.
- `settings.json` (desktop settings) goes through `Request::PatchSettings(json!({ .. }))`.
- Stored scans: `scans/<id>/scan.sqlite` and `scans/index.json` through `SnapshotStore` (scan-db).

## Widgets (src/widgets)

| Widget | Use |
|---|---|
| `table` | `table::view(&state, len, columns, Message::Table, dir)`. Virtualised: fixed row height, only rows in view (plus 4 above and below) are built, so 40,000 rows scroll as fast as 40. Header stays put; sortable columns (`Column::sortable()`, `ascending_first()`), the sorted one in ink with the website's underline; widths `Width::Px` or `Width::Fill(portion)`; all-fixed tables scroll sideways with the header following (from the right end for right to left), with `SCROLLBAR_ROOM` (10 px) under the last row so the horizontal scrollbar does not cover it; `Column::group(label)` adds a group row over runs of columns, `tip(text)` a header tooltip (at once), `title(text)` a hover title (after a moment; default: the label), `strong(true)` a bold header; header labels stay on one line, cut with "…". Click on a row and keyboard selection (`TableState::key`). In the page: `TableState::new(h).in_page()` (or `set_in_page(bool)`, e.g. off for "All") lays every row of the current page out in the screen's scrolling page, with no scrollbar of its own (wide tables scroll sideways as a whole); use it for paged lists inside `widgets::page`. The screen owns the order (`Vec<u32>`) and sorts on `TableEvent::Sort`. `cell_text`, `cell_strong`, `cell_small`: one-line cell text. See `screens/players/list.rs`. |
| `button` | `primary`, `outline`, `ghost`, `link`, `with_icon`, `with_end_icon`, `onward` (label and an arrow that points the reading way: "Best XI ->"), `icon`, `group`; `Kind` and `Size` as Button.tsx |
| `segmented` | `segmented::view(&[(value, label)], current, Message::Pick, Size::Md, dir)` |
| `notice` | `notice` (gold warning), `alert` (red error), `success` (green check), `text_body` |
| `overlay` | `modal(screen, dialog, Message::Close, max_width)`, `side_panel(screen, panel, Message::Close, width, dir)` |
| `dropdown` | `drop_down(button, panel, open, Message::Close).at_end(true).rtl(dir.rtl)`: a panel under a button, over the screen (the header's menus; the same as the Players filters' one) |
| `focus` | `focusable(control, Message::Act)`: in the Tab order, focus ring, Enter/Space send the message |
| `ellipsis` | `ellipsis(text).size(..).font(..).style(theme::muted)`: one line cut with "…" to the width it gets |
| `flag` | `flag(locale.info().flag)`: the language picker's 20 x 14 flags |
| `grade` | `stamp(score, StampSize::Sm)`, `badge(grade, tier, size)` |
| `attribute` | `cell(value, &thresholds, estimated, w, h)`: value on its band's colour (`ColourConfig::thresholds()`) |
| `position_map` | `view(position, width)`: the slots a position string covers, on a small pitch |
| `pitch` | `Pitch::new(markers).on_marker(..).on_empty(..).view(w, h)`: a canvas pitch in 68 x 100 units (`PositionSlot::xy`), clickable markers |
| `rich` | `rich::view(tr.parts(key, args), vec![("link", Message::Go(..))], ctx.colors(), size, dir)`: `<b>` and link tags |
| `mod.rs` | text helpers (`body`, `sm`, `small`, `strong`, `title`, `section_title`, `para`, `para_muted`: paragraphs at the website's line spacing), `panel`, `hr`, `page_header`, `page` (centred, scrolling page), `tip` (tooltip at once), `title_tip` (hover title after a moment), `text_width` (measure one line) |

## Theming

`theme.rs` has the website's two palettes (`LIGHT`, `DARK`, converted from the OKLCH values of
`packages/core/themes.ts`) and style functions taking iced's `&Theme`:
`container(..).style(theme::panel)`, `button(..).style(theme::button_outline)`,
`text(..).style(theme::muted)`, `text_input(..).style(theme::field)`, `pick_list(..).style(theme::select)`.
Inside a style closure, `theme::colors(theme)` gives every colour (`paper`, `surface`, `line`,
`ink`, `muted`, `accent`, `positive`, `red`, `gold`, attribute bands, grades, ...). Outside one
(rich text spans, canvases), use `ctx.colors()`. Never hard-code a colour: both themes must work.
Sizes: `theme::TEXT` 15, `SM` 14, `SMALL` 13, `TINY` 12, `TITLE`, `SECTION`, `RADIUS` 6;
`theme::LEADING` 1.5, the website's line spacing, for any text that wraps (`para` has it).
Fonts: `fonts::REGULAR`, `MEDIUM` (`font-medium`), `SEMIBOLD`, `BOLD`, `SECTION` (condensed),
`CONDENSED_HEAVY`. Icons: `icons::icon(Icon::.., px)` (Lucide; every icon the screens use is
there), `icons::directed` / `forward` (mirrored for right to left), `icons::brand_mark`.

The theme follows Windows unless the user picks one (`Request::SetTheme`, stored under "theme").

## Right to left

iced lays out left to right; `ctx.dir: Dir` (rtl.rs) mirrors what needs it for Arabic:

- `dir.row([..])` instead of `row![..]` for rows whose order means something;
- `dir.start()` / `dir.end()` for horizontal alignment, `dir.text_start()` for text;
- `dir.pad(top, end, bottom, start)`, `pad_start`, `pad_end` for side-specific padding;
- paragraphs: `widgets::para(s, dir)` (fills the width, aligned at the start).

Pitches, position maps, the colour preview and other pictures stay left to right. Text shaping
(Arabic joining, bidi inside a line) is cosmic-text's. Check a screen in Arabic before calling it
done (`drive.sh <name> <pid> "lang ar" shot:<file>`).

## Copy (i18n)

All copy comes from `packages/ui/i18n/messages` through `ctx.tr: Tr` (i18n.rs), with the web
app's keys: `tr.t("desktop.home.title")`, `tr.f("desktop.counts.players", &[("count", num(3))])`,
`tr.parts(key, args)` for rich messages. Formatting: `tr.int(n)`, `tr.fixed(n, digits)`,
`tr.signed(n)`, `tr.date(iso)`, `tr.date_time(iso)`, `tr.bytes(n)`, `tr.list(items)`,
`tr.attribute(key)`. Never write English in a view; if a message is missing, add it to the message
files (all 20 languages) as the website does. The language is the `language` setting, else
Windows', else English; `Request::SetLanguage` changes it at once (fonts for Han characters
follow: Yu Gothic for Japanese, Malgun Gothic for Korean, Microsoft YaHei for Chinese).

## Adding a screen

1. `src/screens/<name>.rs` (or a folder) with `State`, `Message`, `update`, `view`,
   `datasets_changed`; start from `placeholder.rs` or `best_xi.rs`.
2. `screens/mod.rs`: `pub mod <name>;`, a `Route` variant and its label key (and `Route::NAV` if it
   belongs in the bar).
3. `app.rs`: a field in `App`, a `Message` variant, and one line each in `update`, `view`,
   `loaded` (datasets_changed) and `key` if it takes keys.

The Phase 3 screens exist already as placeholders with that wiring done:
`players/{mod,list,profile,compare}.rs` and `settings/{weights,columns,colours}.rs` (workstream 1),
`best_xi.rs` and `squad.rs` (workstream 2), `staff/` and `backroom/` (workstream 3, built).

## Testing

- `cargo test -p scoutreporter-desktop`: unit tests (scan pipeline with a fake reader, datasets
  from the sample scan, store, table virtualisation and keys, theme colours, i18n, RTL).
- Build with `--features automation` to drive the app from a command file
  (`scripts/run.sh` and `scripts/drive.sh`, commands in `App::automation`): screens, scans, theme,
  language, keys, screenshots (`shot:<file>`), and `bench <n>` (time to build the screen's
  widgets). User builds never have the feature.
- `scripts/startup.sh` prints startup timings; `mem.ps1` memory; `wheel.ps1` scrolls with the real
  mouse wheel and reports the CPU per step; `window.ps1 -Close` sends the close button's message;
  `tray.ps1 -Click` clicks the tray icon; `type.ps1` types Unicode text (CJK) into the focused field.
  Other commands: `focus` (player search), `setting <json>`, `fakeupdate <version>`, `install`,
  `check`; `players bookmark <row>|deletelist|pagesize <n|all>|name <n>` (Players' own, see
  `players::State::automation`); `growth more|query <text>` (Growth's "Show more" and search).
- Renderer: the software renderer (tiny-skia) is the default (fast start, half the memory);
  `ICED_BACKEND=wgpu` uses the GPU (smoother scrolling on big screens, slower start).
