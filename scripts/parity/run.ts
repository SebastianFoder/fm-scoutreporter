/**
 * Core parity: packages/core (TypeScript, the website) and crates/core (Rust, the desktop app) must
 * give the same results. Runs both on every fixture in packages/core/fixtures and compares the two
 * documents (see compare.ts for the tolerance). Exits 1 on any difference.
 *
 *   bun run parity                 build the Rust side, run both, compare
 *   bun run parity --no-build      use the already built example (CI builds it in `cargo test`)
 *   bun run parity --limit 200     report more differences
 *
 * A change to scoring or parsing goes into both cores in the same pull request.
 */
import { mkdirSync } from "node:fs";
import { join, resolve } from "node:path";
import { compare, formatDifferences } from "./compare";

const ROOT = join(import.meta.dir, "..", "..");
const OUT = join(ROOT, "target", "parity");
const args = process.argv.slice(2);
const limitAt = args.indexOf("--limit");
const limit = limitAt >= 0 ? Number(args[limitAt + 1]) : 50;
/** Cargo puts the build in CARGO_TARGET_DIR when set (relative to the repo root), else target/. */
const targetDir = process.env.CARGO_TARGET_DIR ? resolve(ROOT, process.env.CARGO_TARGET_DIR) : join(ROOT, "target");
const exe = join(targetDir, "release", "examples", process.platform === "win32" ? "parity.exe" : "parity");

function run(cmd: string[]) {
  const r = Bun.spawnSync(cmd, { cwd: ROOT, stdout: "inherit", stderr: "inherit" });
  if (r.exitCode !== 0) {
    console.error(`parity: ${cmd.join(" ")} failed (exit ${r.exitCode})`);
    process.exit(2);
  }
}

mkdirSync(OUT, { recursive: true });
if (!args.includes("--no-build")) run(["cargo", "build", "--release", "-p", "scoutreporter-core", "--example", "parity"]);

const tsPath = join(OUT, "ts.json");
const rustPath = join(OUT, "rust.json");
let t = performance.now();
run([process.execPath, join(import.meta.dir, "ts.ts"), tsPath]);
const tsMs = performance.now() - t;
t = performance.now();
run([exe, rustPath]);
const rustMs = performance.now() - t;

const ts = JSON.parse(await Bun.file(tsPath).text());
const rust = JSON.parse(await Bun.file(rustPath).text());
const fixtures = Object.keys(ts.fixtures).length;
const r = compare(ts, rust, limit);
const timing = `TS ${Math.round(tsMs)} ms, Rust ${Math.round(rustMs)} ms`;
if (r.count === 0) {
  console.log(`parity: ${fixtures} fixtures and the scan sample, no differences (${timing})`);
} else {
  console.error(`parity: ${r.count} difference(s) (${timing})\n${formatDifferences(r)}`);
  process.exit(1);
}
