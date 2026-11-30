import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { parsePlayersCsv } from "../parser/csv-parser";
import { scanPlayerToAttributes } from "../scan/convert";
import type { ScanPlayer } from "../scan/schema";
import type { PlayerAttributes } from "../types/player-attributes";
import { feeStatus, feeWithin } from "./fee";
import { EMPTY_CRITERIA, activeCriteria, criteriaFromParams, matchCriteria, withoutCriterion, writeCriteria } from "./criteria";
import { describeDataset, csvScope, scanScope } from "./dataset";
import {
  EMPTY_STORE,
  activeShortlist,
  addToShortlist,
  createShortlist,
  parseStore,
  refreshSeen,
  removeFromShortlist,
  resolveEntries,
  saveView,
  updateEntry,
} from "./shortlists";

const fixture = (name: string) => readFileSync(join(import.meta.dirname, "..", "fixtures", name), "utf8");

function player(over: Partial<PlayerAttributes>): PlayerAttributes {
  return { player: "P", uniqueId: "1", position: "D (R)", age: 20, wage: null, transferValueRange: null, ...over } as PlayerAttributes;
}

test("a CSV's €0 or blank fee is unknown, not free; a scan's clubless player is free", () => {
  // FM writes €0 for contracted players it has no valuation for (fixture: contract to 2029, wage €260 p/w, value €0).
  const rows = parsePlayersCsv(fixture("attribute-fm27-hidden.csv"));
  const contracted = rows.find((p) => p.wage !== null && p.transferValueRange === null);
  assert.ok(contracted, "fixture has a contracted player with no valuation");
  assert.equal(feeStatus(contracted).kind, "unknown");
  assert.ok(rows.every((p) => feeStatus(p).kind !== "free"), "a CSV never confirms a free agent");

  assert.equal(feeStatus(player({ transferValueRange: " n/a " })).kind, "unknown");
  assert.equal(feeStatus(player({ transferValueRange: "Not for Sale" })).kind, "notForSale");
  assert.deepEqual(feeStatus(player({ transferValueRange: "€0 - €75K" })), { kind: "range", low: 0, high: 75_000 });

  const scan = {
    uid: 7, name: "Free Man", birthDate: null, age: 24, nationality: null, club: null, division: null, ca: 100, pa: 120,
    wage: null, contractExpires: null, personality: { professionalism: null }, reputation: { current: 0, world: 0 },
    positions: { DR: 20 }, foot: { left: 10, right: 20 }, height: null, value: 0, askingPrice: null,
    transferStatus: { listed: false, loanListed: false, notForSale: false, setForRelease: false }, attributes: {}, hidden: {},
  } as unknown as ScanPlayer;
  assert.equal(feeStatus(scanPlayerToAttributes(scan)).kind, "free");
  assert.equal(feeStatus(scanPlayerToAttributes({ ...scan, club: "Some FC" })).kind, "unknown");
});

test("a fee limit keeps unknown fees out unless asked, and never fits Not for Sale", () => {
  assert.equal(feeWithin({ kind: "unknown" }, 1e6, false), false);
  assert.equal(feeWithin({ kind: "unknown" }, 1e6, true), true);
  assert.equal(feeWithin({ kind: "free" }, 0, false), true);
  assert.equal(feeWithin({ kind: "notForSale" }, 1e9, true), false);
  assert.equal(feeWithin({ kind: "range", low: 500_000, high: 1_500_000 }, 1e6, false), true);
  assert.equal(feeWithin({ kind: "range", low: 500_000, high: 2_500_000 }, 1e6, false), false);
});

test("position criteria use natural positions, parsed from FM's position strings", () => {
  const match = matchCriteria({ ...EMPTY_CRITERIA, positions: ["DR"] });
  assert.equal(match(player({ position: "D/WB (R)" })), true);
  assert.equal(match(player({ position: "D (RL), M (L)" })), true);
  assert.equal(match(player({ position: "WB (R)" })), false, "a wing-back is not a natural DR");
  assert.equal(match(player({ position: "D (C)" })), false);
  const wb = matchCriteria({ ...EMPTY_CRITERIA, positions: ["DR", "WBR"] });
  assert.equal(wb(player({ position: "WB (R)" })), true);
});

test("age, fee and wage criteria on the sample data", () => {
  const rows = parsePlayersCsv(fixture("attribute.csv"));
  const under1m = rows.filter(matchCriteria({ ...EMPTY_CRITERIA, maxFee: 1_000_000 }));
  const withUnknown = rows.filter(matchCriteria({ ...EMPTY_CRITERIA, maxFee: 1_000_000, includeUnknownFee: true }));
  const unknown = rows.filter((p) => feeStatus(p).kind === "unknown").length;
  assert.ok(unknown > 0);
  assert.equal(withUnknown.length, under1m.length + unknown);
  assert.ok(under1m.every((p) => feeStatus(p).kind === "range"));

  const wages = rows.filter(matchCriteria({ ...EMPTY_CRITERIA, maxWage: 1000 }));
  assert.ok(wages.length > 0 && wages.every((p) => p.wage !== null));
  const teens = rows.filter(matchCriteria({ ...EMPTY_CRITERIA, minAge: 17, maxAge: 18 }));
  assert.ok(teens.every((p) => p.age >= 17 && p.age <= 18));
});

test("criteria round-trip through URL parameters and chips remove one at a time", () => {
  const c = { positions: ["DR" as const, "WBR" as const], minAge: 18, maxAge: 23, maxFee: 2_000_000, includeUnknownFee: true, maxWage: 5000, includeUnknownWage: false };
  const sp = writeCriteria(new URLSearchParams("sort=age&q=smith&pos=GK"), c);
  assert.equal(sp.get("sort"), "age", "other parameters are kept");
  assert.deepEqual(criteriaFromParams(sp), c);
  assert.deepEqual(activeCriteria(c), ["positions", "age", "fee", "wage"]);
  const noFee = withoutCriterion(c, "fee");
  assert.equal(noFee.maxFee, null);
  assert.equal(noFee.includeUnknownFee, false);
  assert.deepEqual(criteriaFromParams(new URLSearchParams("pos=XX,dr&ageMin=abc&fee=-5")), { ...EMPTY_CRITERIA, positions: ["DR"] });
});

test("dataset scope: careers are separate, a replaced CSV keeps its career, the sample is its own", () => {
  assert.equal(csvScope({ kind: "csv", name: "a.csv", importedAt: "", career: "Wrexham" }), "csv:wrexham");
  assert.equal(csvScope({ kind: "csv", name: "b.csv", importedAt: "", career: " wrexham " }), "csv:wrexham");
  assert.notEqual(csvScope({ kind: "csv", name: "a.csv", importedAt: "", career: "Ajax" }), "csv:wrexham");
  assert.equal(csvScope({ kind: "sample", name: "attribute", importedAt: "", career: "Wrexham" }), "sample:attribute");

  const a = scanScope({ kind: "scan", label: "", game: "FM27", manager: "Jane Doe", database: "men", myClub: "Ajax" });
  const b = scanScope({ kind: "scan", label: "", game: "FM27", manager: "Jane Doe", database: "men", myClub: "PSV" });
  const c = scanScope({ kind: "scan", label: "", game: "FM27", manager: "Sam Roe", database: "men", myClub: "Ajax" });
  assert.equal(a, b, "a manager's job change stays in the career");
  assert.notEqual(a, c);

  assert.equal(describeDataset(5000, { kind: "scan", label: "x", total: 400_000 }, null).kind, "scanSubset");
  assert.equal(describeDataset(120, { kind: "scan", label: "x", search: 100, scanScope: "search" }, null).kind, "scanSearch");
  const club = describeDataset(10, { kind: "scan", label: "x", clubOnly: true, sample: true, total: 120 }, null);
  assert.equal(club.kind, "scanClub");
  assert.equal(club.scope, "scan-sample");
  assert.equal(describeDataset(300, { kind: "scan", label: "x", total: 300 }, null).kind, "scanFull");
  assert.equal(describeDataset(40, null, { kind: "sample", name: "attribute", importedAt: "", career: "Default" }).kind, "sample");
});

test("shortlists: same ID in two careers never collides; missing players keep their snapshot", () => {
  const p = player({ uniqueId: "42", player: "Right Back", transferValueRange: "€1M" });
  let [store, ajax] = createShortlist(EMPTY_STORE, "DR targets", "csv:ajax", "Ajax", "t0");
  store = addToShortlist(store, ajax.id, p, "seen1", "t1");
  store = addToShortlist(store, ajax.id, p, "seen1", "t1");
  assert.equal(store.shortlists[0].entries.length, 1, "adding twice keeps one entry");
  store = updateEntry(store, ajax.id, "42", { status: "compare", note: "quick" });

  const created = createShortlist(store, "DR targets", "csv:psv", "PSV", "t2");
  store = created[0];
  const psv = created[1];
  assert.equal(activeShortlist(store, "csv:psv")?.id, psv.id);
  assert.equal(activeShortlist(store, "csv:ajax")?.id, store.shortlists[0].id);

  // Loading PSV data with a different player under ID 42 does not touch the Ajax list.
  const other = new Map([["42", player({ uniqueId: "42", player: "Someone Else" })]]);
  store = refreshSeen(store, "csv:psv", other, "seen2");
  ajax = store.shortlists.find((l) => l.scope === "csv:ajax")!;
  assert.equal(ajax.entries[0].snapshot.name, "Right Back");
  assert.equal(resolveEntries(ajax, "csv:psv", other)[0].player, null, "another scope's list never resolves");

  // Back on Ajax data without the player: kept, with note, status and last-seen.
  const resolved = resolveEntries(ajax, "csv:ajax", new Map());
  assert.equal(resolved[0].player, null);
  assert.equal(resolved[0].note, "quick");
  assert.equal(resolved[0].lastSeenAt, "seen1");

  const same = refreshSeen(store, "csv:ajax", new Map([["42", p]]), "seen1");
  assert.equal(same, store, "nothing changed, same object (no write)");

  store = removeFromShortlist(store, ajax.id, "42");
  assert.equal(store.shortlists.find((l) => l.id === ajax.id)!.entries.length, 0);
});

test("the store survives a reload and drops what it cannot read", () => {
  const created = createShortlist(EMPTY_STORE, "A", "sample:attribute", "", "t");
  let store = created[0];
  const list = created[1];
  store = addToShortlist(store, list.id, player({ uniqueId: "9" }), "s", "t");
  [store] = saveView(store, "U21 DR", "pos=DR&ageMax=21", "t");
  [store] = saveView(store, "u21 dr", "pos=DR&ageMax=20", "t");
  assert.equal(store.views.length, 1, "same name updates the view");
  assert.equal(store.views[0].query, "pos=DR&ageMax=20");
  const reloaded = parseStore(JSON.parse(JSON.stringify(store)));
  assert.deepEqual(reloaded, store);
  assert.deepEqual(parseStore({ version: 2 }), EMPTY_STORE);
  assert.deepEqual(parseStore({ version: 1, shortlists: [{ id: "x" }, null], views: [{ id: 1 }] }).shortlists, []);
});
