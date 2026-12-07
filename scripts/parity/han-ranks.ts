/**
 * Writes crates/core/src/han_ranks.bin: the ICU root collation order of the Han characters of the
 * Basic Multilingual Plane, as one little-endian u16 rank per code point (0xFFFF where the code point
 * is not a unified ideograph). Two ranges, one after the other: U+3400 to U+9FFF (Extension A and the
 * main block) and U+FA00 to U+FA2F (the twelve unified ideographs among the compatibility ones).
 *
 * ICU's root order sorts Han by radical and stroke count, not by code point; crates/core/src/text.rs
 * uses this table so the desktop app sorts Chinese names the way `Intl.Collator` does on the website.
 *
 *   bun scripts/parity/han-ranks.ts
 *
 * Rerun when the ICU version in Node/Bun moves on (it prints the version it used).
 */
import { writeFileSync } from "node:fs";
import { join } from "node:path";

const RANGES: [number, number][] = [
  [0x3400, 0x9fff],
  [0xfa00, 0xfa2f],
];
const NONE = 0xffff;

const han = /\p{Unified_Ideograph}/u;
const chars: number[] = [];
for (const [first, last] of RANGES) {
  for (let cp = first; cp <= last; cp++) if (han.test(String.fromCodePoint(cp))) chars.push(cp);
}

const collator = new Intl.Collator("en", { sensitivity: "base" });
chars.sort((a, b) => collator.compare(String.fromCodePoint(a), String.fromCodePoint(b)) || a - b);
const rank = new Map(chars.map((cp, i) => [cp, i]));

const slots: number[] = [];
for (const [first, last] of RANGES) {
  for (let cp = first; cp <= last; cp++) slots.push(rank.get(cp) ?? NONE);
}
const bytes = new Uint8Array(slots.length * 2);
const view = new DataView(bytes.buffer);
slots.forEach((r, i) => view.setUint16(i * 2, r, true));

const out = join(import.meta.dir, "..", "..", "crates", "core", "src", "han_ranks.bin");
writeFileSync(out, bytes);
console.log(`${chars.length} Han characters ranked (ICU ${process.versions.icu ?? "?"}), ${bytes.length} bytes -> ${out}`);
