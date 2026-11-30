"use client";

import { useState } from "react";
import { useTranslations } from "next-intl";
import { AlertTriangle, Database, FileSpreadsheet, FlaskConical, Radar } from "lucide-react";
import type { DatasetInfo } from "@scoutreporter/core/scouting/dataset";
import { usePlayersData } from "@scoutreporter/ui/components/PlayersDataProvider";
import { DESKTOP_BUILD } from "@scoutreporter/ui/desktop/target";
import { Link } from "../../i18n/navigation";
import { useFormatNumber, useIntlLocale } from "../../i18n/hooks";
import { useDataset } from "./store";

function when(iso: string | null, locale: string): string {
  if (!iso) return "";
  const d = new Date(iso);
  return Number.isNaN(d.getTime()) ? "" : d.toLocaleString(locale, { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" });
}

/** One line on what the screen is searching, for the result count ("in the loaded scan subset"). */
export function useScopeNote(): (d: DatasetInfo) => string {
  const t = useTranslations("scouting.source.scope");
  return (d) => t(d.kind);
}

/**
 * Compact source summary above the Players results: what was loaded (sample, CSV, FM search, whole
 * save, or part of it), how many rows, the career that shortlists are kept under, and a way to change it.
 */
export function SourceBar({ importOpen, onChangeSource }: { importOpen: boolean; onChangeSource: () => void }) {
  const t = useTranslations("scouting.source");
  const d = useDataset();
  const { setCareer } = usePlayersData();
  const n = useFormatNumber();
  const locale = useIntlLocale();
  const [editing, setEditing] = useState(false);
  const [career, setCareerDraft] = useState("");

  const Icon = d.kind === "sample" || d.kind === "scanSample" ? FlaskConical : d.kind.startsWith("scan") ? Radar : FileSpreadsheet;
  const coverage =
    d.kind === "scanSubset" && d.total !== null
      ? t("coverage.subset", { loaded: n(d.loaded), total: n(d.total) })
      : d.kind === "scanSearch"
        ? t("coverage.search", { loaded: n(d.loaded), search: d.search ?? d.loaded })
        : t("coverage.all", { loaded: n(d.loaded) });

  return (
    <section aria-label={t("label")} className="panel flex flex-col gap-2 px-4 py-2.5 text-sm md:flex-row md:items-center md:justify-between">
      <div className="flex min-w-0 flex-wrap items-center gap-x-3 gap-y-1">
        <span className="inline-flex items-center gap-1.5 font-semibold">
          <Icon className="h-4 w-4 text-muted" aria-hidden />
          {t(`kind.${d.kind}`)}
        </span>
        {d.label && d.kind !== "sample" && <span className="max-w-64 truncate text-muted" title={d.label}>{d.label}</span>}
        <span className="inline-flex items-center gap-1 text-muted">
          <Database className="h-3.5 w-3.5" aria-hidden />
          {coverage}
        </span>
        {d.takenAt && <span className="text-[13px] text-muted">{t(d.kind.startsWith("scan") ? "scanned" : "imported", { when: when(d.takenAt, locale) })}</span>}
        {(d.kind === "csv" || d.kind === "unknown") &&
          (editing ? (
            <form
              className="inline-flex items-center gap-1"
              onSubmit={(e) => {
                e.preventDefault();
                setCareer(career);
                setEditing(false);
              }}
            >
              <input
                className="field h-7 w-40 px-2 text-[13px]"
                value={career}
                onChange={(e) => setCareerDraft(e.target.value)}
                aria-label={t("careerLabel")}
                maxLength={60}
                autoFocus
                onBlur={() => {
                  setCareer(career);
                  setEditing(false);
                }}
              />
            </form>
          ) : (
            <button
              type="button"
              className="text-[13px] text-muted hover:text-ink"
              title={t("careerTitle")}
              onClick={() => {
                setCareerDraft(d.scopeLabel);
                setEditing(true);
              }}
            >
              {t.rich("career", { name: d.scopeLabel, b: (c) => <span className="font-semibold text-ink underline decoration-dotted">{c}</span> })}
            </button>
          ))}
        {d.kind.startsWith("scan") && d.kind !== "scanSample" && d.scopeLabel && (
          <span className="text-[13px] text-muted" title={t("careerTitle")}>
            {t.rich("career", { name: d.scopeLabel, b: (c) => <span className="font-semibold text-ink">{c}</span> })}
          </span>
        )}
        {d.unverified && (
          <span className="inline-flex items-center gap-1 text-[13px] font-semibold text-red">
            <AlertTriangle className="h-3.5 w-3.5" aria-hidden />
            {t("unverified")}
          </span>
        )}
      </div>
      <div className="flex shrink-0 items-center gap-2">
        {DESKTOP_BUILD ? (
          <Link href="/desktop" className="btn h-8 border border-line bg-surface px-3 text-[13px] hover:bg-paper">
            {t("changeScan")}
          </Link>
        ) : (
          <button
            type="button"
            aria-expanded={importOpen}
            onClick={onChangeSource}
            className="btn h-8 border border-line bg-surface px-3 text-[13px] hover:bg-paper"
          >
            {importOpen ? t("hideImport") : t("change")}
          </button>
        )}
      </div>
    </section>
  );
}
