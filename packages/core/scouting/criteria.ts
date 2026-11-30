import type { PlayerAttributes } from "../types/player-attributes";
import { parsePositionSlots, type PositionSlot } from "../position-slots";
import { feeStatus, feeWithin, weeklyWage } from "./fee";

/**
 * Search criteria for the Players list. Every criterion uses a field the import really has:
 * natural positions from the Position column, age, FM's transfer value range and the wage.
 * They live in the URL, so a search can be linked to (from Squad) and saved as a view.
 */
export interface PlayerCriteria {
  /** Natural positions; a player matches when they can play any of them. Empty: any position. */
  positions: PositionSlot[];
  minAge: number | null;
  maxAge: number | null;
  /** Fee ceiling on the middle of FM's value range (0 for a confirmed free agent). */
  maxFee: number | null;
  /** With a fee ceiling: keep players whose fee the source does not give. */
  includeUnknownFee: boolean;
  maxWage: number | null;
  /** With a wage ceiling: keep players whose wage the source does not give. */
  includeUnknownWage: boolean;
}

export const EMPTY_CRITERIA: PlayerCriteria = {
  positions: [],
  minAge: null,
  maxAge: null,
  maxFee: null,
  includeUnknownFee: false,
  maxWage: null,
  includeUnknownWage: false,
};

export const ALL_SLOTS: PositionSlot[] = [
  "GK", "DR", "DC", "DL", "WBR", "WBL", "DM", "MR", "MC", "ML", "AMR", "AMC", "AML", "ST",
];

/** URL parameter names, also what a saved view stores. */
export const CRITERIA_PARAMS = ["pos", "ageMin", "ageMax", "fee", "feeUnknown", "wage", "wageUnknown"] as const;

function num(v: string | null): number | null {
  if (v === null || v.trim() === "") return null;
  const n = Number(v);
  return Number.isFinite(n) && n >= 0 ? n : null;
}

export function criteriaFromParams(sp: Pick<URLSearchParams, "get">): PlayerCriteria {
  const pos = (sp.get("pos") ?? "")
    .split(",")
    .map((s) => s.trim().toUpperCase())
    .filter((s): s is PositionSlot => (ALL_SLOTS as string[]).includes(s));
  return {
    positions: [...new Set(pos)],
    minAge: num(sp.get("ageMin")),
    maxAge: num(sp.get("ageMax")),
    maxFee: num(sp.get("fee")),
    includeUnknownFee: sp.get("feeUnknown") === "1",
    maxWage: num(sp.get("wage")),
    includeUnknownWage: sp.get("wageUnknown") === "1",
  };
}

/** Write `c` into `sp`, removing any criteria parameter it does not set. */
export function writeCriteria(sp: URLSearchParams, c: PlayerCriteria): URLSearchParams {
  for (const k of CRITERIA_PARAMS) sp.delete(k);
  if (c.positions.length) sp.set("pos", c.positions.join(","));
  if (c.minAge !== null) sp.set("ageMin", String(c.minAge));
  if (c.maxAge !== null) sp.set("ageMax", String(c.maxAge));
  if (c.maxFee !== null) {
    sp.set("fee", String(c.maxFee));
    if (c.includeUnknownFee) sp.set("feeUnknown", "1");
  }
  if (c.maxWage !== null) {
    sp.set("wage", String(c.maxWage));
    if (c.includeUnknownWage) sp.set("wageUnknown", "1");
  }
  return sp;
}

export type CriterionKey = "positions" | "age" | "fee" | "wage";

/** The criteria in use, one per removable chip. */
export function activeCriteria(c: PlayerCriteria): CriterionKey[] {
  const out: CriterionKey[] = [];
  if (c.positions.length) out.push("positions");
  if (c.minAge !== null || c.maxAge !== null) out.push("age");
  if (c.maxFee !== null) out.push("fee");
  if (c.maxWage !== null) out.push("wage");
  return out;
}

export function withoutCriterion(c: PlayerCriteria, key: CriterionKey): PlayerCriteria {
  if (key === "positions") return { ...c, positions: [] };
  if (key === "age") return { ...c, minAge: null, maxAge: null };
  if (key === "fee") return { ...c, maxFee: null, includeUnknownFee: false };
  return { ...c, maxWage: null, includeUnknownWage: false };
}

export interface CriteriaMatcher {
  (p: PlayerAttributes): boolean;
}

/** A predicate for `c`; positions are parsed once per player string. */
export function matchCriteria(c: PlayerCriteria): CriteriaMatcher {
  const wanted = new Set(c.positions);
  const slotCache = new Map<string, PositionSlot[]>();
  return (p) => {
    if (wanted.size) {
      let slots = slotCache.get(p.position);
      if (!slots) {
        slots = parsePositionSlots(p.position);
        slotCache.set(p.position, slots);
      }
      if (!slots.some((s) => wanted.has(s))) return false;
    }
    if (c.minAge !== null && p.age < c.minAge) return false;
    if (c.maxAge !== null && p.age > c.maxAge) return false;
    if (c.maxFee !== null && !feeWithin(feeStatus(p), c.maxFee, c.includeUnknownFee)) return false;
    if (c.maxWage !== null) {
      const w = weeklyWage(p);
      if (w === null ? !c.includeUnknownWage : w > c.maxWage) return false;
    }
    return true;
  };
}

/** How many players the fee and wage limits keep only because their value is unknown. */
export function unknownCostCounts(players: PlayerAttributes[]): { fee: number; wage: number } {
  let fee = 0;
  let wage = 0;
  for (const p of players) {
    if (feeStatus(p).kind === "unknown") fee++;
    if (weeklyWage(p) === null) wage++;
  }
  return { fee, wage };
}
