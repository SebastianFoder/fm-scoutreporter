/**
 * Baseline: the desktop app's whole-save scan pipeline, without the window. Mirrors
 * apps/desktop/src/main.ts + db-ops.ts: create the empty scan database, run the reader into it
 * (--sqlite), finish it (indexes, statistics), then load what the screens get (DEFAULT_LOAD_SCOPE).
 *
 *   bun build bench/ts/scan-pipeline.ts --target node --outfile bench/ts/out/scan-pipeline.mjs
 *   node bench/ts/out/scan-pipeline.mjs <reader.exe> <work dir> [runs]
 */
import { spawnSync } from "node:child_process";
import { mkdirSync, rmSync, statSync } from "node:fs";
import { join } from "node:path";
import { createReaderDb, finishReaderDb, loadScanFile } from "../../apps/desktop/src/db-ops";
import { DEFAULT_LOAD_SCOPE } from "../../packages/core/desktop/bridge";

const [exe, work, runsArg] = process.argv.slice(2);
const runs = Number(runsArg ?? 3);
mkdirSync(work, { recursive: true });

for (let i = 1; i <= runs; i++) {
  const filling = join(work, "scan.sqlite.filling");
  const target = join(work, "scan.sqlite");
  rmSync(target, { force: true });
  const t0 = performance.now();
  createReaderDb(filling);
  const t1 = performance.now();
  const r = spawnSync(exe, ["scan", "--out", work, "--sqlite", filling], { encoding: "utf8", maxBuffer: 1 << 28 });
  const t2 = performance.now();
  const done = r.stdout.split(/\r?\n/).find((l) => l.includes('"type":"done"'));
  if (!done) {
    console.error(r.stdout.slice(-2000), r.stderr.slice(-2000));
    process.exit(1);
  }
  const res = await finishReaderDb(filling, target);
  const t3 = performance.now();
  const loaded = loadScanFile(target, DEFAULT_LOAD_SCOPE);
  const t4 = performance.now();
  const d = JSON.parse(done);
  console.log(
    JSON.stringify({
      run: i,
      createMs: Math.round(t1 - t0),
      readerMs: Math.round(t2 - t1),
      readerOwnMs: d.elapsedMs,
      finishMs: Math.round(t3 - t2),
      loadMs: Math.round(t4 - t3),
      totalMs: Math.round(t4 - t0),
      players: d.players,
      staff: d.staff,
      loadedPlayers: loaded.players.length,
      loadedStaff: loaded.staff.length,
      dbBytes: statSync(target).size,
      counts: res.counts,
      timings: d.timings,
    }),
  );
}
