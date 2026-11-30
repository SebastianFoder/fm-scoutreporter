import type { CsvOrigin, ImportSource } from "../storage/stored-records";

/**
 * What the Players screen is searching: where the rows came from, how much of that source is loaded,
 * and the career scope that shortlists are kept under.
 */
export type DatasetKind =
  /** The website's bundled test CSV. */
  | "sample"
  /** A CSV the user imported. */
  | "csv"
  /** The desktop app's bundled sample scan. */
  | "scanSample"
  /** A scan that kept only FM's Player Search result (plus your club). */
  | "scanSearch"
  /** The managed club and its loans, loaded from a stored scan. */
  | "scanClub"
  /** A whole-save scan, all of it loaded. */
  | "scanFull"
  /** A whole-save scan of which only part (best CA, young high PA, up to a limit) was loaded. */
  | "scanSubset"
  /** A CSV import from before origins were recorded. */
  | "unknown";

export interface DatasetInfo {
  kind: DatasetKind;
  /** Rows loaded into the screens. */
  loaded: number;
  /** Rows in the whole source, when it is bigger than what is loaded. */
  total: number | null;
  /** FM's search result size, when the rows came from it. */
  search: number | null;
  /** Shortlists are kept per scope: the same FM ID in two careers is two different entries. */
  scope: string;
  /** A name for the scope ("Sample data", "Career: Default", "FM27 · Jane Doe"). */
  scopeLabel: string;
  /** File name, scan label or fixture name. */
  label: string;
  /** When the source was taken (import time, or scan time). */
  takenAt: string | null;
  /** In-game date of a scan. */
  gameDate: string | null;
  /** A scan from a game version the reader is not verified on. */
  unverified: boolean;
}

export const DEFAULT_CAREER = "Default";

function clean(s: string): string {
  return s.replace(/\s+/g, " ").trim();
}

/** The career a scan belongs to: game, database and manager (club when the manager is unknown). */
export function scanScope(source: ImportSource): string {
  if (source.sample) return "scan-sample";
  const who = clean(source.manager ?? "") || clean(source.myClub ?? "") || "unknown";
  return `scan:${source.game ?? "FM"}:${source.database ?? "men"}:${who.toLowerCase()}`;
}

export function csvScope(origin: CsvOrigin): string {
  return origin.kind === "sample" ? `sample:${origin.name}` : `csv:${clean(origin.career).toLowerCase() || "default"}`;
}

export function describeDataset(
  loaded: number,
  source: ImportSource | null,
  origin: CsvOrigin | null,
): DatasetInfo {
  if (source?.kind === "scan") {
    const total = source.total ?? null;
    const search = source.search ?? null;
    const kind: DatasetKind = source.clubOnly || source.scanScope === "club"
      ? "scanClub"
      : source.sample
        ? "scanSample"
        : source.scanScope === "search" || search !== null
          ? "scanSearch"
          : total !== null && total > loaded
            ? "scanSubset"
            : "scanFull";
    return {
      kind,
      loaded,
      total,
      search,
      scope: scanScope(source),
      scopeLabel: [source.game, clean(source.manager ?? "") || clean(source.myClub ?? "")].filter(Boolean).join(" · "),
      label: source.label,
      takenAt: source.scannedAt ?? null,
      gameDate: source.gameDate ?? null,
      unverified: source.versionOk === false,
    };
  }
  if (origin) {
    return {
      kind: origin.kind,
      loaded,
      total: null,
      search: null,
      scope: csvScope(origin),
      scopeLabel: origin.kind === "sample" ? origin.name : clean(origin.career) || DEFAULT_CAREER,
      label: origin.name,
      takenAt: origin.importedAt,
      gameDate: null,
      unverified: false,
    };
  }
  return {
    kind: "unknown",
    loaded,
    total: null,
    search: null,
    scope: `csv:${DEFAULT_CAREER.toLowerCase()}`,
    scopeLabel: DEFAULT_CAREER,
    label: "",
    takenAt: null,
    gameDate: null,
    unverified: false,
  };
}
