// Writes the Local Storage fixture for electron_import's tests with Electron itself, under
// scoutreporter://app as the Electron app does (apps/desktop/src/app-origin.ts).
//
// usage: node_modules/electron/dist/electron.exe crates/desktop/tests/fixtures/make-electron-local-storage.cjs <absolute user data folder>
// then copy <folder>/Local Storage/leveldb (without LOCK and LOG*) to tests/fixtures/electron-local-storage.
const { app, BrowserWindow, protocol, session } = require("electron");

const userData = process.argv[process.argv.length - 1];
app.setPath("userData", userData);

protocol.registerSchemesAsPrivileged([
  { scheme: "scoutreporter", privileges: { standard: true, secure: true, supportFetchAPI: true, corsEnabled: true } },
]);

const weights = JSON.stringify({
  profiles: Array.from({ length: 40 }, (_, i) => ({ name: `Profile ${i}`, weights: { pace: 5, acceleration: 4, finishing: i % 5 } })),
  activeProfile: "Profile 3",
});

// Each step is its own commit (flushed before the next). The big values, removed again, are
// enough writes for leveldb to move its log into tables, so the fixture has both.
const steps = [
  `for (let i = 0; i < 4; i++) localStorage.setItem("filler" + i, String(i).repeat(20000));`,
  `for (let i = 0; i < 4; i++) localStorage.removeItem("filler" + i);
   localStorage.setItem("theme", "light");
   localStorage.setItem("removedKey", "soon gone");
   localStorage.setItem("importedPlayersCsv", "Name,Age\\nA,20");
   localStorage.setItem("weightProfiles", ${JSON.stringify(weights)});`,
  `localStorage.setItem("savedFormations", JSON.stringify([{ name: "\u00d6l\u00e7\u00fc 4-4-2 \u4e2d\u6587 \u0639\u0631\u0628\u064a", formation: "4-4-2" }]));
   localStorage.setItem("playersShowMyClub", "0");
   localStorage.removeItem("removedKey");
   localStorage.setItem("theme", "dark");`,
];

const wait = (ms) => new Promise((r) => setTimeout(r, ms));

app.whenReady().then(async () => {
  protocol.handle("scoutreporter", () => new Response("<!doctype html><title>fixture</title>", { headers: { "content-type": "text/html" } }));
  const win = new BrowserWindow({ show: false });
  await win.loadURL("scoutreporter://app/");
  for (const step of steps) {
    await win.webContents.executeJavaScript(`${step}; "ok"`);
    await wait(1500);
    session.defaultSession.flushStorageData();
    await wait(1500);
  }
  app.quit();
});
