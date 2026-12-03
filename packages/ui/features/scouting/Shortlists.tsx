"use client";

import { useEffect, useMemo, useState } from "react";
import { useTranslations } from "next-intl";
import { Bookmark, BookmarkCheck, GitCompareArrows, Pencil, Plus, Trash2, X } from "lucide-react";
import type { PlayerWithGroups } from "@scoutreporter/core/players";
import type { PlayerAttributes } from "@scoutreporter/core/types/player-attributes";
import {
  ENTRY_STATUSES,
  activeShortlist,
  addToShortlist,
  createShortlist,
  deleteShortlist,
  refreshSeen,
  removeFromShortlist,
  renameShortlist,
  resolveEntries,
  setActiveShortlist,
  updateEntry,
  type EntryStatus,
  type Shortlist,
} from "@scoutreporter/core/scouting/shortlists";
import { feeStatus } from "@scoutreporter/core/scouting/fee";
import { PlayerLink } from "@scoutreporter/ui/components/PlayerPanel";
import { Button } from "@scoutreporter/ui/components/Button";
import { usePlayersData } from "@scoutreporter/ui/components/PlayersDataProvider";
import { useSquadData } from "@scoutreporter/ui/components/SquadDataProvider";
import { Link, useRouter } from "../../i18n/navigation";
import { useIntlLocale } from "../../i18n/hooks";
import { seenAt, useDataset, useScoutingStore } from "./store";
import { FeeText } from "./FeeText";
import { Ltr } from "@scoutreporter/ui/components/Ltr";

/** The active list of the loaded dataset's scope, and adding to / removing from it. */
export function useShortlistActions() {
  const dataset = useDataset();
  const [store, update] = useScoutingStore();
  const active = activeShortlist(store, dataset.scope);
  const ids = useMemo(() => new Set(active?.entries.map((e) => e.id) ?? []), [active]);
  const toggle = (p: PlayerAttributes, defaultName: string) => {
    const now = new Date().toISOString();
    update((s) => {
      let list = activeShortlist(s, dataset.scope);
      let next = s;
      if (!list) [next, list] = createShortlist(s, defaultName, dataset.scope, dataset.scopeLabel, now);
      return list.entries.some((e) => e.id === p.uniqueId)
        ? removeFromShortlist(next, list.id, p.uniqueId)
        : addToShortlist(next, list.id, p, seenAt(dataset), now);
    });
  };
  return { active, isIn: (id: string) => ids.has(id), toggle };
}

export function ShortlistToggle({
  player,
  on,
  listName,
  onToggle,
}: {
  player: PlayerAttributes;
  on: boolean;
  listName: string | null;
  onToggle: () => void;
}) {
  const t = useTranslations("scouting.shortlist");
  const label = on
    ? t("removeFrom", { name: player.player, list: listName ?? "" })
    : listName
      ? t("addTo", { name: player.player, list: listName })
      : t("addNew", { name: player.player });
  return (
    <button
      type="button"
      onClick={onToggle}
      aria-pressed={on}
      aria-label={label}
      title={label}
      className={`inline-flex rounded p-1 ${on ? "text-series-1" : "text-muted/70 hover:bg-ink/6 hover:text-ink"}`}
    >
      {on ? <BookmarkCheck className="h-4 w-4" aria-hidden /> : <Bookmark className="h-4 w-4" aria-hidden />}
    </button>
  );
}

/** A scope's name for display: a career name, a scan's "FM27 · Manager", or the sample fixture. */
function useScopeName(): (scope: string, label: string) => string {
  const t = useTranslations("scouting.shortlist");
  return (scope, label) =>
    scope.startsWith("sample:") || scope === "scan-sample"
      ? t("sampleScope", { name: label || scope.replace(/^sample:/, "") })
      : label;
}

function formatSeen(iso: string, locale: string): string {
  const d = new Date(iso);
  return Number.isNaN(d.getTime()) ? "" : d.toLocaleDateString(locale, { day: "numeric", month: "short", year: "numeric" });
}

/**
 * Named shortlists for the loaded dataset's scope: pick or make a list, set each player's status
 * and note, compare them. Lists of other careers are listed (read only) so nothing seems lost.
 */
export function ShortlistPanel({
  compareContext,
  defaultName,
}: {
  /** Query parameters a Compare link carries (role, slot, ref) besides the ids. */
  compareContext: URLSearchParams;
  defaultName: string;
}) {
  const t = useTranslations("scouting.shortlist");
  const locale = useIntlLocale();
  const scopeName = useScopeName();
  const router = useRouter();
  const dataset = useDataset();
  const { state } = usePlayersData();
  const [store, update] = useScoutingStore();
  const { state: squad } = useSquadData();
  const hasSquad = squad.players.length > 0;
  const squadIds = useMemo(() => new Set(squad.players.map((p) => p.raw.uniqueId)), [squad.players]);
  const [mode, setMode] = useState<"idle" | "rename" | "new">("idle");
  const renaming = mode !== "idle";
  const [name, setName] = useState("");
  const byId = useMemo(() => new Map(state.players.map((p) => [p.raw.uniqueId, p])), [state.players]);
  const rawById = useMemo(() => new Map(state.players.map((p) => [p.raw.uniqueId, p.raw])), [state.players]);

  // Keep entries of this scope up to date with the data: snapshot and last-seen time.
  const seen = seenAt(dataset);
  useEffect(() => {
    if (state.players.length === 0) return;
    update((s) => refreshSeen(s, dataset.scope, rawById, seen));
  }, [dataset.scope, rawById, seen, state.players.length, update]);

  const inScope = store.shortlists.filter((l) => l.scope === dataset.scope);
  const others = store.shortlists.filter((l) => l.scope !== dataset.scope);
  const active = activeShortlist(store, dataset.scope);
  const entries = active ? resolveEntries<PlayerWithGroups>(active, dataset.scope, byId) : [];
  const present = entries.filter((e) => e.player !== null);
  const toCompare = present.filter((e) => e.status !== "passed");

  const compare = () => {
    const ids = toCompare.map((e) => e.id);
    const ref = compareContext.get("ref");
    const p = new URLSearchParams(compareContext);
    p.set("ids", (ref && !ids.includes(ref) ? [ref, ...ids] : ids).join(","));
    router.push(`/players/compare?${p.toString()}`);
  };

  return (
    <section aria-labelledby="shortlists-title" className="panel">
      <div className="flex flex-col gap-2 border-b border-line px-4 py-3 md:flex-row md:items-center md:justify-between">
        <div className="min-w-0">
          <h2 id="shortlists-title" className="section-title">
            {t("title")}
          </h2>
          <p className="text-[13px] text-muted">
            {t("scopeNote", { scope: scopeName(dataset.scope, dataset.scopeLabel) })}
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          {inScope.length > 0 && !renaming && (
            <select
              className="field h-9 px-2 text-sm"
              aria-label={t("chooseList")}
              value={active?.id ?? ""}
              onChange={(e) => update((s) => setActiveShortlist(s, dataset.scope, e.target.value))}
            >
              {inScope.map((l) => (
                <option key={l.id} value={l.id}>
                  {t("listOption", { name: l.name, count: l.entries.length })}
                </option>
              ))}
            </select>
          )}
          {renaming ? (
            <form
              className="flex gap-1.5"
              onSubmit={(e) => {
                e.preventDefault();
                if (mode === "rename" && active) update((s) => renameShortlist(s, active.id, name));
                if (mode === "new") {
                  update((s) => createShortlist(s, name || defaultName, dataset.scope, dataset.scopeLabel, new Date().toISOString())[0]);
                }
                setMode("idle");
              }}
            >
              <input className="field h-9 px-2 text-sm" value={name} onChange={(e) => setName(e.target.value)} aria-label={t("listName")} maxLength={60} autoFocus />
              <Button color="alt" variant="outline" size="md" type="submit">
                {mode === "new" ? t("create") : t("rename")}
              </Button>
              <Button color="alt" variant="ghost" size="md" type="button" onClick={() => setMode("idle")}>
                {t("cancel")}
              </Button>
            </form>
          ) : (
            <>
              {active && (
                <Button
                  color="alt"
                  variant="ghost"
                  size="md"
                  aria-label={t("renameList", { name: active.name })}
                  icon={<Pencil className="h-4 w-4" aria-hidden />}
                  onClick={() => {
                    setName(active.name);
                    setMode("rename");
                  }}
                />
              )}
              {active && (
                <Button
                  color="alt"
                  variant="ghost"
                  size="md"
                  aria-label={t("deleteList", { name: active.name })}
                  icon={<Trash2 className="h-4 w-4" aria-hidden />}
                  onClick={() => {
                    if (active.entries.length === 0 || window.confirm(t("confirmDelete", { name: active.name, count: active.entries.length }))) {
                      update((s) => deleteShortlist(s, active.id));
                    }
                  }}
                />
              )}
              <Button
                color="alt"
                variant="outline"
                size="md"
                icon={<Plus className="h-4 w-4" aria-hidden />}
                onClick={() => {
                  setName(inScope.some((l) => l.name === defaultName) ? "" : defaultName);
                  setMode("new");
                }}
              >
                {t("new")}
              </Button>
              <Button
                color="primary"
                variant="solid"
                size="md"
                disabled={toCompare.length < 1 || (toCompare.length < 2 && !compareContext.get("ref"))}
                icon={<GitCompareArrows className="h-4 w-4" aria-hidden />}
                onClick={compare}
              >
                {compareContext.get("ref") ? t("compareWithStarter", { count: toCompare.length }) : t("compare", { count: toCompare.length })}
              </Button>
            </>
          )}
        </div>
      </div>

      {!active ? (
        <p className="px-4 py-4 text-sm text-muted">{t("empty")}</p>
      ) : entries.length === 0 ? (
        <p className="px-4 py-4 text-sm text-muted">{t("emptyList")}</p>
      ) : (
        <div className="overflow-x-auto">
          <table className="data-table">
            <thead>
              <tr>
                <th className="px-3 py-2 text-start">{t("columns.player")}</th>
                <th className="px-3 py-2 text-start">{t("columns.position")}</th>
                <th className="px-3 py-2 text-end">{t("columns.age")}</th>
                <th className="px-3 py-2 text-end">{t("columns.fee")}</th>
                <th className="px-3 py-2 text-end">{t("columns.wage")}</th>
                <th className="px-3 py-2 text-start">{t("columns.status")}</th>
                <th className="px-3 py-2 text-start">{t("columns.note")}</th>
                <th className="px-2 py-2">
                  <span className="sr-only">{t("columns.remove")}</span>
                </th>
              </tr>
            </thead>
            <tbody>
              {entries.map((e) => {
                const raw = e.player?.raw;
                const snap = e.snapshot;
                return (
                  <tr key={e.id} className={e.status === "passed" ? "opacity-60" : undefined}>
                    <td className="px-3 py-2">
                      {raw ? (
                        <PlayerLink id={e.id} scoring="profile" className="font-semibold hover:text-accent hover:underline">
                          {raw.player}
                        </PlayerLink>
                      ) : (
                        <span className="font-semibold">{snap.name}</span>
                      )}
                      {!raw && (
                        <span className="block text-[12px] text-muted">
                          {t("missing", { date: formatSeen(e.lastSeenAt, locale) || t("unknownDate") })}
                        </span>
                      )}
                      {raw && hasSquad && !squadIds.has(e.id) && (
                        <Link href={`/squad?trial=${encodeURIComponent(e.id)}`} className="block text-[12px] text-accent hover:underline">
                          {t("tryInSquad")}
                        </Link>
                      )}
                    </td>
                    <td className="px-3 py-2 text-[13px] text-muted"><Ltr>{raw?.position ?? snap.position}</Ltr></td>
                    <td className="px-3 py-2 text-end">{raw?.age ?? snap.age}</td>
                    <td className="whitespace-nowrap px-3 py-2 text-end text-[13px]">
                      <FeeText fee={feeStatus(raw ?? { transferValueRange: snap.fee, freeAgent: snap.freeAgent })} text={raw?.transferValueRange ?? snap.fee} />
                    </td>
                    <td className="whitespace-nowrap px-3 py-2 text-end text-[13px] text-muted">{(raw?.wage ?? snap.wage) || t("unknown")}</td>
                    <td className="px-3 py-2">
                      <select
                        className="field h-8 px-1.5 text-[13px]"
                        aria-label={t("statusFor", { name: snap.name })}
                        value={e.status}
                        onChange={(ev) => update((s) => updateEntry(s, active.id, e.id, { status: ev.target.value as EntryStatus }))}
                      >
                        {ENTRY_STATUSES.map((st) => (
                          <option key={st} value={st}>
                            {t(`status.${st}`)}
                          </option>
                        ))}
                      </select>
                    </td>
                    <td className="px-3 py-2">
                      <NoteInput
                        value={e.note}
                        label={t("noteFor", { name: snap.name })}
                        placeholder={t("notePlaceholder")}
                        onCommit={(note) => update((s) => updateEntry(s, active.id, e.id, { note }))}
                      />
                    </td>
                    <td className="px-1.5 py-1 text-end">
                      <Button
                        color="alt"
                        variant="ghost"
                        size="sm"
                        aria-label={t("removeFrom", { name: snap.name, list: active.name })}
                        onClick={() => update((s) => removeFromShortlist(s, active.id, e.id))}
                        icon={<X className="h-4 w-4" aria-hidden />}
                      />
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      )}

      {others.length > 0 && <OtherScopes lists={others} />}
    </section>
  );
}

function NoteInput({ value, label, placeholder, onCommit }: { value: string; label: string; placeholder: string; onCommit: (v: string) => void }) {
  const [draft, setDraft] = useState<{ base: string; text: string } | null>(null);
  const text = draft && draft.base === value ? draft.text : value;
  const commit = () => {
    if (text !== value) onCommit(text.slice(0, 280));
    setDraft(null);
  };
  return (
    <input
      className="field h-8 w-full min-w-40 px-2 text-[13px]"
      value={text}
      aria-label={label}
      placeholder={placeholder}
      maxLength={280}
      onChange={(e) => setDraft({ base: value, text: e.target.value })}
      onBlur={commit}
      onKeyDown={(e) => e.key === "Enter" && commit()}
    />
  );
}

function OtherScopes({ lists }: { lists: Shortlist[] }) {
  const t = useTranslations("scouting.shortlist");
  const scopeName = useScopeName();
  return (
    <details className="border-t border-line px-4 py-2.5 text-[13px]">
      <summary className="cursor-pointer text-muted">{t("otherScopes", { count: lists.length })}</summary>
      <ul className="mt-2 flex flex-col gap-1.5">
        {lists.map((l) => (
          <li key={l.id}>
            <span className="font-semibold">{l.name}</span>{" "}
            <span className="text-muted">
              {t("otherScopeLine", { scope: scopeName(l.scope, l.scopeLabel), count: l.entries.length })}
            </span>
            {l.entries.length > 0 && (
              <span className="block text-muted">{l.entries.map((e) => e.snapshot.name).join(", ")}</span>
            )}
          </li>
        ))}
      </ul>
      <p className="mt-2 text-muted">{t("otherScopesHint")}</p>
    </details>
  );
}
