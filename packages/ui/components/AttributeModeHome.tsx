"use client";

import { Suspense, useMemo, useState } from "react";
import { useSearchParams } from "next/navigation";
import { Link, usePathname, useRouter } from "../i18n/navigation";
import { useTranslations } from "next-intl";
import { ArrowLeft, ArrowRight, Columns3, GitCompareArrows, SlidersHorizontal, Target } from "lucide-react";
import PlayersListClient from "@scoutreporter/ui/features/attribute/players/PlayerListClient";
import { computeWeightedAverage } from "@scoutreporter/core/scoring";
import { SLOT_LABEL } from "@scoutreporter/core/best-xi/formations";
import { Button } from "./Button";
import { usePlayersData } from "./PlayersDataProvider";
import { useSquadData } from "./SquadDataProvider";
import { useStoredToggle } from "./useStoredToggle";
import { useSettings } from "./Settings";
import { CsvImportPanel } from "./CsvImportPanel";
import { PageHeader } from "./PageHeader";
import { NoImport } from "./ImportPanel";
import { useFormatNumber } from "../i18n/hooks";
import { SourceBar, useScopeNote } from "../features/scouting/SourceBar";
import { ShortlistPanel, useShortlistActions } from "../features/scouting/Shortlists";
import { Chip } from "../features/scouting/CriteriaBar";
import { CONTEXT_PARAMS, useListScoring, useMoney, useSearchContext } from "../features/scouting/context";
import { useDataset } from "../features/scouting/store";
import { ltr } from "@scoutreporter/ui/components/Ltr";

export default function AttributeModeHome() {
  const { state } = usePlayersData();
  const [importOpen, setImportOpen] = useState(false);
  const t = useTranslations("players");
  const tScout = useTranslations("scouting");
  const tFm = useTranslations("fm");
  const loaded = state.players.length > 0;

  return (
    <div className="text-ink">
      <main className="mx-auto flex max-w-7xl flex-col gap-4 px-5 py-6 md:py-8">
        <PageHeader
          title={tFm("terms.players")}
          aside={
            <Link href="/players/best-xi" className="btn h-9 border border-line bg-surface px-3 text-sm hover:bg-paper">
              {tFm("terms.bestXi")} <ArrowRight className="h-4 w-4 rtl:-scale-x-100" aria-hidden />
            </Link>
          }
        >
          {t("home.intro")}
        </PageHeader>

        {loaded && <SourceBar importOpen={importOpen} onChangeSource={() => setImportOpen((o) => !o)} />}

        {(!loaded || importOpen) && (
          <CsvImportPanel
            testFixture="attribute-fm27-hidden"
            extraSamples={[{ fixture: "attribute", label: tScout("source.outfieldSample") }]}
            onImported={() => setImportOpen(false)}
          />
        )}

        {loaded && (
          <Suspense fallback={<div className="px-4 py-6 text-sm text-muted">{t("list.loading")}</div>}>
            <PlayersWorkspace />
          </Suspense>
        )}

        {!loaded && (
          <NoImport
            desktop={t.rich("home.emptyDesktop", {
              kbd: (chunks) => (
                <kbd className="rounded border border-line bg-surface px-1.5 text-[12px] font-semibold text-ink">{chunks}</kbd>
              ),
            })}
          >
            {t("home.empty")}
          </NoImport>
        )}
      </main>
    </div>
  );
}

/** The search: scoring basis, squad-slot context, criteria, results and shortlists. Reads the URL. */
function PlayersWorkspace() {
  const { state } = usePlayersData();
  const sp = useSearchParams();
  const router = useRouter();
  const pathname = usePathname();
  const t = useTranslations("players");
  const tScout = useTranslations("scouting");
  const n = useFormatNumber();
  const { openSettings } = useSettings();
  const dataset = useDataset();
  const scopeNote = useScopeNote();

  // Your own players are the ones in your squad import (your club from a scan, or your squad CSV),
  // plus, from a scan, the players your club has out on loan (the scan's squad import leaves them out).
  const { state: squadState } = useSquadData();
  const loanedOut = state.source?.loanedOut;
  const mineIds = useMemo(
    () => new Set([...squadState.players.map((p) => p.raw.uniqueId), ...(loanedOut ?? [])]),
    [squadState.players, loanedOut],
  );
  const mine = useMemo(() => state.players.filter((p) => mineIds.has(p.raw.uniqueId)).length, [state.players, mineIds]);
  const [showMine, setShowMine] = useStoredToggle("playersShowMyClub", true);
  const canHideMine = mine > 0 && !state.source?.clubOnly;
  const players = useMemo(
    () => (showMine || !canHideMine ? state.players : state.players.filter((p) => !mineIds.has(p.raw.uniqueId))),
    [state.players, showMine, canHideMine, mineIds],
  );
  const [selectedIds, setSelectedIds] = useState<string[]>([]);

  const ctx = useSearchContext(sp);
  const scoring = useListScoring(ctx);
  const { money, currency } = useMoney(state.players);
  const incumbent = useMemo(
    () =>
      ctx.incumbent
        ? { id: ctx.incumbent.raw.uniqueId, name: ctx.incumbent.raw.player, avg: computeWeightedAverage(ctx.incumbent, scoring.weights, scoring.emphasis) }
        : null,
    [ctx.incumbent, scoring.weights, scoring.emphasis],
  );
  const slotLabel = ctx.slot ? SLOT_LABEL[ctx.slot] : null;
  const shortlist = useShortlistActions();
  const defaultListName = slotLabel ? tScout("shortlist.slotTargets", { slot: slotLabel }) : tScout("shortlist.defaultName");

  const contextParams = useMemo(() => {
    const p = new URLSearchParams();
    for (const k of CONTEXT_PARAMS) {
      const v = sp.get(k);
      if (v) p.set(k, v);
    }
    return p;
  }, [sp]);

  const clearContext = () => {
    const p = new URLSearchParams(sp.toString());
    for (const k of CONTEXT_PARAMS) p.delete(k);
    p.delete("page");
    const qs = p.toString();
    router.replace(qs ? `${pathname}?${qs}` : pathname, { scroll: false });
  };

  const compareHref = (ids: string[]) => {
    const p = new URLSearchParams(contextParams);
    p.set("ids", ids.join(","));
    return `/players/compare?${p.toString()}`;
  };

  return (
    <>
      {(ctx.slot || ctx.role || ctx.refId) && (
        <section aria-label={tScout("context.label")} className="panel border-series-1/50 bg-series-1/6 px-4 py-3 text-sm">
          <div className="flex flex-col gap-2 md:flex-row md:items-center md:justify-between">
            <p className="flex flex-wrap items-center gap-x-2 gap-y-1">
              <Target className="h-4 w-4 text-series-1" aria-hidden />
              <span className="font-semibold">
                {slotLabel ? tScout("context.findingFor", { slot: ltr(slotLabel) }) : tScout("context.finding")}
              </span>
              <span className="text-muted">·</span>
              <span>{tScout("context.scoredAs", { role: scoring.name })}</span>
              {ctx.refId && (
                <>
                  <span className="text-muted">·</span>
                  {incumbent ? (
                    <span>
                      {tScout.rich("context.starter", {
                        name: incumbent.name,
                        score: n(incumbent.avg, { minimumFractionDigits: 1, maximumFractionDigits: 1 }),
                        b: (c) => <span className="font-semibold">{c}</span>,
                      })}
                    </span>
                  ) : (
                    <span className="text-muted">{tScout("context.starterMissing")}</span>
                  )}
                </>
              )}
            </p>
            <div className="flex shrink-0 flex-wrap gap-2">
              <Link href="/squad" className="btn h-8 gap-1 border border-line bg-surface px-3 text-[13px] hover:bg-paper">
                <ArrowLeft className="h-3.5 w-3.5 rtl:-scale-x-100" aria-hidden /> {tScout("context.backToSquad")}
              </Link>
            </div>
          </div>
        </section>
      )}

      <section aria-label={tScout("list.label")} className="panel">
        {/* The basis text takes the leftover width and wraps inside itself, so a long role name never
            pushes the "Show my players" toggle or the buttons onto extra rows. */}
        <div className="flex flex-col gap-3 border-b border-line px-4 py-3 lg:flex-row lg:items-center lg:gap-5">
          <p className="min-w-0 text-sm lg:flex-1">
            {tScout.rich("list.basis", {
              profile: scoring.name,
              b: (chunks) => <span className="font-semibold">{chunks}</span>,
              link: (chunks) =>
                scoring.fromSearch ? (
                  <>{chunks}</>
                ) : (
                  <button type="button" onClick={() => openSettings("weights")} className="link">
                    {chunks}
                  </button>
                ),
            })}
            {selectedIds.length > 0 && (
              <>
                {" "}
                · <span className="font-semibold text-ink">{t("selectedCount", { count: selectedIds.length })}</span>
              </>
            )}
            <span className="mt-0.5 block text-[13px] text-muted">{tScout("list.scale")}</span>
          </p>
          {canHideMine && (
            <label className="flex shrink-0 items-center gap-2 whitespace-nowrap text-sm" title={t("home.myPlayersTitle")}>
              <input
                type="checkbox"
                checked={showMine}
                onChange={(e) => setShowMine(e.target.checked)}
                className="h-4 w-4 accent-accent"
              />
              {t("home.showMyPlayers", { count: mine })}
            </label>
          )}
          <div className="flex flex-wrap items-center gap-2 lg:shrink-0 lg:flex-nowrap">
            <Button
              color="alt"
              variant="outline"
              size="md"
              onClick={() => openSettings("weights")}
              icon={<SlidersHorizontal className="h-4 w-4" aria-hidden />}
            >
              {t("home.weights")}
            </Button>
            <Button
              color="alt"
              variant="outline"
              size="md"
              onClick={() => openSettings("columns")}
              icon={<Columns3 className="h-4 w-4" aria-hidden />}
            >
              {t("home.columns")}
            </Button>
            <Button
              color="primary"
              variant="solid"
              size="md"
              disabled={selectedIds.length < (incumbent ? 1 : 2)}
              icon={<GitCompareArrows className="h-4 w-4" aria-hidden />}
              onClick={() => {
                const ids = incumbent && !selectedIds.includes(incumbent.id) ? [incumbent.id, ...selectedIds] : selectedIds;
                if (ids.length < 2) return;
                router.push(compareHref(ids));
              }}
            >
              {incumbent
                ? tScout("list.compareWithStarter", { count: selectedIds.length })
                : t("home.compareSelected", { count: selectedIds.length })}
            </Button>
          </div>
        </div>
        <PlayersListClient
          players={players}
          selectable
          selectedIds={selectedIds}
          onToggleSelect={(id) =>
            setSelectedIds((prev) => (prev.includes(id) ? prev.filter((x) => x !== id) : [...prev, id]))
          }
          scoring={scoring.fromSearch ? scoring : undefined}
          incumbent={incumbent}
          shortlist={{
            isIn: shortlist.isIn,
            toggle: (p) => shortlist.toggle(p, defaultListName),
            listName: shortlist.active?.name ?? null,
          }}
          filters={{
            money,
            currency,
            scopeNote: scopeNote(dataset),
            contextParams: CONTEXT_PARAMS,
            contextChip:
              ctx.role || ctx.refId ? (
                <Chip
                  label={tScout("context.chip", { role: scoring.name })}
                  removeLabel={tScout("context.clear")}
                  onRemove={clearContext}
                />
              ) : undefined,
          }}
        />
      </section>

      <ShortlistPanel compareContext={contextParams} defaultName={defaultListName} />
    </>
  );
}
