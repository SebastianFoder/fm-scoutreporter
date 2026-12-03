"use client";

import { useTranslations } from "next-intl";
import { FlaskConical, Undo2 } from "lucide-react";
import type { PlayerWithGroups } from "@scoutreporter/core/players";
import { SLOT_LABEL } from "@scoutreporter/core/best-xi/formations";
import type { SlotSetting } from "@scoutreporter/core/best-xi/roles";
import type { SigningTrial } from "@scoutreporter/core/squad/trial";
import { feeStatus } from "@scoutreporter/core/scouting/fee";
import { PlayerLink } from "@scoutreporter/ui/components/PlayerPanel";
import { Button } from "@scoutreporter/ui/components/Button";
import { useFixed } from "@scoutreporter/ui/features/best-xi/PitchLineup";
import { FeeText } from "@scoutreporter/ui/features/scouting/FeeText";
import { Delta, PlayerChip, SpotBadge } from "./SquadBits";
import { Ltr, ltr } from "@scoutreporter/ui/components/Ltr";

/**
 * One hypothetical signing, side by side with the squad as it is: where they would start, who drops
 * out, which other slots move and what the elevens average before and after. Same formation, roles
 * and score basis as the rest of the page; the analysis below stays the real squad.
 */
export function SquadTrial({
  player,
  trial,
  slots,
  name,
  onUndo,
}: {
  player: PlayerWithGroups;
  trial: SigningTrial;
  slots: SlotSetting[];
  name: (id: string) => string;
  onUndo: () => void;
}) {
  const t = useTranslations("scouting.trial");
  const fixed = useFixed();
  const raw = player.raw;
  const avg = (v: number | null) => (v === null ? "–" : fixed(v, 2));
  const delta = (a: { before: number | null; after: number | null }) =>
    a.before !== null && a.after !== null ? <Delta value={a.after - a.before} warnAt={0.5} /> : null;

  const verdict =
    trial.startsAt !== null
      ? t("starts", { spot: slots[trial.startsAt].spot, position: ltr(SLOT_LABEL[slots[trial.startsAt].slot]) })
      : trial.coversAt !== null
        ? t("covers", { spot: slots[trial.coversAt].spot, position: ltr(SLOT_LABEL[slots[trial.coversAt].slot]) })
        : t("neither");

  return (
    <section aria-labelledby="squad-trial" className="panel border-series-1/50">
      <div className="flex flex-col gap-2 border-b border-line bg-series-1/6 px-4 py-3 md:flex-row md:items-start md:justify-between">
        <div className="min-w-0">
          <h2 id="squad-trial" className="section-title flex items-center gap-1.5">
            <FlaskConical className="h-4 w-4 text-series-1" aria-hidden />
            {t.rich("title", {
              name: raw.player,
              link: (chunks) => (
                <PlayerLink id={raw.uniqueId} className="hover:text-accent hover:underline">
                  {chunks}
                </PlayerLink>
              ),
            })}
          </h2>
          <p className="mt-0.5 text-sm">
            <span className="font-semibold">{verdict}</span>
          </p>
          <p className="mt-0.5 text-[13px] text-muted">
            <Ltr>{raw.position}</Ltr> · {t("age", { age: raw.age })} · {t("fee")} <FeeText fee={feeStatus(raw)} text={raw.transferValueRange} /> ·{" "}
            {t("wage")} {raw.wage ? <bdi>{raw.wage}</bdi> : <span className="italic">{t("unknown")}</span>}
          </p>
        </div>
        <Button color="alt" variant="outline" size="md" icon={<Undo2 className="h-4 w-4 rtl:-scale-x-100" aria-hidden />} onClick={onUndo}>
          {t("undo")}
        </Button>
      </div>

      <div className="grid gap-4 px-4 py-3 md:grid-cols-[16rem_minmax(0,1fr)]">
        <dl className="grid grid-cols-[auto_auto_auto_auto] items-baseline gap-x-3 gap-y-1 text-sm">
          <dt className="col-span-4 text-[12px] text-muted">{t("averages")}</dt>
          <dt className="text-muted">{t("firstXi")}</dt>
          <dd className="tabular-nums">{avg(trial.firstAverage.before)}</dd>
          <dd className="tabular-nums font-semibold"><span className="inline-block rtl:-scale-x-100">→</span> {avg(trial.firstAverage.after)}</dd>
          <dd>{delta(trial.firstAverage)}</dd>
          <dt className="text-muted">{t("secondXi")}</dt>
          <dd className="tabular-nums">{avg(trial.secondAverage.before)}</dd>
          <dd className="tabular-nums font-semibold"><span className="inline-block rtl:-scale-x-100">→</span> {avg(trial.secondAverage.after)}</dd>
          <dd>{delta(trial.secondAverage)}</dd>
        </dl>

        <div className="min-w-0">
          {trial.firstXi.length === 0 && trial.secondXi.length === 0 ? (
            <p className="text-sm text-muted">{t("noChange")}</p>
          ) : (
            <table className="data-table">
              <thead>
                <tr>
                  <th className="px-2 py-1.5 text-start">{t("columns.eleven")}</th>
                  <th className="px-2 py-1.5 text-start">{t("columns.pos")}</th>
                  <th className="px-2 py-1.5 text-start">{t("columns.before")}</th>
                  <th className="px-2 py-1.5 text-start">{t("columns.after")}</th>
                </tr>
              </thead>
              <tbody>
                {[...trial.firstXi.map((c) => ({ c, xi: 1 })), ...trial.secondXi.map((c) => ({ c, xi: 2 }))].map(({ c, xi }) => (
                  <tr key={`${xi}-${c.index}`}>
                    <td className="px-2 py-1.5 text-[13px] text-muted">{xi === 1 ? t("firstXi") : t("secondXi")}</td>
                    <td className="px-2 py-1.5">
                      <SpotBadge spot={slots[c.index].spot} />
                    </td>
                    <td className="px-2 py-1.5">
                      {c.before ? <PlayerChip name={name(c.before.id)} score={c.before.score} muted /> : <span className="text-muted">{t("empty")}</span>}
                    </td>
                    <td className="px-2 py-1.5">
                      {c.after ? (
                        <PlayerChip name={name(c.after.id)} score={c.after.score}>
                          {c.after.id === raw.uniqueId && (
                            <span className="rounded bg-series-1/15 px-1 text-[11px] font-semibold uppercase">{t("signing")}</span>
                          )}
                        </PlayerChip>
                      ) : (
                        <span className="text-muted">{t("empty")}</span>
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
          {trial.dropped.length > 0 && (
            <p className="mt-2 text-[13px]">{t("dropped", { names: trial.dropped.map(name).join(", ") })}</p>
          )}
        </div>
      </div>
      <p className="border-t border-line px-4 py-2 text-[12px] text-muted">{t("footnote")}</p>
    </section>
  );
}
