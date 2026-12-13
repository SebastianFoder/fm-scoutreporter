# The native app's installer

An NSIS installer for the native app (`crates/desktop`): per user, no admin, unsigned (see
`docs/native-desktop-plan.md`, Decisions). It is built so the Electron app's **Update** button lands on
the native app with nothing else to do: same folder, same exe name, the same uninstall entry, the same
shortcuts and taskbar pin, and the user data in `%APPDATA%\Scout Reporter` never touched.

| File | What |
|---|---|
| `installer.nsi` | the installer and uninstaller |
| `build.ps1` | builds the exe, the installer and `SHA256SUMS.txt` (`bun run desktop:native:dist`) |
| `test-install.ps1` | the installer tests, the release gate (`bun run desktop:native:test-install`) |
| `test/fake-electron.rs` | a stand-in for the Electron app in the tests |
| `../../../.github/workflows/native-desktop-release.yml` | the release workflow |

## Build

```
bun run desktop:native:dist
```

builds `target/release/scout-reporter.exe` and writes `target/installer/Scout-Reporter-Setup-<version>.exe`
(about 6 MB) and `target/installer/SHA256SUMS.txt` (`<sha256>  <file>`, as `sha256sum` writes it and as the
Electron releases have it). `-NoCargo` uses the exe as it is.

It needs `makensis` (NSIS 3): `$env:MAKENSIS`, else on `PATH`, else `Program Files (x86)\NSIS`, else the copy
electron-builder keeps in `%LOCALAPPDATA%\electron-builder\Cache` (NSIS 3.04, there on any PC that has
built the Electron app). CI installs NSIS with `choco install nsis` when the runner has none.

Never run the installer you built on a PC with a real Scout Reporter install unless you mean to update
it: it updates that install. Use the test build (below).

## The version

`version` in `crates/desktop/Cargo.toml` is the one source of truth:

- the app: `CARGO_PKG_VERSION` is the update check's current version and the version in Settings and About;
- the exe's version info: `build.rs` (winresource takes the package version), with ProductName and
  FileDescription "Scout Reporter" and OriginalFilename "Scout Reporter.exe";
- the installer: `build.ps1` reads it with `cargo metadata` and passes it to `installer.nsi` (file name,
  installer version info, DisplayName "Scout Reporter X.Y.Z", DisplayVersion);
- the release: the workflow tags `desktop-v<version>` and refuses a version that has a release already or
  is not newer than the newest `desktop-v*` tag.

To release a new version: change `version` in `crates/desktop/Cargo.toml`, run `cargo check -p
scoutreporter-desktop` (updates `Cargo.lock`), commit both. It must be newer than the last desktop release
(the last Electron release is 0.11.0; the first native one is 0.12.0), or no updater offers it. The
desktop version is separate from the website's (the workspace's 1.x, released by semantic-release).

## What the installer does

Command line, as both updaters pass it (any order; unknown arguments are ignored):

| Argument | Meaning |
|---|---|
| `/S` | no wizard |
| `--updated` | an update: shortcuts are left as they are, and the folder page is skipped |
| `--force-run` | start the app when done (not elevated) |
| `--no-desktop-shortcut` | no desktop shortcut on an install |
| `/D=<folder>` | install there (last, no quotes) |

The Electron updater runs the installer with `/S --force-run` (v0.3.0 to v0.7.5) or `/S --updated
--force-run` (v0.8.0 and later), detached, then quits. The native updater (`src/update.rs`) runs the
next native installer with `/S --updated --force-run` too.

1. **Folder:** `/D=`, else `InstallLocation` under `HKCU\Software\<guid>`, else the folder of the
   uninstall entry's `UninstallString`, else `%LOCALAPPDATA%\Programs\Scout Reporter` (the per-user programs
   folder, as electron-builder). `<guid>` is electron-builder's: UUIDv5 of the appId
   `com.sebastianfoder.scoutreporter` in its namespace `50e065bc-3134-11e6-9bab-38c9862bdaf3`, that is
   `e79eedab-bbdb-5b85-acf3-cafd45bedd4b`. The wizard offers that folder and can change it; a chosen folder
   that is not named after the app gets `Scout Reporter` added, as electron-builder did.
2. **Waits for the app:** every process whose exe is inside that folder (the Electron app, its helper
   processes, the reader, the website's server). On an update or a silent run it waits up to 30 s for them to
   quit, then ends them; a wizard run asks first. Only processes from the install folder are looked at.
3. **Removes the Electron program files**, only when the folder holds an Electron app
   (`resources\app.asar`): `resources\`, `locales\`, `swiftshader\`, `*.pak`, `*.dll`, `*.bin`, `*.dat`,
   `LICENSE.electron.txt`, `LICENSES.chromium.html`, `vk_swiftshader_icd.json`, `uninstallerIcon.ico` and the
   old uninstaller. The old uninstaller is never run: it would unpin the app from the taskbar.
4. **Installs** `Scout Reporter.exe` (cargo's `scout-reporter.exe`; the reader and fonts are inside it),
   `Uninstall Scout Reporter.exe` and `licenses\` (the app's licence, the third-party notices, FMSuperScout's
   licence, the SIL Open Font License of Sofia Sans and Lucide's licence).
5. **Rewrites the same registry keys** in place, so Add/Remove Programs shows one Scout Reporter:
   `HKCU\Software\<guid>` (`InstallLocation`, `KeepShortcuts`, `ShortcutName`) and
   `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\<guid>` (`DisplayName` "Scout Reporter
   X.Y.Z", `DisplayVersion`, `Publisher`, `Comments`, `DisplayIcon`, `InstallLocation`, `UninstallString`
   and `QuietUninstallString` with `/currentuser`, `EstimatedSize`, `NoModify`, `NoRepair`).
6. **Shortcuts** `Scout Reporter.lnk` in the Start menu and on the desktop, with the AppUserModelID
   `com.sebastianfoder.scoutreporter` (the app sets the same id at start, so it groups with the shortcut
   and its taskbar pin). As electron-builder: an update with `--updated` keeps the shortcuts as they are
   (a desktop shortcut the user deleted stays deleted); otherwise both are made again.
7. **Removes** electron-builder's copy of the last Electron installer
   (`%LOCALAPPDATA%\@scoutreporterdesktop-updater\installer.exe`, about 330 MB).
8. **Starts the app** with `--force-run`; when Setup was elevated through UAC ("Run as administrator"),
   through Explorer, so the app runs as the user.

The uninstaller removes the program, its shortcuts (and the pins made from them) and the two registry keys,
and keeps the user data. It also accepts what electron-builder's installers pass to an old version's
uninstaller (`/S /KEEP_APP_DATA /currentuser --updated --keep-shortcuts _?=<folder>`), so installing the
last Electron installer from the download page over the native app (the way back) works and keeps the
shortcuts.

## Pre-releases

The workflow's `prerelease` input (default off) publishes the release as a GitHub pre-release. Neither the
Electron updaters nor the native one look at pre-releases (`pick_desktop_release` skips them, as the
Electron app's `pickDesktopRelease`), so a pre-release reaches only people who download it by hand, and an
Electron user is never moved to it. There is no beta (plan, Phase 5): the release is a normal one.

## Tests (the release gate)

```
bun run desktop:native:test-install      # or: powershell -File crates/desktop/installer/test-install.ps1 [-NoCargo] [-Keep]
```

It builds a TEST variant of the installer (`build.ps1 -Test`) and a fake Electron app, and runs the
installer the way each updater runs it, against a fake Electron install. The TEST variant has its own
uninstall GUID (`00000000-test-scout-reporter-installer`), names ("Scout Reporter Test", shortcuts
included), AppUserModelID, folders under `target/installer-test` and a test user data folder for the app
it starts; it refuses the real install folder. The script ends only processes it started or the installer
under test started, by PID and from the test folder, removes everything it made, and checks at the end
that the real install's registry keys and shortcuts did not change. CI runs it before every release.

The fake Electron install is what electron-builder leaves: `Scout Reporter.exe` and the reader (the fake
app, which starts helper processes from the same folder and quits after a while, or never), the old
uninstaller, `resources\app.asar` and the other Electron files, the registry values under the test GUID,
Start menu and desktop shortcuts, the updater's installer copy, and a user data folder.

| Case | Command line | Checks |
|---|---|---|
| Electron v0.8.0 and later, default folder; the app quits 3 s later; the user had deleted the desktop shortcut | `/S --updated --force-run` | exit 0; waited for the app and its helpers to quit by themselves; Electron files gone; native exe in place under the same name (same build, version info); uninstaller and licences; nothing else in the folder; both registry keys rewritten; one Add/Remove entry; Start menu shortcut kept and pointing at it; desktop shortcut still deleted; the old uninstaller never ran; updater copy removed; app started with the test data folder and still running; user data kept |
| Native over native: an older native build running, quitting a second later | `/S --updated --force-run` | waited; exe replaced; registry, one entry, shortcuts unchanged; app started again; user data kept |
| Electron v0.3.0 to v0.7.5, default folder; the app never quits | `/S --force-run` | waited 8 s (the test build's wait), then ended the app and its helpers; everything above; both shortcuts made again with the AppUserModelID |
| Electron in a custom folder (from the registry) | `/S --updated --force-run` | installed there; nothing in the default folder; shortcuts point there; app started from there |
| Uninstall while the app runs | the entry's `QuietUninstallString` | app ended; folder, shortcuts and both keys removed; user data kept |
| Fresh install, nothing installed before | `/S` | installed in the default folder; registry; both shortcuts with the AppUserModelID; app not started |
| Going back to Electron: an Electron installer runs this uninstaller | `/S /KEEP_APP_DATA /currentuser --updated --keep-shortcuts _?=<folder>` from a copy | exit 0; program files removed; shortcuts kept; keys removed; user data kept |
| Fresh install into a chosen folder | `/S /D=<folder>` | installed there; registry; shortcuts |

Not covered by the script (check by hand with the test build, `target/installer-test/bin`, then run the
script once more to clean up): the wizard (folder page, Browse, the "is running" question, the finish
page's Start checkbox) and the interactive uninstaller.

### Optional: the real Electron versions on a clean VM

Not a release blocker (plan, "Test matrix"); a checklist for when a problem shows up in the field. For each
of desktop-v0.3.0 (oldest with Update), v0.7.5 (last with `/S --force-run`), v0.8.0 (first with
`--updated`) and v0.11.0 (the last Electron release), and for each of the default folder and a custom folder:

1. Install that Electron version; pin it to the taskbar; keep (or make) the desktop shortcut.
2. Load the sample scan (or copy real scans in), change weights, save a formation, add a shortlist.
3. Press **Update** once the native release is published. Before that, the same can be done by hand:
   quit the app and run the native installer the way that version's updater does (`/S --force-run` for
   v0.3.0 to v0.7.5, `/S --updated --force-run` from v0.8.0).
4. Check: the native app starts by itself; scans, settings, weights, formations and shortlists are there;
   the taskbar pin and the shortcuts start the native app and the window groups under the pin;
   Add/Remove Programs has one "Scout Reporter 0.12.0" entry; uninstalling removes the program and the
   shortcuts and keeps `%APPDATA%\Scout Reporter`.

If an older version's updater cannot make the switch, the fix is a "bridge" Electron release that updates
that updater first.
