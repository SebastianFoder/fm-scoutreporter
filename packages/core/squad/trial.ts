import type { Pick, SquadAnalysis } from "./analysis";

/**
 * One hypothetical signing: the squad analysed as it is and again with one extra player, both with
 * the same formation, roles and score basis. This summarises what changes.
 */
export interface SlotChange {
  index: number;
  before: Pick | null;
  after: Pick | null;
}

export interface SigningTrial {
  /** Slot the signing starts at in the new first eleven, or null when they would not start. */
  startsAt: number | null;
  /** Slot the signing backs up in the new second eleven, when they do not start. */
  coversAt: number | null;
  /** First eleven slots whose starter changes (the signing's slot and any reshuffle). */
  firstXi: SlotChange[];
  /** Second eleven slots whose player changes. */
  secondXi: SlotChange[];
  /** Starters before who are no longer in the first eleven. */
  dropped: string[];
  firstAverage: { before: number | null; after: number | null };
  secondAverage: { before: number | null; after: number | null };
}

function changes(before: (Pick | null)[], after: (Pick | null)[]): SlotChange[] {
  return before.flatMap((b, i) => (b?.id === after[i]?.id ? [] : [{ index: i, before: b, after: after[i] }]));
}

export function compareTrial(before: SquadAnalysis, after: SquadAnalysis, signingId: string): SigningTrial {
  const firstBefore = before.slots.map((s) => s.starter);
  const firstAfter = after.slots.map((s) => s.starter);
  const secondBefore = before.slots.map((s) => s.backup);
  const secondAfter = after.slots.map((s) => s.backup);
  const startsAt = firstAfter.findIndex((p) => p?.id === signingId);
  const coversAt = secondAfter.findIndex((p) => p?.id === signingId);
  const afterIds = new Set(firstAfter.filter((p): p is Pick => p !== null).map((p) => p.id));
  return {
    startsAt: startsAt >= 0 ? startsAt : null,
    coversAt: startsAt < 0 && coversAt >= 0 ? coversAt : null,
    firstXi: changes(firstBefore, firstAfter),
    secondXi: changes(secondBefore, secondAfter),
    dropped: firstBefore.filter((p): p is Pick => p !== null && !afterIds.has(p.id)).map((p) => p.id),
    firstAverage: { before: before.firstXi.average, after: after.firstXi.average },
    secondAverage: { before: before.secondXi.average, after: after.secondXi.average },
  };
}
