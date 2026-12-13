/**
 * Core parity, TypeScript side: runs packages/core on every fixture and writes one JSON document.
 * crates/core/examples/parity.rs writes the same document from the Rust core; compare.ts diffs them.
 *
 *   bun scripts/parity/ts.ts <out.json>
 *
 * Keep this file and parity.rs in step: same sections, same keys, same inputs, same order.
 */
import "./pin-locale";
import { readFileSync, readdirSync, statSync, writeFileSync } from "node:fs";
import { join, relative } from "node:path";
import { englishExport } from "@scoutreporter/core/parser/export-locale";
import { parsePlayersCsv } from "@scoutreporter/core/parser/csv-parser";
import { groupPlayerAttributes } from "@scoutreporter/core/parser/attribute-grouper";
import { computeDatasetPotentials, type CaModelSet } from "@scoutreporter/core/fm27/potential";
import { fm27PlayerScores } from "@scoutreporter/core/fm27/player-scores";
import { developmentPlan } from "@scoutreporter/core/fm27/development";
import { fm27BenchmarkProfiles, weightedAverage } from "@scoutreporter/core/fm27/benchmarks";
import { computeScore, computeWeightedAverage, computeWeightedAverageOf } from "@scoutreporter/core/scoring";
import { gradeFor } from "@scoutreporter/core/grades";
import { parsePositionSlots, type PositionSlot } from "@scoutreporter/core/position-slots";
import {
  currencyPrefix,
  formatMoney,
  parseBudgetInput,
  parseMoney,
  parseTransferValue,
  parseWeeklyWage,
  transferValueSortKey,
} from "@scoutreporter/core/best-xi/money";
import { feeAmount, feeStatus } from "@scoutreporter/core/scouting/fee";
import { FORMATIONS } from "@scoutreporter/core/best-xi/formations";
import { resolveRole, settingsFor, type Role, type SlotSetting } from "@scoutreporter/core/best-xi/roles";
import { solveBestXi, xiCostRange, type XiSlot } from "@scoutreporter/core/best-xi/solver";
import { compareNames } from "@scoutreporter/core/text";
import { parseStaffCsv, type StaffMember } from "@scoutreporter/core/staff/staff-parser";
import { scoreStaff, type StaffRoleScore } from "@scoutreporter/core/staff/staff-roles";
import { BACKROOM_PRESETS, pickBackroom, type BackroomOptions } from "@scoutreporter/core/staff/backroom";
import {
  isInjured,
  isOnLoan,
  isPickedToStart,
  parseSquadFields,
  type ParsedSquadFields,
} from "@scoutreporter/core/squad/squad-fields";
import {
  analyseSquad,
  findUpgrades,
  type SquadAnalysis,
  type SquadSlotInput,
  type Unavailable,
} from "@scoutreporter/core/squad/analysis";
import { assertScanFile, type ScanFile } from "@scoutreporter/core/scan/schema";
import { scanLoanedOut, scanPlayers, scanStaff } from "@scoutreporter/core/scan/convert";
import { compareScans, filterGrowth, sortGrowth, type GrowthSort } from "@scoutreporter/core/scan/growth";
import type { PlayerWithGroups } from "@scoutreporter/core/players";
import type { PlayerAttributes } from "@scoutreporter/core/types/player-attributes";
import type { AttributeKey, AttributeWeights } from "@scoutreporter/core/types/weights";

type Json = unknown;

const ROOT = join(import.meta.dir, "..", "..");
const FIXTURES = join(ROOT, "packages", "core", "fixtures");

const POSITION_GROUPS = ["GK", "CB", "FB", "WB", "DM", "CM", "WM", "AMW", "AMC", "ST"] as const;

/** A fixed profile next to the FM27 ones, in this key order on both sides. */
const CUSTOM_WEIGHTS: [AttributeKey, number][] = [
  ["finishing", 5],
  ["composure", 4],
  ["pace", 3],
  ["acceleration", 3],
  ["firstTouch", 2],
  ["decisions", 2],
  ["strength", 1],
  ["reflexes", 1],
  ["teamWork", 0],
];
const PROFILES: { id: string; weights: AttributeWeights }[] = [
  ...fm27BenchmarkProfiles().map((p) => ({ id: p.id, weights: p.weights })),
  { id: "custom", weights: Object.fromEntries(CUSTOM_WEIGHTS) },
];

const XI_FORMATIONS = ["4-2-3-1", "4-4-2", "3-5-2"];
const SQUAD_FORMATIONS = ["4-2-3-1", "4-3-3"];
const BUDGETS: { id: string; min?: number; max?: number }[] = [
  { id: "none" },
  { id: "max20m", max: 20_000_000 },
  { id: "max3m", max: 3_000_000 },
  { id: "min5m-max40m", min: 5_000_000, max: 40_000_000 },
  { id: "max1", max: 1 },
];

const MONEY_TEXTS = [
  "",
  " ",
  "€0",
  "€2.5M",
  "€750K",
  "£1.2B",
  "$300",
  "€1,500",
  "€1.500.000",
  "2,500,000",
  "15M",
  "750k",
  "abc",
  "€250K - €2.5M",
  "€250K–€2.5M",
  "€1.9K p/w",
  "€8K p/m",
  "€100K p/a",
  "Not for Sale",
  "N/A",
  "€-5K",
  "12.5m",
  "1 000 000",
  "€ 3.4M",
  "3.4M €",
];
const MONEY_AMOUNTS = [0, 1, 99.5, 999, 1000, 1500, 12_345, 99_999, 250_000, 2_500_000, 12_340_000, 1.5e9, -2_500_000, -750];
const MONEY_LOCALES: (string | undefined)[] = [undefined, "en", "en-GB", "fr", "de", "es", "es-419", "nb", "sv", "ar", "ja", "zh", "ru", "pt"];
const POSITIONS = [
  "GK",
  "D (C)",
  "D (RLC)",
  "D/WB (R)",
  "D/WB/M (L)",
  "DM",
  "M (C)",
  "M/AM (RLC)",
  "AM (C), ST (C)",
  "AM (RL), ST (C)",
  "ST (C)",
  "",
  "WB (L)",
  "D (C), DM, M (C)",
];

function listCsv(dir: string): string[] {
  const out: string[] = [];
  for (const name of readdirSync(dir)) {
    const p = join(dir, name);
    if (statSync(p).isDirectory()) out.push(...listCsv(p));
    else if (name.endsWith(".csv")) out.push(relative(FIXTURES, p).split("\\").join("/"));
  }
  return out;
}

const byCodePoint = (a: string, b: string) => (a < b ? -1 : a > b ? 1 : 0);

function stableOrder<T>(xs: T[], cmp: (a: T, b: T) => number): number[] {
  return xs
    .map((x, i) => ({ x, i }))
    .sort((a, b) => cmp(a.x, b.x) || a.i - b.i)
    .map((e) => e.i);
}

function caModels(models: CaModelSet): Json {
  const byGroup: Record<string, Json> = {};
  for (const g of POSITION_GROUPS) byGroup[g] = models.byGroup[g] ?? null;
  return { global: models.global, byGroup };
}

function group(rows: PlayerAttributes[]) {
  const potentials = computeDatasetPotentials(rows);
  const players: PlayerWithGroups[] = rows.map((p) => ({
    raw: p,
    grouped: groupPlayerAttributes(p),
    potential: potentials.byId.get(p.uniqueId) ?? null,
  }));
  return { potentials, players };
}

function playerReport(p: PlayerWithGroups): Json {
  const s = fm27PlayerScores(p);
  const plan = developmentPlan(p);
  const weighted: Record<string, Json> = {};
  for (const prof of PROFILES) {
    for (const e of [1, 2] as const) {
      weighted[`${prof.id}/${e}`] = {
        average: computeWeightedAverage(p, prof.weights, e),
        score: computeScore(p, prof.weights, e),
        potential: p.potential ? computeWeightedAverageOf(p.potential.attributes, prof.weights, e) : null,
      };
    }
  }
  const fee = feeStatus(p.raw);
  return {
    id: p.raw.uniqueId,
    potential: p.potential ?? null,
    fm27: {
      roles: s.roles,
      best: s.best,
      vsAge: s.vsAge,
      bestPotential: s.bestPotential,
      potentialVsPrime: s.potentialVsPrime,
    },
    grade: gradeFor(s.best.score).grade,
    potentialGrade: s.bestPotential ? gradeFor(s.bestPotential.score).grade : null,
    weighted,
    development: {
      role: plan.role,
      isGoalkeeper: plan.isGoalkeeper,
      endAge: plan.endAge,
      seasonsLeft: plan.seasonsLeft,
      caGap: plan.caGap,
      focus: {
        kind: plan.focus.kind,
        attribute: plan.focus.attribute ?? null,
        name: plan.focus.name,
        reason: plan.focus.reason,
      },
      trainingRole: plan.trainingRole,
      sessions: plan.sessions,
      coaching: plan.coaching.map((c) => ({ group: c.group.id, share: c.share })),
      items: plan.items,
    },
    slots: parsePositionSlots(p.raw.position),
    fee,
    feeAmount: { low: feeAmount(fee, "low"), mid: feeAmount(fee, "mid"), high: feeAmount(fee, "high") },
    transferValue: parseTransferValue(p.raw.transferValueRange),
    transferSortKey: transferValueSortKey(p.raw.transferValueRange),
    weeklyWage: parseWeeklyWage(p.raw.wage),
    currency: currencyPrefix(p.raw.transferValueRange) ?? currencyPrefix(p.raw.wage),
  };
}

function roles(settings: SlotSetting[]): Role[] {
  return settings.map((s) => resolveRole(s, []));
}

/** Best XI the way BestXiClient builds it (mid valuation, unknown fees left out under a budget). */
function bestXi(players: PlayerWithGroups[]): Json {
  const out: Record<string, Json> = {};
  for (const fid of XI_FORMATIONS) {
    const settings = settingsFor(FORMATIONS.find((f) => f.id === fid)!.spots);
    const rs = roles(settings);
    for (const basis of ["current", "potential"] as const) {
      for (const budget of BUDGETS) {
        const budgetActive = budget.min !== undefined || budget.max !== undefined;
        const eligible: { p: PlayerWithGroups; slots: Set<PositionSlot>; cost: number }[] = [];
        for (const p of players) {
          const fee = feeStatus(p.raw);
          if (fee.kind === "notForSale") continue;
          if (fee.kind === "unknown" && budgetActive) continue;
          eligible.push({ p, slots: new Set(parsePositionSlots(p.raw.position)), cost: feeAmount(fee, "mid") ?? 0 });
        }
        const groups = new Map<string, XiSlot["candidates"]>();
        const slots: XiSlot[] = settings.map((s, i) => {
          const role = rs[i];
          const key = `${s.slot}|${role.id}`;
          let candidates = groups.get(key);
          if (!candidates) {
            candidates = [];
            for (const { p, slots: at, cost } of eligible) {
              if (!at.has(s.slot)) continue;
              const attrs = basis === "potential" ? p.potential?.attributes : undefined;
              const score = weightedAverage((k: AttributeKey) => (attrs ? attrs[k] : p.raw[k]), role.weights, role.emphasis);
              candidates.push({ id: p.raw.uniqueId, score, cost });
            }
            groups.set(key, candidates);
          }
          return { key, candidates };
        });
        const res = solveBestXi(slots, { minBudget: budget.min, maxBudget: budget.max, timeLimitMs: 60_000 });
        out[`${fid}/${basis}/${budget.id}`] =
          res.status === "ok"
            ? {
                status: "ok",
                picks: res.picks.map((c) => ({ id: c.id, score: c.score, cost: c.cost })),
                totalScore: res.totalScore,
                totalCost: res.totalCost,
                optimal: res.optimal,
                gap: res.gap,
              }
            : {
                status: "infeasible",
                reason: res.reason,
                unfilled: res.unfilled,
                range: res.reason === "budget" ? xiCostRange(slots) : null,
              };
      }
    }
  }
  return out;
}

function scoreSlots(players: PlayerWithGroups[], settings: SlotSetting[], rs: Role[], basis: string): SquadSlotInput[] {
  const eligible = players.map((p) => ({ p, at: new Set(parsePositionSlots(p.raw.position)) }));
  return settings.map((s, i) => {
    const role = rs[i];
    const candidates = eligible
      .filter((e) => e.at.has(s.slot))
      .map(({ p }) => {
        const now = weightedAverage((k: AttributeKey) => p.raw[k], role.weights, role.emphasis);
        const pa = p.potential?.attributes;
        const potential = pa ? weightedAverage((k: AttributeKey) => pa[k], role.weights, role.emphasis) : null;
        const score = basis === "potential" && potential !== null ? potential : now;
        return { id: p.raw.uniqueId, score, potential };
      });
    return { key: `${s.slot}|${role.id}`, candidates };
  });
}

function analysisJson(a: SquadAnalysis): Json {
  return {
    slots: a.slots,
    firstXi: a.firstXi,
    secondXi: a.secondXi,
    findings: a.findings,
    rest: a.rest,
    selection: a.selection,
  };
}

/** Squad analysis the way SquadClient builds it. */
function squad(players: PlayerWithGroups[], parsed: ParsedSquadFields, scouts: PlayerWithGroups[] | null, hasPotential: boolean): Json {
  const { byId: fields, columns } = parsed;
  const squadIds = new Set(players.map((p) => p.raw.uniqueId));
  const pool = scouts?.filter((p) => !squadIds.has(p.raw.uniqueId)) ?? null;
  const out: Record<string, Json> = {};
  for (const fid of SQUAD_FORMATIONS) {
    const settings = settingsFor(FORMATIONS.find((f) => f.id === fid)!.spots);
    const rs = roles(settings);
    for (const basis of hasPotential ? ["current", "potential"] : ["current"]) {
      for (const [mode, includeLoans, excludeInjured] of [
        ["all", true, false],
        ["available", false, true],
      ] as const) {
        const unavailable = new Map<string, Unavailable>();
        if (!includeLoans) for (const [id, f] of fields) if (isOnLoan(f)) unavailable.set(id, "loan");
        if (excludeInjured) for (const [id, f] of fields) if (!unavailable.has(id) && isInjured(f)) unavailable.set(id, "injured");
        const analysis = analyseSquad({
          slots: scoreSlots(players, settings, rs, basis),
          players: players.map((p) => {
            const f = fields.get(p.raw.uniqueId);
            return {
              id: p.raw.uniqueId,
              age: p.raw.age,
              stars:
                f?.abilityStars != null && f.potentialStars != null
                  ? { ability: f.abilityStars, potential: f.potentialStars }
                  : null,
              playingTime: f?.playingTime ?? null,
              pickedToStart: columns.picked ? isPickedToStart(f) : undefined,
              pickedAt: isPickedToStart(f) ? (parsePositionSlots(f!.picked!)[0] ?? null) : null,
            };
          }),
          goalkeeperSlots: settings.flatMap((s, i) => (s.slot === "GK" ? [i] : [])),
          slotPositions: settings.map((s) => s.slot),
          potentialBasis: basis === "potential",
          unavailable,
        });
        out[`${fid}/${basis}/${mode}`] = {
          analysis: analysisJson(analysis),
          upgrades: pool ? findUpgrades(analysis, scoreSlots(pool, settings, rs, basis)) : null,
        };
      }
    }
  }
  return out;
}

function playersSection(rows: PlayerAttributes[]) {
  const { potentials, players } = group(rows);
  return {
    players,
    json: {
      rows,
      caModels: caModels(potentials.models),
      available: potentials.available,
      players: players.map(playerReport),
      nameOrder: stableOrder(rows, (a, b) => compareNames(a.player, b.player)),
      positionOrder: stableOrder(rows, (a, b) => compareNames(a.position, b.position)),
      bestXi: bestXi(players),
    },
  };
}

function roleScore(r: StaffRoleScore | null): Json {
  return r ? { role: r.role.id, score: r.score, coverage: r.coverage } : null;
}

function staffSection(staff: StaffMember[]): Json {
  const backroom: Record<string, Json> = {};
  const options: [string, BackroomOptions][] = [
    ["default", {}],
    ["freeAgents", { freeAgentsOnly: true }],
    ["preferredJob", { preferredJobOnly: true }],
  ];
  for (const preset of BACKROOM_PRESETS) {
    for (const [oid, opts] of options) {
      const r = pickBackroom(staff, preset.counts, opts);
      backroom[`${preset.id}/${oid}`] =
        r.kind === "empty"
          ? { kind: "empty" }
          : r.kind === "ok"
            ? {
                kind: "ok",
                totalScore: r.totalScore,
                picks: r.picks.map((p) => ({
                  role: p.role.id,
                  member: p.member.uniqueId,
                  score: p.score,
                  coverage: p.coverage,
                  locked: p.locked,
                })),
              }
            : { kind: "short", roles: r.roles.map((x) => ({ role: x.role.id, wanted: x.wanted, eligible: x.eligible })) };
    }
  }
  return {
    scores: staff.map((s) => {
      const sc = scoreStaff(s);
      return { id: s.uniqueId, all: sc.all.map(roleScore), best: roleScore(sc.best), preferred: roleScore(sc.preferred) };
    }),
    nameOrder: stableOrder(staff, (a, b) => compareNames(a.name, b.name)),
    backroom,
  };
}

/**
 * Two scans for Growth: the sample without every seventh player (so the later one has new players),
 * and the sample with a few deterministic changes. parity.rs does the same.
 */
function growthScans(scan: ScanFile): [ScanFile, ScanFile] {
  const older: ScanFile = { ...scan, players: scan.players.filter((_, i) => i % 7 !== 3) };
  const newer: ScanFile = structuredClone(scan);
  newer.meta.gameDate = "2027-10-14";
  newer.players.forEach((p, i) => {
    if (i % 3 === 0) p.ca += 2;
    if (i % 5 === 0) p.pa -= 1;
    if (i % 4 === 0) {
      const a = p.attributes as Record<string, number | null>;
      if (typeof a.finishing === "number") a.finishing = Math.min(20, a.finishing + 1);
      if (typeof a.pace === "number") a.pace = Math.max(1, a.pace - 2);
      if (typeof a.decisions === "number") a.decisions = Math.min(20, a.decisions + 3);
    }
    if (i % 6 === 0 && p.age !== null) p.age += 1;
  });
  return [older, newer];
}

function scanSection(): Json {
  const raw: unknown = JSON.parse(readFileSync(join(FIXTURES, "scan-sample.json"), "utf8"));
  assertScanFile(raw);
  const scan = raw;
  const rows = scanPlayers(scan);
  const club = scan.meta.myClub ?? "";
  const clubRows = scanPlayers(scan, { club });
  const staff = scanStaff(scan);
  const { json } = playersSection(rows);

  const [older, newer] = growthScans(scan);
  const report = compareScans(older, newer);
  const sorts: GrowthSort[] = ["caChange", "attributeChange", "paChange", "ca", "age", "name"];
  const order: Record<string, Json> = {};
  for (const s of sorts) {
    for (const dir of ["asc", "desc"] as const) {
      order[`${s}/${dir}`] = sortGrowth(report.rows, s, dir).map((r) => r.player.uid);
    }
  }
  const filters: Record<string, Json> = {
    gain2: filterGrowth(report.rows, { minCaGain: 2 }).map((r) => r.player.uid),
    age21: filterGrowth(report.rows, { maxAge: 21 }).map((r) => r.player.uid),
    query: filterGrowth(report.rows, { query: " an " }).map((r) => r.player.uid),
    club: filterGrowth(report.rows, { query: club.slice(0, 5) }).map((r) => r.player.uid),
  };
  return {
    players: json,
    clubRows,
    loanedOut: scanLoanedOut(scan, club),
    staff: { members: staff, ...(staffSection(staff) as object) },
    growth: {
      days: report.days,
      newPlayers: report.newPlayers.map((p) => p.uid),
      rows: report.rows.map((r) => ({
        uid: r.player.uid,
        caFrom: r.caFrom,
        caChange: r.caChange,
        paChange: r.paChange,
        attributeChange: r.attributeChange,
        changes: r.changes,
        ageFrom: r.ageFrom,
      })),
      order,
      filters,
    },
  };
}

function staticSection(): Json {
  const grades: Json[] = [];
  for (let s = 0; s <= 20; s += 0.25) grades.push([s, gradeFor(s).grade, gradeFor(s).tier]);
  return {
    money: MONEY_TEXTS.map((t) => ({
      text: t,
      parseMoney: parseMoney(t),
      transferValue: parseTransferValue(t),
      sortKey: transferValueSortKey(t),
      weeklyWage: parseWeeklyWage(t),
      currency: currencyPrefix(t),
      budget: parseBudgetInput(t),
    })),
    formatMoney: MONEY_AMOUNTS.flatMap((n) =>
      MONEY_LOCALES.flatMap((l) => ["€", "£"].map((prefix) => [n, prefix, l ?? null, formatMoney(n, prefix, l)])),
    ),
    grades,
    positionSlots: POSITIONS.map((p) => [p, parsePositionSlots(p)]),
  };
}

function main() {
  const out = process.argv[2];
  const files = listCsv(FIXTURES).sort(byCodePoint);
  const fixtures: Record<string, Json> = {};
  const parsed = new Map<string, PlayerWithGroups[]>();
  // Player imports first: the squad fixtures use their folder's scouting import as the upgrade pool.
  for (const f of files) {
    const name = f.split("/").pop()!;
    if (name.startsWith("staff")) continue;
    const csv = readFileSync(join(FIXTURES, f), "utf8");
    const { players, json } = playersSection(parsePlayersCsv(csv));
    parsed.set(f, players);
    fixtures[f] = { english: englishExport(csv).split("\n"), ...json };
  }
  for (const f of files) {
    const name = f.split("/").pop()!;
    const csv = readFileSync(join(FIXTURES, f), "utf8");
    if (name.startsWith("staff")) {
      const r = parseStaffCsv(csv);
      fixtures[f] = {
        english: englishExport(csv).split("\n"),
        members: r.staff,
        columns: r.columns,
        isStaffExport: r.isStaffExport,
        duplicates: r.duplicates,
        ...(staffSection(r.staff) as object),
      };
    } else if (name.startsWith("squad")) {
      const dir = f.includes("/") ? f.slice(0, f.lastIndexOf("/") + 1) : "";
      const scouts = parsed.get(`${dir}attribute-fm27-hidden.csv`) ?? null;
      const players = parsed.get(f)!;
      const fields = parseSquadFields(csv);
      const hasPotential = players.some((p) => p.potential);
      (fixtures[f] as Record<string, Json>).squad = {
        fields: Object.fromEntries(fields.byId),
        columns: fields.columns,
        withoutScouting: squad(players, fields, null, hasPotential),
        withScouting: scouts ? squad(players, fields, scouts, hasPotential) : null,
      };
    }
  }
  const doc = { fixtures, scan: scanSection(), static: staticSection() };
  const text = JSON.stringify(doc);
  if (out) writeFileSync(out, text);
  else process.stdout.write(text);
}

main();
