"use client";

import { useCallback, useEffect, useMemo, useState } from "react";
import { RotateCcw } from "lucide-react";
import { useTranslations } from "next-intl";
import { usePlayersData, type PlayerWithGroups } from "@scoutreporter/ui/components/PlayersDataProvider";
import { useSquadData } from "@scoutreporter/ui/components/SquadDataProvider";
import { ImportPanel, NoImport, STORAGE_FULL_MESSAGE } from "@scoutreporter/ui/components/ImportPanel";
import { PageHeader } from "@scoutreporter/ui/components/PageHeader";
import { Button } from "@scoutreporter/ui/components/Button";
import { Notice } from "@scoutreporter/ui/components/Notice";
import { useWeightProfiles } from "@scoutreporter/ui/components/WeightConfig";
import { weightedAverage } from "@scoutreporter/core/fm27/benchmarks";
import { parsePositionSlots } from "@scoutreporter/core/position-slots";
import { DEFAULT_FORMATION, SLOT_LABEL } from "@scoutreporter/core/best-xi/formations";
import { parseSlotSettings, resolveRole, settingsFor, type Role, type SlotSetting } from "@scoutreporter/core/best-xi/roles";
import { VIEW_SQUAD, VIEW_SQUAD_HIDDEN } from "@scoutreporter/core/view-files";
import { analyseSquad, findUpgrades, type SquadSlotInput, type Unavailable } from "@scoutreporter/core/squad/analysis";
import { compareTrial } from "@scoutreporter/core/squad/trial";
import { isInjured, isOnLoan, isPickedToStart } from "@scoutreporter/core/squad/squad-fields";
import type { AttributeKey } from "@scoutreporter/core/types/weights";
import { FormationEditor } from "@scoutreporter/ui/features/best-xi/FormationEditor";
import { ScoreBasisToggle } from "@scoutreporter/ui/features/best-xi/ScoreBasisToggle";
import { SquadOverview } from "./SquadOverview";
import { DepthChart } from "./DepthChart";
import { SquadRest } from "./SquadRest";
import { SquadUpgrades } from "./SquadUpgrades";
import { SquadTrial } from "./SquadTrial";
import { ltr } from "@scoutreporter/ui/components/Ltr";

const STORAGE_KEY = "squadAnalysisSettings";

type Basis = "current" | "potential";
type Settings = {
  slots: SlotSetting[];
  basis: Basis;
  /** Count players out on loan at other clubs. */
  includeLoans: boolean;
  /** Leave injured players out of the elevens. */
  excludeInjured: boolean;
};

const DEFAULTS: Settings = {
  slots: settingsFor(DEFAULT_FORMATION.spots),
  basis: "current",
  includeLoans: false,
  excludeInjured: false,
};

function loadSettings(): Settings {
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY);
    if (!raw) return DEFAULTS;
    const s = JSON.parse(raw) as Partial<Settings>;
    return {
      slots: parseSlotSettings(s.slots) ?? DEFAULTS.slots,
      basis: s.basis === "potential" ? "potential" : "current",
      includeLoans: s.includeLoans === true,
      excludeInjured: s.excludeInjured === true,
    };
  } catch {
    return DEFAULTS;
  }
}

/** Score every player who can play each slot on that slot's role, now and at full potential. */
function scoreSlots(players: PlayerWithGroups[], slots: SlotSetting[], roles: Role[], basis: Basis): SquadSlotInput[] {
  const eligible = players.map((p) => ({ p, at: new Set(parsePositionSlots(p.raw.position)) }));
  const cache = new Map<string, SquadSlotInput["candidates"]>();
  return slots.map((s, i) => {
    const role = roles[i];
    const key = `${s.slot}|${role.id}`;
    let candidates = cache.get(key);
    if (!candidates) {
      candidates = eligible
        .filter((e) => e.at.has(s.slot))
        .map(({ p }) => {
          const now = weightedAverage((k: AttributeKey) => p.raw[k], role.weights, role.emphasis);
          const pa = p.potential?.attributes;
          const potential = pa ? weightedAverage((k: AttributeKey) => pa[k], role.weights, role.emphasis) : null;
          const score = basis === "potential" && potential !== null ? potential : now;
          return { id: p.raw.uniqueId, score, potential };
        });
      cache.set(key, candidates);
    }
    return { key, candidates };
  });
}

export default function SquadClient() {
  const squad = useSquadData();
  const scouting = usePlayersData();
  const profiles = useWeightProfiles();
  const { players, caModels, fields, columns } = squad.state;
  const t = useTranslations("squad");

  const [settings, setSettings] = useState<Settings>(DEFAULTS);
  const [hydrated, setHydrated] = useState(false);

  /* eslint-disable react-hooks/set-state-in-effect -- post-SSR localStorage hydration */
  useEffect(() => {
    setSettings(loadSettings());
    setHydrated(true);
  }, []);
  /* eslint-enable react-hooks/set-state-in-effect */

  useEffect(() => {
    if (!hydrated) return;
    try {
      window.localStorage.setItem(STORAGE_KEY, JSON.stringify(settings));
    } catch {
      // storage full or blocked: settings last for this visit only
    }
  }, [settings, hydrated]);

  const update = (patch: Partial<Settings>) => setSettings((s) => ({ ...s, ...patch }));
  const basis: Basis = settings.basis === "potential" && caModels ? "potential" : "current";
  const roles = useMemo(() => settings.slots.map((s) => resolveRole(s, profiles)), [settings.slots, profiles]);
  const byId = useMemo(() => new Map(players.map((p) => [p.raw.uniqueId, p])), [players]);

  const loanedOut = squad.state.source?.loanedOut;
  const loanIds = useMemo(
    () => new Set(loanedOut ?? [...fields].filter(([, f]) => isOnLoan(f)).map(([id]) => id)),
    [fields, loanedOut],
  );
  const canCountLoans = columns?.playingTime || loanIds.size > 0;
  const injuredCount = useMemo(() => [...fields.values()].filter(isInjured).length, [fields]);

  /** The squad analysis for a set of players (the squad, or the squad plus one trial signing). */
  const analyse = useCallback((squadPlayers: PlayerWithGroups[]) => {
    const unavailable = new Map<string, Unavailable>();
    if (!settings.includeLoans) {
      for (const id of loanIds) unavailable.set(id, "loan");
    }
    if (settings.excludeInjured) {
      for (const [id, f] of fields) {
        if (!unavailable.has(id) && isInjured(f)) unavailable.set(id, "injured");
      }
    }
    return analyseSquad({
      slots: scoreSlots(squadPlayers, settings.slots, roles, basis),
      players: squadPlayers.map((p) => {
        const f = fields.get(p.raw.uniqueId);
        return {
          id: p.raw.uniqueId,
          age: p.raw.age,
          stars:
            f?.abilityStars != null && f.potentialStars != null
              ? { ability: f.abilityStars, potential: f.potentialStars }
              : null,
          playingTime: f?.playingTime ?? null,
          pickedToStart: columns?.picked ? isPickedToStart(f) : undefined,
          pickedAt: isPickedToStart(f) ? (parsePositionSlots(f!.picked!)[0] ?? null) : null,
        };
      }),
      goalkeeperSlots: settings.slots.flatMap((s, i) => (s.slot === "GK" ? [i] : [])),
      slotPositions: settings.slots.map((s) => s.slot),
      potentialBasis: basis === "potential",
      unavailable,
    });
  }, [fields, columns, loanIds, settings.slots, settings.includeLoans, settings.excludeInjured, roles, basis]);

  const analysis = useMemo(() => (players.length === 0 ? null : analyse(players)), [players, analyse]);

  // Scouting targets: the player import, minus anyone already in the squad.
  const scoutPool = useMemo(
    () => scouting.state.players.filter((p) => !byId.has(p.raw.uniqueId)),
    [scouting.state.players, byId],
  );
  const scoutById = useMemo(() => new Map(scoutPool.map((p) => [p.raw.uniqueId, p])), [scoutPool]);
  const upgrades = useMemo(() => {
    if (!analysis || scoutPool.length === 0) return null;
    return findUpgrades(analysis, scoreSlots(scoutPool, settings.slots, roles, basis));
  }, [analysis, scoutPool, settings.slots, roles, basis]);

  // One hypothetical signing from the scouting import (Try in squad, or /squad?trial=<id> from Players).
  const [trialId, setTrialId] = useState<string | null>(null);
  /* eslint-disable react-hooks/set-state-in-effect -- read the link's trial once, after SSR */
  useEffect(() => {
    const id = new URLSearchParams(window.location.search).get("trial");
    if (id) setTrialId(id);
  }, []);
  /* eslint-enable react-hooks/set-state-in-effect */
  const trialPlayer = trialId ? (scoutById.get(trialId) ?? null) : null;
  const trial = useMemo(() => {
    if (!analysis || !trialPlayer) return null;
    const after = analyse([...players, trialPlayer]);
    return compareTrial(analysis, after, trialPlayer.raw.uniqueId);
  }, [analysis, trialPlayer, analyse, players]);
  const setTrial = (id: string | null) => {
    setTrialId(id);
    const url = new URL(window.location.href);
    if (id) url.searchParams.set("trial", id);
    else url.searchParams.delete("trial");
    window.history.replaceState(window.history.state, "", url);
    if (id) document.getElementById("squad-trial-anchor")?.scrollIntoView({ behavior: "smooth", block: "start" });
  };

  const name = (id: string) => byId.get(id)?.raw.player ?? scoutById.get(id)?.raw.player ?? t("unknownPlayer");
  const age = (id: string) => byId.get(id)?.raw.age ?? 0;

  const scoutingCount = scouting.state.players.length;

  return (
    <div className="text-ink">
      <main className="mx-auto flex max-w-7xl flex-col gap-5 px-5 py-6 md:py-8">
        <PageHeader title={t("title")}>{t("intro")}</PageHeader>

        <ImportPanel
          title={players.length > 0 ? t("import.titleCount", { count: players.length }) : t("import.title")}
          description={
            <>
              {t.rich("import.description", {
                squad: (chunks) => (
                  <a href={VIEW_SQUAD.href} className="link">
                    {chunks}
                  </a>
                ),
                hidden: (chunks) => (
                  <a href={VIEW_SQUAD_HIDDEN.href} className="link">
                    {chunks}
                  </a>
                ),
              })}
              {columns && !Object.values(columns).some(Boolean) && ` ${t("import.noColumns")}`}
            </>
          }
          testFixture="squad-hidden"
          onLoad={async (text) => {
            const res = await squad.importCsv(text);
            if (!res.ok) return res.error;
            return res.persisted ? null : STORAGE_FULL_MESSAGE;
          }}
          onClear={squad.clear}
        />

        {players.length === 0 && (
          <NoImport desktop={t("noImport.desktop")}>
            <p>{t("noImport.web")}</p>
            {scoutingCount > 0 && scouting.state.csvText && (
              <p className="mt-2">
                {t("noImport.usePlayerImportPrompt")}{" "}
                <button
                  type="button"
                  className="link"
                  onClick={() => void squad.importCsv(scouting.state.csvText!)}
                >
                  {t("noImport.usePlayerImport", { count: scoutingCount })}
                </button>
              </p>
            )}
          </NoImport>
        )}

        {analysis && (
          <div className="grid items-start gap-5 lg:grid-cols-[20rem_minmax(0,1fr)]">
            <section aria-labelledby="squad-setup" className="panel">
              <div className="flex items-center justify-between border-b border-line px-4 py-3">
                <h2 id="squad-setup" className="section-title">
                  {t("setup.title")}
                </h2>
                <Button
                  color="alt"
                  variant="ghost"
                  size="sm"
                  icon={<RotateCcw className="h-3.5 w-3.5" aria-hidden />}
                  onClick={() => setSettings(DEFAULTS)}
                >
                  {t("setup.reset")}
                </Button>
              </div>
              <div className="px-4 py-3.5">
                <ScoreBasisToggle
                  value={basis}
                  onChange={(b) => update({ basis: b })}
                  potentialAvailable={Boolean(caModels)}
                  hiddenViewName="Squad Hidden Attributes"
                />
                {(canCountLoans || columns?.injury) && (
                  <fieldset className="mt-3.5 flex flex-col gap-2">
                    <legend className="mb-1 text-[13px] text-muted">{t("setup.availability")}</legend>
                    {canCountLoans && (
                      <Checkbox
                        checked={settings.includeLoans}
                        onChange={(includeLoans) => update({ includeLoans })}
                        label={t("setup.includeLoans")}
                        hint={t("setup.loanHint", { count: loanIds.size })}
                      />
                    )}
                    {columns?.injury && (
                      <Checkbox
                        checked={settings.excludeInjured}
                        onChange={(excludeInjured) => update({ excludeInjured })}
                        label={t("setup.excludeInjured")}
                        hint={t("setup.injuredHint", { count: injuredCount })}
                      />
                    )}
                  </fieldset>
                )}
              </div>
              <div className="border-t border-line px-4 py-3.5">
                <FormationEditor
                  slots={settings.slots}
                  onChange={(slots) => update({ slots })}
                  profiles={profiles}
                />
              </div>
            </section>

            <div id="squad-trial-anchor" className="flex min-w-0 scroll-mt-20 flex-col gap-4">
              {analysis.firstXi.filled < settings.slots.length && (
                <Notice title={t("cannotFill.title")}>
                  {t("cannotFill.body", {
                    positions: [
                      ...new Set(analysis.slots.flatMap((r, i) => (r.starter ? [] : [ltr(SLOT_LABEL[settings.slots[i].slot])]))),
                    ].join(", "),
                  })}
                </Notice>
              )}

              {trialPlayer && trial && (
                <SquadTrial player={trialPlayer} trial={trial} slots={settings.slots} name={name} onUndo={() => setTrial(null)} />
              )}
              {trialId && !trialPlayer && (
                <Notice title={t("trialMissing.title")}>{t("trialMissing.body")}</Notice>
              )}

              <SquadOverview
                analysis={analysis}
                slots={settings.slots}
                name={name}
                age={age}
                fields={fields}
                potentialBasis={basis === "potential"}
                squadSize={players.length}
                averageAge={players.reduce((s, p) => s + p.raw.age, 0) / players.length}
                unavailableCount={analysis.rest.filter((m) => m.status === "loan" || m.status === "injured").length}
              />

              <DepthChart
                analysis={analysis}
                slots={settings.slots}
                roles={roles}
                name={name}
                age={age}
                fields={fields}
                potentialBasis={basis === "potential"}
              />

              <SquadRest
                analysis={analysis}
                slots={settings.slots}
                byId={byId}
                fields={fields}
                columns={columns}
                showPotential={Boolean(caModels) && basis === "current"}
              />

              <SquadUpgrades
                upgrades={upgrades}
                slots={settings.slots}
                roles={roles}
                name={name}
                scoutById={scoutById}
                scoutingCount={scoutingCount}
                onTry={(id) => setTrial(trialId === id ? null : id)}
                trialId={trialId}
              />

              <p className="max-w-3xl text-[13px] leading-relaxed text-muted">
                {t("footnote")}
              </p>
            </div>
          </div>
        )}
      </main>
    </div>
  );
}

function Checkbox({
  checked,
  onChange,
  label,
  hint,
}: {
  checked: boolean;
  onChange: (checked: boolean) => void;
  label: string;
  hint: string;
}) {
  return (
    <label className="flex items-start gap-2 text-sm">
      <input
        type="checkbox"
        checked={checked}
        onChange={(e) => onChange(e.target.checked)}
        className="mt-0.5 h-4 w-4 accent-[oklch(var(--primary))]"
      />
      <span>
        {label}
        <span className="block text-[12px] text-muted">{hint}</span>
      </span>
    </label>
  );
}
