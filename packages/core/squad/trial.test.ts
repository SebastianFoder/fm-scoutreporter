import test from "node:test";
import assert from "node:assert/strict";
import { analyseSquad, type SquadSlotInput } from "./analysis";
import { compareTrial } from "./trial";

const c = (id: string, score: number) => ({ id, score, potential: null });

// A tiny 3-slot "formation": DR, DC, DC.
function squad(extra: { dr?: number; dc?: number } = {}): SquadSlotInput[] {
  const dr = [c("rb1", 12), c("rb2", 10), c("cb3", 9)];
  const dc = [c("cb1", 14), c("cb2", 13), c("cb3", 11), c("cb4", 10)];
  if (extra.dr !== undefined) dr.push(c("new", extra.dr));
  if (extra.dc !== undefined) dc.push(c("new", extra.dc));
  return [
    { key: "DR|r", candidates: dr },
    { key: "DC|c", candidates: dc },
    { key: "DC|c", candidates: dc },
  ];
}
const players = ["rb1", "rb2", "cb1", "cb2", "cb3", "cb4", "new"].map((id) => ({ id, age: 25 }));

test("a signing who starts: their slot changes, the old starter drops to the second eleven", () => {
  const before = analyseSquad({ slots: squad(), players });
  const after = analyseSquad({ slots: squad({ dr: 15 }), players });
  const trial = compareTrial(before, after, "new");
  assert.equal(trial.startsAt, 0);
  assert.equal(trial.coversAt, null);
  assert.deepEqual(trial.firstXi.map((x) => [x.index, x.before?.id, x.after?.id]), [[0, "rb1", "new"]]);
  assert.deepEqual(trial.dropped, ["rb1"]);
  assert.ok(trial.firstAverage.after! > trial.firstAverage.before!);
  assert.equal(trial.secondXi.find((x) => x.index === 0)?.after?.id, "rb1", "the old starter becomes the backup");
});

test("a signing who does not start can still be cover, or change nothing", () => {
  const before = analyseSquad({ slots: squad(), players });
  const backup = compareTrial(before, analyseSquad({ slots: squad({ dr: 11 }), players }), "new");
  assert.equal(backup.startsAt, null);
  assert.equal(backup.coversAt, 0);
  assert.equal(backup.firstXi.length, 0);

  const none = compareTrial(before, analyseSquad({ slots: squad({ dr: 1 }), players }), "new");
  assert.equal(none.startsAt, null);
  assert.equal(none.coversAt, null);
  assert.equal(none.firstXi.length + none.secondXi.length, 0);
});
