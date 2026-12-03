import { Link } from "../../i18n/navigation";
import { useTranslations } from "next-intl";
import { FlaskConical, GitCompareArrows, Search } from "lucide-react";
import { PlayerLink } from "@scoutreporter/ui/components/PlayerPanel";
import { GradeStamp } from "@scoutreporter/ui/components/GradeStamp";
import type { PlayerWithGroups } from "@scoutreporter/ui/components/PlayersDataProvider";
import { SLOT_LABEL } from "@scoutreporter/core/best-xi/formations";
import type { Role, SlotSetting } from "@scoutreporter/core/best-xi/roles";
import type { Upgrade } from "@scoutreporter/core/squad/analysis";
import { feeStatus } from "@scoutreporter/core/scouting/fee";
import { useFixed } from "@scoutreporter/ui/features/best-xi/PitchLineup";
import { FeeText } from "@scoutreporter/ui/features/scouting/FeeText";
import { Delta, PlayerChip } from "./SquadBits";
import { Ltr } from "@scoutreporter/ui/components/Ltr";

/** Players search for a squad slot: its natural position, its role, and the starter as the reference. */
export function targetSearchHref(setting: SlotSetting, role: Role, starterId: string | null): string {
  const p = new URLSearchParams({ pos: setting.slot, slot: setting.slot, role: role.id });
  if (starterId) p.set("ref", starterId);
  return `/players?${p.toString()}`;
}

function compareHref(setting: SlotSetting, role: Role, starterId: string, candidateId: string): string {
  const p = new URLSearchParams({ ids: `${starterId},${candidateId}`, slot: setting.slot, role: role.id, ref: starterId });
  return `/players/compare?${p.toString()}`;
}

/** Scouted players (the player import) who would beat the weakest starter at each position. */
export function SquadUpgrades({
  upgrades,
  slots,
  roles,
  name,
  scoutById,
  scoutingCount,
  onTry,
  trialId,
}: {
  upgrades: Upgrade[] | null;
  slots: SlotSetting[];
  roles: Role[];
  name: (id: string) => string;
  scoutById: Map<string, PlayerWithGroups>;
  scoutingCount: number;
  /** Try a scouted player in the squad (one hypothetical signing). */
  onTry: (id: string) => void;
  trialId: string | null;
}) {
  const t = useTranslations("squad");
  const tScout = useTranslations("scouting.squad");
  const fixed = useFixed();

  return (
    <section aria-labelledby="squad-upgrades" className="panel">
      <div className="border-b border-line px-4 py-3">
        <h2 id="squad-upgrades" className="section-title">
          {t("upgrades.title")}
        </h2>
        <p className="mt-0.5 text-sm text-muted">
          {upgrades
            ? t("upgrades.intro")
            : scoutingCount > 0
              ? t("upgrades.allInSquad")
              : t("upgrades.teaser")}
        </p>
      </div>
      {!upgrades ? (
        scoutingCount === 0 && (
          <p className="px-4 py-4 text-sm text-muted">
            {t.rich("upgrades.importHint", {
              link: (chunks) => (
                <Link href="/players" className="link">
                  {chunks}
                </Link>
              ),
            })}
          </p>
        )
      ) : (
        <div className="overflow-x-auto">
          <table className="data-table">
            <thead>
              <tr>
                <th className="px-3 py-2 text-start">{t("upgrades.columns.pos")}</th>
                <th className="px-3 py-2 text-start">{t("upgrades.columns.starter")}</th>
                <th className="px-3 py-2 text-start">{t("upgrades.columns.best")}</th>
              </tr>
            </thead>
            <tbody>
              {upgrades.map((u) => {
                const i = u.indices[0];
                const setting = slots[i];
                const role = roles[i];
                return (
                  <tr key={u.key}>
                    <td className="whitespace-nowrap px-3 py-2 align-top text-sm font-semibold">
                      <Ltr>{SLOT_LABEL[setting.slot]}</Ltr>
                      {u.indices.length > 1 && <span className="font-normal text-muted"> {t("upgrades.times", { count: u.indices.length })}</span>}
                      <Link
                        href={targetSearchHref(setting, role, u.starter?.id ?? null)}
                        className="mt-1 flex items-center gap-1 text-[12px] font-normal text-accent hover:underline"
                      >
                        <Search className="h-3 w-3" aria-hidden />
                        {tScout("findTargets")}
                      </Link>
                    </td>
                    <td className="px-3 py-2 align-top">
                      {u.starter ? (
                        <PlayerChip name={name(u.starter.id)} score={u.starter.score} />
                      ) : (
                        <span className="text-[13px] font-semibold text-red">{t("nobody")}</span>
                      )}
                    </td>
                    <td className="px-3 py-2 align-top">
                      {u.candidates.length === 0 ? (
                        <span className="text-[13px] text-muted">{tScout("noneScouted")}</span>
                      ) : (
                        <ul className="flex flex-col gap-1.5">
                          {u.candidates.map((c) => {
                            const raw = scoutById.get(c.id)?.raw;
                            return (
                              <li key={c.id} className="flex flex-wrap items-center gap-x-2 gap-y-0.5 text-sm">
                                <GradeStamp score={c.score} label={raw?.player} />
                                <PlayerLink id={c.id} className="font-semibold hover:text-accent hover:underline">
                                  {raw?.player}
                                </PlayerLink>
                                {raw && <span className="text-[12px] text-muted">{t("ageShort", { age: raw.age })}</span>}
                                <span className="tabular-nums text-muted">{fixed(c.score)}</span>
                                {u.starter && <Delta value={c.score - u.starter.score} />}
                                {raw && (
                                  <span className="text-[13px]">
                                    <FeeText fee={feeStatus(raw)} text={raw.transferValueRange} />
                                  </span>
                                )}
                                <span className="ms-auto inline-flex gap-1">
                                  {u.starter && (
                                    <Link
                                      href={compareHref(setting, role, u.starter.id, c.id)}
                                      className="btn h-7 gap-1 border border-line bg-surface px-2 text-[12px] font-normal hover:bg-paper"
                                    >
                                      <GitCompareArrows className="h-3.5 w-3.5" aria-hidden />
                                      {tScout("compare")}
                                    </Link>
                                  )}
                                  <button
                                    type="button"
                                    onClick={() => onTry(c.id)}
                                    aria-pressed={trialId === c.id}
                                    className={`btn h-7 gap-1 border px-2 text-[12px] font-normal ${
                                      trialId === c.id ? "border-series-1/60 bg-series-1/12" : "border-line bg-surface hover:bg-paper"
                                    }`}
                                  >
                                    <FlaskConical className="h-3.5 w-3.5" aria-hidden />
                                    {tScout("tryInSquad")}
                                  </button>
                                </span>
                              </li>
                            );
                          })}
                        </ul>
                      )}
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      )}
    </section>
  );
}
