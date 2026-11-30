import type { PlayerAttributes } from "../types/player-attributes";
import { parseTransferValue, parseWeeklyWage, valueEstimate, type Valuation } from "../best-xi/money";

/**
 * What a player would cost to sign, as far as the source says.
 *
 * FM's CSV export writes "€0" (or leaves the cell blank) whenever it has no valuation for a player:
 * unscouted players, youth players and contracted players alike. That is not a free transfer, so it
 * reads as "unknown". Only a desktop scan can confirm a free agent (the player has no club).
 */
export type FeeStatus =
  | { kind: "range"; low: number; high: number }
  /** Confirmed free agent: no club in a desktop scan. */
  | { kind: "free" }
  /** The source gives no fee ("€0", blank, "N/A"). */
  | { kind: "unknown" }
  /** A value FM will not put a number on ("Not for Sale"). */
  | { kind: "notForSale" };

export function feeStatus(p: Pick<PlayerAttributes, "transferValueRange" | "freeAgent">): FeeStatus {
  if (p.freeAgent) return { kind: "free" };
  const v = parseTransferValue(p.transferValueRange);
  if (v.kind === "range") return v;
  if (v.kind === "unavailable" && p.transferValueRange?.trim().toUpperCase() !== "N/A") return { kind: "notForSale" };
  return { kind: "unknown" };
}

/** The one figure a fee counts for (the chosen point of a range, 0 for a free agent); null when there is none. */
export function feeAmount(f: FeeStatus, valuation: Valuation = "mid"): number | null {
  if (f.kind === "range") return valueEstimate(f, valuation);
  if (f.kind === "free") return 0;
  return null;
}

/**
 * Whether a fee fits under `max` (the range midpoint by default). Unknown fees only fit when the
 * caller asks for them explicitly; "Not for Sale" never fits a fee limit.
 */
export function feeWithin(f: FeeStatus, max: number, includeUnknown: boolean, valuation: Valuation = "mid"): boolean {
  if (f.kind === "unknown") return includeUnknown;
  const amount = feeAmount(f, valuation);
  return amount !== null && amount <= max;
}

/** Weekly wage, or null when the source has none. */
export function weeklyWage(p: Pick<PlayerAttributes, "wage">): number | null {
  return parseWeeklyWage(p.wage);
}
