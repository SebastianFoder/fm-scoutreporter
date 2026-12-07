/**
 * Compare the two parity documents: numbers within 1e-9 relative (1e-12 absolute near zero),
 * everything else exactly. A missing key and null count as the same (TypeScript leaves optional
 * fields out where Rust writes null). Reports the first `limit` differences by path.
 */
export const REL_TOL = 1e-9;
export const ABS_TOL = 1e-12;

export interface Difference {
  path: string;
  ts: unknown;
  rust: unknown;
}

function numbersMatch(a: number, b: number): boolean {
  if (a === b) return true;
  const diff = Math.abs(a - b);
  return diff <= ABS_TOL || diff <= REL_TOL * Math.max(Math.abs(a), Math.abs(b));
}

const show = (v: unknown) => {
  const s = JSON.stringify(v);
  return s === undefined ? "(missing)" : s.length > 200 ? `${s.slice(0, 200)}...` : s;
};

export function compare(ts: unknown, rust: unknown, limit = 50): { count: number; first: Difference[] } {
  const first: Difference[] = [];
  let count = 0;
  const report = (path: string, a: unknown, b: unknown) => {
    count++;
    if (first.length < limit) first.push({ path, ts: a, rust: b });
  };
  const walk = (a: unknown, b: unknown, path: string) => {
    const an = a === undefined ? null : a;
    const bn = b === undefined ? null : b;
    if (an === null || bn === null) {
      if (an !== bn) report(path, a, b);
      return;
    }
    if (typeof an === "number" && typeof bn === "number") {
      if (!numbersMatch(an, bn)) report(path, a, b);
      return;
    }
    if (Array.isArray(an) || Array.isArray(bn)) {
      if (!Array.isArray(an) || !Array.isArray(bn)) return report(path, a, b);
      if (an.length !== bn.length) report(`${path}.length`, an.length, bn.length);
      const n = Math.min(an.length, bn.length);
      for (let i = 0; i < n; i++) walk(an[i], bn[i], `${path}[${i}]`);
      return;
    }
    if (typeof an === "object" && typeof bn === "object") {
      const ao = an as Record<string, unknown>;
      const bo = bn as Record<string, unknown>;
      const keys = new Set([...Object.keys(ao), ...Object.keys(bo)]);
      for (const k of keys) walk(ao[k], bo[k], path ? `${path}.${k}` : k);
      return;
    }
    if (an !== bn) report(path, a, b);
  };
  walk(ts, rust, "");
  return { count, first };
}

export function formatDifferences(r: { count: number; first: Difference[] }): string {
  const lines = r.first.map((d) => `  ${d.path}\n    ts:   ${show(d.ts)}\n    rust: ${show(d.rust)}`);
  if (r.count > r.first.length) lines.push(`  ... and ${r.count - r.first.length} more`);
  return lines.join("\n");
}

if (import.meta.main) {
  const [tsPath, rustPath, limit] = process.argv.slice(2);
  if (!tsPath || !rustPath) {
    console.error("usage: bun scripts/parity/compare.ts <ts.json> <rust.json> [limit]");
    process.exit(2);
  }
  const read = async (p: string) => JSON.parse(await Bun.file(p).text());
  const r = compare(await read(tsPath), await read(rustPath), limit ? Number(limit) : 50);
  if (r.count === 0) {
    console.log("parity: no differences");
  } else {
    console.error(`parity: ${r.count} difference(s)\n${formatDifferences(r)}`);
    process.exit(1);
  }
}
