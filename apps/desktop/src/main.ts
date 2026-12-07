/**
 * Scout Reporter desktop: the website's screens in a window, plus scanning Football Manager's
 * database with the reader (crates/reader, scoutreporter-reader.exe). Windows only for now.
 *
 * Layout of the installed app's resources folder:
 *   web/        Next.js standalone server (apps/web built with SCOUTREPORTER_TARGET=desktop)
 *   reader/     scoutreporter-reader.exe and its upstream licence
 *   sample/     scan-sample.json (the "Load sample scan" button)
 * User data (%APPDATA%/Scout Reporter): settings.json, scans/<id>/scan.sqlite, scans/latest (work dir).
 *
 * A scan: the database process (db-process.ts) makes an empty scan database, the reader fills it
 * while it reads FM (--sqlite), the database process adds the indexes, and the store keeps it. Scan search (and F9)
 * keeps FM's search result and your club. Scan club keeps your club and its loans. Scan save keeps
 * the whole save. Growth compares two scans in SQL.
 */
import { app, BrowserWindow, globalShortcut, ipcMain, net, session, shell, Menu, type IpcMainInvokeEvent } from "electron";
import { existsSync } from "node:fs";
import { appendFile, mkdir, readFile, rm, writeFile } from "node:fs/promises";
import { join, resolve } from "node:path";
import {
  IPC,
  DEFAULT_LOAD_SCOPE,
  normaliseSettings,
  normaliseSnapshotPatch,
  type DesktopSettings,
  type GrowthPage,
  type GrowthQuery,
  type LoadedScan,
  type ScanOutcome,
  type ScanProgress,
  type ScanScope,
  type UpdateState,
} from "@scoutreporter/core/desktop/bridge";
import { compareVersions } from "@scoutreporter/core/desktop/releases";
import type { GrowthSort } from "@scoutreporter/core/scan/growth";
import { DbClient } from "./db-client";
import type { ImportResult } from "./db-ops";
import { runReader, type ReaderRun } from "./reader";
import { SnapshotStore } from "./snapshots";
import { startWebServer, type WebServer } from "./server";
import { APP_ORIGIN, registerAppScheme, serveAppScheme } from "./app-origin";
import { readBuiltPages } from "./built-pages";
import { createTray } from "./tray";
import { downloadInstaller, findLatestRelease, startInstaller } from "./update";

const isDev = !app.isPackaged;
// The app folder (apps/desktop in development, resources/app.asar when installed). Not __dirname:
// the bundler bakes that in at build time.
const appRoot = app.getAppPath();
const repoRoot = join(appRoot, "..", "..");
const resources = isDev ? null : process.resourcesPath;

const paths = {
  web: resources ? join(resources, "web") : join(repoRoot, "apps", "web", ".next-desktop", "standalone"),
  /** The build's .next folder inside the standalone server: the prerendered pages and static files. */
  get next() {
    return join(this.web, "apps", "web", ".next-desktop");
  },
  reader: resources
    ? join(resources, "reader", "scoutreporter-reader.exe")
    : join(repoRoot, "target", "release", "scoutreporter-reader.exe"),
  sample: resources
    ? join(resources, "sample", "scan-sample.json")
    : join(repoRoot, "packages", "core", "fixtures", "scan-sample.json"),
  preload: join(appRoot, "dist", "preload.js"),
  dbProcess: join(appRoot, "dist", "db-process.js"),
  trayIcon: resources ? join(resources, "icon.ico") : join(appRoot, "build", "icon.ico"),
};

// `--user-data-dir=<folder>` keeps settings, scans and the browser profile there instead of
// %APPDATA%\Scout Reporter (the smoke test runs with a throwaway folder). A relative folder is taken
// from the current directory: app.setPath throws "Path must be absolute" otherwise.
const customUserData = process.argv.find((a) => a.startsWith("--user-data-dir="))?.slice("--user-data-dir=".length);
if (customUserData) app.setPath("userData", resolve(customUserData));

const userData = () => app.getPath("userData");
const store = () => new SnapshotStore(join(userData(), "scans"));
const settingsFile = () => join(userData(), "settings.json");

let settings: DesktopSettings = normaliseSettings({});
let server: WebServer | null = null;
let serverStarting: Promise<WebServer> | null = null;
/**
 * Where the window shows the pages: scoutreporter://app (app-origin.ts), the same on every start so
 * what the pages store survives restarts and updates. In development, next dev's own fixed address.
 */
let pageOrigin = "";
let win: BrowserWindow | null = null;
let tray: ReturnType<typeof createTray> | null = null;
/** Set once the app is really quitting (tray Quit, an update): the window may close then. */
let quitting = false;

/** Show the window (kept hidden in the background, or minimized), or open it again. */
function showWindow() {
  if (!win) {
    void createWindow();
    return;
  }
  if (win.isMinimized()) win.restore();
  win.show();
  win.focus();
}

/** The tray icon while the app keeps running in the background (the keepRunning setting). */
function applyTray() {
  if (settings.keepRunning && !tray) {
    tray = createTray(paths.trayIcon, { show: showWindow, quit: () => app.quit() });
  } else if (!settings.keepRunning && tray) {
    tray.destroy();
    tray = null;
  }
  tray?.setLanguage(settings.language, app.getPreferredSystemLanguages());
}

// Has to happen before the app is ready.
registerAppScheme();
let scanning: Promise<ScanOutcome> | null = null;
const db = new DbClient(paths.dbProcess);

/** Share of the progress bar for reading FM (and writing the database); finishing it takes the rest. */
const READ_SHARE = 0.95;

async function loadSettings() {
  try {
    settings = normaliseSettings(JSON.parse(await readFile(settingsFile(), "utf8")));
  } catch {
    settings = normaliseSettings({});
  }
}

async function saveSettings(patch: unknown) {
  const p = (patch && typeof patch === "object" ? patch : {}) as Partial<DesktopSettings>;
  settings = normaliseSettings({ ...settings, ...p });
  await mkdir(userData(), { recursive: true });
  await writeFile(settingsFile(), JSON.stringify(settings, null, 2));
  applyHotkey();
  applyUpdateChecks();
  applyTray();
  return settings;
}

// ---------- updates ----------

/** How often the app asks GitHub for a newer version while it runs. */
const UPDATE_CHECK_MS = 6 * 60 * 60 * 1000;
/** Installers are downloaded here; the folder is cleared on the next start. */
const updateDir = () => join(app.getPath("temp"), "scout-reporter-update");

let update: UpdateState = {
  current: app.getVersion(),
  latest: null,
  available: false,
  checkedAt: null,
  checking: false,
  error: null,
  install: null,
};
let updateTimer: ReturnType<typeof setInterval> | null = null;

function setUpdate(patch: Partial<UpdateState>) {
  update = { ...update, ...patch };
  send(IPC.updateState, update);
}

/** Ask GitHub for the newest desktop release. Only the request itself is sent: no data about you. */
async function checkForUpdate(): Promise<UpdateState> {
  if (update.checking || update.install) return update;
  setUpdate({ checking: true, error: null });
  try {
    const latest = await findLatestRelease((url, init) => net.fetch(url, init), `ScoutReporter-Desktop/${update.current}`);
    setUpdate({
      latest,
      available: !!latest && compareVersions(latest.version, update.current) > 0,
      checkedAt: new Date().toISOString(),
      checking: false,
    });
  } catch (e) {
    setUpdate({ checking: false, checkedAt: new Date().toISOString(), error: `Could not check for updates: ${(e as Error).message}` });
  }
  return update;
}

/** Check soon after start and every few hours, while the setting is on. */
function applyUpdateChecks(firstDelayMs = 0) {
  if (!settings.checkUpdates) {
    if (updateTimer) clearInterval(updateTimer);
    updateTimer = null;
    return;
  }
  if (updateTimer) return;
  updateTimer = setInterval(() => void checkForUpdate(), UPDATE_CHECK_MS);
  setTimeout(() => void checkForUpdate(), firstDelayMs);
}

/**
 * Download the newest version, check it, and run its installer silently; the app closes so the
 * installer can replace it, and the installer starts it again. Your data is not touched.
 */
async function installUpdate(): Promise<UpdateState> {
  if (update.install) return update;
  if (!app.isPackaged) {
    setUpdate({ error: "Updates install only in the installed app." });
    return update;
  }
  if (scanning) {
    setUpdate({ error: "A scan is running. Update when it has finished." });
    return update;
  }
  if (!update.available) await checkForUpdate();
  const latest = update.latest;
  if (!latest || !update.available) return update;
  let lastSent = 0;
  try {
    setUpdate({ install: { phase: "downloading", progress: 0 }, error: null });
    const file = await downloadInstaller(latest, updateDir(), (url, init) => net.fetch(url, init), (share) => {
      const now = Date.now();
      if (now - lastSent < 250 && share < 1) return;
      lastSent = now;
      setUpdate({ install: { phase: share < 1 ? "downloading" : "verifying", progress: share } });
    });
    setUpdate({ install: { phase: "starting", progress: 1 } });
    startInstaller(file);
    // Give the installer a moment to start, then close so it can replace the program files.
    setTimeout(() => app.quit(), 1000);
  } catch (e) {
    setUpdate({ install: null, error: `The update could not be installed: ${(e as Error).message}.` });
  }
  return update;
}

/** F9 scans FM's search from anywhere while the app runs (a global shortcut: other apps lose F9 meanwhile). */
function applyHotkey() {
  globalShortcut.unregister("F9");
  if (settings.hotkey) globalShortcut.register("F9", () => void scan("search"));
}

function send(channel: string, value: unknown) {
  if (win && !win.isDestroyed()) win.webContents.send(channel, value);
}

/** One scan at a time; a second request (button and F9 together) joins the running one. */
function scan(scope: ScanScope): Promise<ScanOutcome> {
  scanning ??= doScan(scope).finally(() => {
    scanning = null;
  });
  return scanning;
}

async function doScan(scope: ScanScope): Promise<ScanOutcome> {
  let outcome: ScanOutcome;
  if (!existsSync(paths.reader)) {
    outcome = {
      ok: false,
      code: "missing-reader",
      message: isDev ? "The reader is not built yet: run bun run reader:build." : "The reader is missing. Reinstall Scout Reporter.",
      log: [],
    };
  } else {
    const workDir = join(userData(), "scans", "latest");
    await mkdir(workDir, { recursive: true });
    // With a real scan stored already, a thinned-out scan is refused rather than stored.
    const previousExists = (await store().list()).some((s) => !s.sample);
    const started = performance.now();
    const scopeArgs = scope === "club" ? ["--only-club"] : scope === "search" ? ["--only-search"] : [];
    // The reader writes the scan database itself, while it reads (a whole save as JSON took longer
    // to write, read back and import than reading FM): the app makes it empty, with the tables.
    const target = join(workDir, "scan.sqlite");
    const filling = `${target}.filling`;
    let run: ReaderRun;
    try {
      await db.request({ op: "create-reader-db", file: filling });
      run = await runReader(
        paths.reader,
        workDir,
        settings.database,
        (p: ScanProgress) => send(IPC.scanProgress, { phase: p.phase, progress: p.progress * READ_SHARE }),
        [...scopeArgs, ...(previousExists ? ["--previous-exists"] : []), "--sqlite", filling],
      );
    } catch (e) {
      run = { done: null, error: { type: "error", code: "failed", message: (e as Error).message }, log: [], exitCode: null };
    }
    const readerMs = performance.now() - started;
    if (!run.done) await rm(filling, { force: true }).catch(() => {});
    if (run.done) {
      try {
        send(IPC.scanProgress, { phase: "importing", progress: READ_SHARE });
        const finishStarted = performance.now();
        const imported = await db.request<ImportResult>({ op: "finish-reader-db", source: run.done.file, target });
        // How long the app's part took, next to the reader's own steps in diagnostics.txt.
        const timing = `App: reader ${ms(readerMs)} (start to finish), indexes ${ms(performance.now() - finishStarted)}`;
        const diagnostics = join(workDir, "diagnostics.txt");
        await appendFile(diagnostics, `
${timing}
`).catch(() => {});
        const { snapshot } = await store().add(target, imported, settings.retention, { diagnostics });
        outcome = { ok: true, snapshot, log: [...run.log, `${timing}, total ${ms(performance.now() - started)}`] };
      } catch (e) {
        outcome = { ok: false, code: "failed", message: `The scan could not be stored: ${(e as Error).message}`, log: run.log };
      }
    } else {
      const error = run.error ?? { code: "failed", message: "The scan failed." };
      outcome = { ok: false, code: error.code, message: error.message, log: run.log };
    }
  }
  send(IPC.scanFinished, outcome);
  return outcome;
}

async function loadSample(): Promise<ScanOutcome> {
  let outcome: ScanOutcome;
  try {
    const workDir = join(userData(), "scans", "latest");
    await mkdir(workDir, { recursive: true });
    const target = join(workDir, "sample.sqlite");
    const imported = await db.request<ImportResult>({ op: "import-json", source: paths.sample, target });
    const { snapshot } = await store().add(target, imported, settings.retention, { sample: true });
    outcome = { ok: true, snapshot, log: ["Loaded the sample scan."] };
  } catch (e) {
    outcome = { ok: false, code: "failed", message: `The sample scan could not be loaded: ${(e as Error).message}`, log: [] };
  }
  send(IPC.scanFinished, outcome);
  return outcome;
}

/** "1.23 s" or "456 ms". */
function ms(n: number): string {
  return n >= 1000 ? `${(n / 1000).toFixed(2)} s` : `${Math.round(n)} ms`;
}

const GROWTH_SORTS: GrowthSort[] = ["caChange", "attributeChange", "paChange", "ca", "age", "name"];

/** A Growth query from the page, with only known fields and sane numbers. */
function growthQuery(value: unknown): GrowthQuery {
  const v = (value && typeof value === "object" ? value : {}) as Partial<GrowthQuery>;
  const int = (n: unknown, min: number, max: number) => {
    const x = Number(n);
    return n === undefined || n === null || n === "" || !Number.isFinite(x) ? undefined : Math.min(max, Math.max(min, Math.round(x)));
  };
  return {
    minCaGain: int(v.minCaGain, -200, 200),
    maxAge: int(v.maxAge, 0, 100),
    query: typeof v.query === "string" ? v.query.slice(0, 100) : undefined,
    sort: GROWTH_SORTS.includes(v.sort as GrowthSort) ? (v.sort as GrowthSort) : "caChange",
    dir: v.dir === "asc" ? "asc" : "desc",
    offset: int(v.offset, 0, 1_000_000) ?? 0,
    limit: int(v.limit, 1, 1000) ?? 100,
  };
}

/** Only our own pages may use the bridge. */
function fromApp(event: IpcMainInvokeEvent): boolean {
  const url = event.senderFrame?.url ?? "";
  return !!pageOrigin && url.startsWith(`${pageOrigin}/`);
}

function handle(channel: string, fn: (...args: unknown[]) => unknown) {
  ipcMain.handle(channel, (event, ...args) => {
    if (!fromApp(event)) throw new Error("Not allowed.");
    return fn(...args);
  });
}

function registerIpc() {
  handle(IPC.scan, (scope) => scan(scope === "full" || scope === "club" ? scope : "search"));
  handle(IPC.listSnapshots, () => store().list());
  handle(IPC.loadSnapshot, async (id, mode) => {
    const started = performance.now();
    const scope = mode === "club" ? { ...DEFAULT_LOAD_SCOPE, onlyClub: true } : DEFAULT_LOAD_SCOPE;
    const loaded = await db.request<LoadedScan>({ op: "load", file: store().scanFile(String(id)), scope });
    console.info(`Loaded scan ${String(id)} in ${ms(performance.now() - started)}`);
    return loaded;
  });
  handle(IPC.compareSnapshots, (fromId, toId, query) =>
    db.request<GrowthPage>({
      op: "compare",
      file: store().scanFile(String(toId)),
      otherFile: store().scanFile(String(fromId)),
      query: growthQuery(query),
    }),
  );
  handle(IPC.deleteSnapshot, (id) => store().delete(String(id)));
  handle(IPC.updateSnapshot, (id, patch) => store().update(String(id), normaliseSnapshotPatch(patch)));
  handle(IPC.loadSample, () => loadSample());
  handle(IPC.getSettings, () => settings);
  handle(IPC.setSettings, (patch) => saveSettings(patch));
  handle(IPC.getUpdateState, () => update);
  handle(IPC.checkForUpdate, () => checkForUpdate());
  handle(IPC.installUpdate, () => installUpdate());
  handle(IPC.openDataFolder, async () => {
    const dir = join(userData(), "scans");
    await mkdir(dir, { recursive: true });
    await shell.openPath(dir);
  });
}

/** The self-hosted Umami server: its tracker script, and where it sends page views (Settings, App, Usage stats). */
const STATS_ORIGIN = "https://stats.sebastianfoder.com";
/** The project hub: the footer breadcrumb's script (/badge.js) and the live status it fetches (/api/status.json). */
const PROJECT_HUB_ORIGIN = "https://sebastianfoder.com";

/** Content Security Policy for our pages. Next's inline bootstrap scripts need 'unsafe-inline'; dev also needs eval. */
function contentSecurityPolicy(): string {
  return [
    "default-src 'self'",
    `script-src 'self' 'unsafe-inline' ${STATS_ORIGIN} ${PROJECT_HUB_ORIGIN}${isDev ? " 'unsafe-eval'" : ""}`,
    "style-src 'self' 'unsafe-inline'",
    "img-src 'self' data: blob:",
    "font-src 'self' data:",
    `connect-src 'self' ${STATS_ORIGIN} ${PROJECT_HUB_ORIGIN}${isDev ? " ws:" : ""}`,
    "object-src 'none'",
    "base-uri 'self'",
    "form-action 'self'",
    "frame-ancestors 'none'",
  ].join("; ");
}

/** Development: the policy on next dev's responses (the installed app sets it in serveAppScheme). */
function applyCsp(origin: string) {
  const csp = contentSecurityPolicy();
  session.defaultSession.webRequest.onHeadersReceived({ urls: [`${origin}/*`] }, (details, callback) => {
    callback({ responseHeaders: { ...details.responseHeaders, "Content-Security-Policy": [csp] } });
  });
}

async function createWindow() {
  if (!pageOrigin) return;
  const origin = pageOrigin;
  win = new BrowserWindow({
    width: 1440,
    height: 900,
    minWidth: 960,
    minHeight: 600,
    title: "Scout Reporter",
    backgroundColor: "#162232",
    autoHideMenuBar: true,
    // Installed, the window takes the exe's icon (build/icon.ico); in development the exe is
    // Electron's own, so set ours.
    ...(isDev && { icon: join(appRoot, "build", "icon.png") }),
    webPreferences: {
      preload: paths.preload,
      contextIsolation: true,
      nodeIntegration: false,
      sandbox: true,
      webSecurity: true,
      spellcheck: false,
      additionalArguments: [`--sr-version=${app.getVersion()}`],
    },
  });
  // Stay on our pages; everything else (FAQ links, GitHub) opens in the browser.
  win.webContents.setWindowOpenHandler(({ url }) => {
    if (/^https?:\/\//.test(url)) void shell.openExternal(url);
    return { action: "deny" };
  });
  win.webContents.on("will-navigate", (event, url) => {
    if (!url.startsWith(`${origin}/`) && url !== origin) {
      event.preventDefault();
      if (/^https?:\/\//.test(url)) void shell.openExternal(url);
    }
  });
  // Kept running in the background: closing only hides the window, so the next open is instant.
  win.on("close", (event) => {
    if (settings.keepRunning && !quitting) {
      event.preventDefault();
      win?.hide();
    }
  });
  win.on("closed", () => {
    win = null;
  });
  await win.loadURL(`${origin}/desktop`);
}

async function main() {
  if (!app.requestSingleInstanceLock()) {
    app.quit();
    return;
  }
  // Opening the app again (shortcut, Start menu) while it runs shows the running one.
  app.on("second-instance", () => showWindow());
  app.on("window-all-closed", () => {
    if (!settings.keepRunning || quitting) app.quit();
  });
  app.on("before-quit", () => {
    quitting = true;
  });
  app.on("will-quit", () => {
    globalShortcut.unregisterAll();
    // A server still starting is stopped once it has.
    if (server) server.stop();
    else void serverStarting?.then((s) => s.stop(), () => {});
    db.stop();
  });

  // The same id as the installer's shortcuts (electron-builder.yml appId), so Windows groups the
  // window under the Scout Reporter shortcut and its icon on the taskbar.
  app.setAppUserModelId("com.sebastianfoder.scoutreporter");
  await app.whenReady();
  if (!isDev) Menu.setApplicationMenu(null);
  await loadSettings();
  registerIpc();
  const starting = startWebServer(paths.web);
  serverStarting = starting;
  const failed = async (e: unknown) => {
    const { dialog } = await import("electron");
    dialog.showErrorBox("Scout Reporter", (e as Error).message);
    app.quit();
  };
  if (process.env.SR_DEV_URL) {
    try {
      server = await starting;
    } catch (e) {
      await failed(e);
      return;
    }
    // next dev runs on a fixed port, and its hot reload needs a websocket to it: load it directly.
    pageOrigin = server.origin;
    applyCsp(server.origin);
  } else {
    // The window does not wait for the server: the pages' HTML and scripts come from the build on
    // disk (app-origin.ts), and only what needs the server waits for it.
    starting.then((s) => (server = s), failed);
    pageOrigin = APP_ORIGIN;
    serveAppScheme(
      starting.then((s) => s.origin),
      contentSecurityPolicy(),
      { language: () => settings.language, systemLanguages: () => app.getPreferredSystemLanguages() },
      readBuiltPages(paths.next),
    );
  }
  applyHotkey();
  applyTray();
  // An installer left from the last update has done its work.
  void rm(updateDir(), { recursive: true, force: true }).catch(() => {});
  await createWindow();
  applyUpdateChecks(10_000);
}

void main();
