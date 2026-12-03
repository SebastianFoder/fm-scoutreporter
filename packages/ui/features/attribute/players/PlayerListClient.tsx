"use client";

import {
  Suspense,
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from "react";
import type { PlayerWithGroups } from "@scoutreporter/core/players";
import type { AttributeKey } from "@scoutreporter/core/types/weights";
import {
  computeWeightedAverage,
  computeWeightedAverageOf,
  getPlayerAttributeValue,
  scaleScore,
} from "@scoutreporter/core/scoring";
import { ageBenchmark } from "@scoutreporter/core/fm27/benchmarks";
import { GradeStamp } from "@scoutreporter/ui/components/GradeStamp";
import { EstimatedMark } from "@scoutreporter/ui/components/EstimatedMark";
import {
  getBandForValue,
  useActiveAttributeProfile,
} from "@scoutreporter/ui/components/AttributeColorConfig";
import { useActiveWeightProfile } from "@scoutreporter/ui/components/WeightConfig";
import { useHighlightedAttributes } from "@scoutreporter/ui/components/HighlightedAttributesConfig";
import { ArrowDown, ArrowUp, ExternalLink, Search, X } from "lucide-react";
import type { AttributeWeights, WeightEmphasis } from "@scoutreporter/core/types/weights";
import {
  EMPTY_CRITERIA,
  criteriaFromParams,
  matchCriteria,
  unknownCostCounts,
  writeCriteria,
  type PlayerCriteria,
} from "@scoutreporter/core/scouting/criteria";
import { feeStatus, weeklyWage, type FeeStatus } from "@scoutreporter/core/scouting/fee";
import { CriteriaBar, Chip } from "@scoutreporter/ui/features/scouting/CriteriaBar";
import { FeeText } from "@scoutreporter/ui/features/scouting/FeeText";
import { ShortlistToggle } from "@scoutreporter/ui/features/scouting/Shortlists";
import { useSearchParams } from "next/navigation";
import { Link, usePathname, useRouter } from "../../../i18n/navigation";
import {
  PaginationControls,
  parsePageParam,
  parsePageSizeParam,
  type PageSizeChoice,
} from "@scoutreporter/ui/components/PaginationControls";
import { compareNames } from "@scoutreporter/core/text";
import { transferValueSortKey } from "@scoutreporter/core/best-xi/money";
import { PlayerLink } from "@scoutreporter/ui/components/PlayerPanel";
import { useDesktopBridge } from "@scoutreporter/ui/desktop/DesktopProvider";
import { useTranslations } from "next-intl";
import { useAttributeLabel, useFormatNumber } from "@scoutreporter/ui/i18n/hooks";
import { Ltr } from "@scoutreporter/ui/components/Ltr";

interface Props {
  players: PlayerWithGroups[];
  selectable?: boolean;
  selectedIds?: string[];
  onToggleSelect?: (id: string) => void;
  /** Weights to score with instead of the active profile (a search started from a squad slot). */
  scoring?: { weights: AttributeWeights; emphasis: WeightEmphasis };
  /** The player now starting at the searched slot: rows show their score difference (1–20). */
  incumbent?: { name: string; avg: number } | null;
  /** Shortlist membership for the bookmark column. */
  shortlist?: {
    isIn: (id: string) => boolean;
    toggle: (p: PlayerWithGroups["raw"]) => void;
    listName: string | null;
  };
  /** Search criteria bar: currency and formatter, and where the results come from. */
  filters?: {
    money: (n: number) => string;
    currency: string;
    scopeNote: string;
    /** Chip for the squad-slot context, if any. */
    contextChip?: ReactNode;
    /** Parameters Clear all removes besides the criteria and the name search. */
    contextParams?: readonly string[];
  };
}

type SortDir = "asc" | "desc";

type Row = {
  p: PlayerWithGroups;
  score: number;
  /** Weighted average on the 1–20 scale, which the grade stamp reads. */
  avg: number;
  /** Weighted average ÷ FM27 age benchmark (1 = on track for a prime high-end Championship / low-end PL player). */
  vsAge: number;
  /** Score with the projected attributes at PA; null without a Hidden Attributes export. */
  potential: number | null;
  potentialAvg: number | null;
  /** Middle of FM's transfer value range, for sorting; null without a valuation. */
  value: number | null;
  fee: FeeStatus;
  /** Weekly wage; null when the source has none. */
  wage: number | null;
};

const DEFAULT_SORT = "score";
const DEFAULT_SORT_DIR: SortDir = "desc";

function isDefaultSort(sort: string, dir: SortDir): boolean {
  return sort === DEFAULT_SORT && dir === DEFAULT_SORT_DIR;
}

/** The list URL: `base`'s other parameters (criteria, squad context) are kept. */
function buildListQuery(
  pathname: string,
  opts: {
    page: number;
    pageSize: PageSizeChoice;
    sort: string;
    sortDir: SortDir;
    q?: string;
    criteria?: PlayerCriteria;
  },
  base?: URLSearchParams,
): string {
  const p = new URLSearchParams(base);
  for (const k of ["q", "page", "pageSize", "sort", "sortDir"]) p.delete(k);
  if (opts.criteria) writeCriteria(p, opts.criteria);
  if (opts.q) p.set("q", opts.q);
  if (opts.page > 1) p.set("page", String(opts.page));
  if (opts.pageSize !== 10) {
    p.set("pageSize", opts.pageSize === "all" ? "all" : String(opts.pageSize));
  }
  if (!isDefaultSort(opts.sort, opts.sortDir)) {
    p.set("sort", opts.sort);
    p.set("sortDir", opts.sortDir);
  }
  const qs = p.toString();
  return qs ? `${pathname}?${qs}` : pathname;
}

function parseListSort(
  searchParams: URLSearchParams,
  highlighted: AttributeKey[],
): { sort: string; sortDir: SortDir } {
  const rawSort = searchParams.get("sort");
  const rawDir = searchParams.get("sortDir");
  const sortDir: SortDir =
    rawDir === "asc" || rawDir === "desc" ? rawDir : DEFAULT_SORT_DIR;

  if (!rawSort) {
    return { sort: DEFAULT_SORT, sortDir: DEFAULT_SORT_DIR };
  }

  if (
    rawSort === "player" ||
    rawSort === "position" ||
    rawSort === "score" ||
    rawSort === "vsAge" ||
    rawSort === "potential" ||
    rawSort === "value" ||
    rawSort === "wage" ||
    rawSort === "delta" ||
    rawSort === "age"
  ) {
    return { sort: rawSort, sortDir };
  }

  if (rawSort.startsWith("attr:")) {
    const key = rawSort.slice(5) as AttributeKey;
    if (highlighted.includes(key)) {
      return { sort: rawSort, sortDir };
    }
  }

  return { sort: DEFAULT_SORT, sortDir: DEFAULT_SORT_DIR };
}

function getSearchQuery(searchParams: URLSearchParams): string {
  return (searchParams.get("q") ?? "").trim();
}

/** Split display name into words (commas treated as spaces, for "Surname, First" exports). */
function normalizeNameWords(display: string): string[] {
  return display
    .replace(/,/g, " ")
    .trim()
    .split(/\s+/)
    .filter(Boolean);
}

function splitPlayerNameParts(words: string[]): {
  first: string;
  middle: string[];
  last: string;
} {
  if (words.length === 0) {
    return { first: "", middle: [], last: "" };
  }
  if (words.length === 1) {
    const w = words[0];
    return { first: w, middle: [], last: w };
  }
  return {
    first: words[0],
    middle: words.slice(1, -1),
    last: words[words.length - 1],
  };
}

function partMatchesToken(part: string, tokenLower: string): boolean {
  return part.toLowerCase().includes(tokenLower);
}

/**
 * Space-separated terms are ANDed. Each term may match first name, last name,
 * any middle segment, or any substring of the full name (single-term behavior).
 */
function playerMatchesNameSearch(display: string, query: string): boolean {
  const tokens = query
    .toLowerCase()
    .split(/\s+/)
    .map((t) => t.trim())
    .filter(Boolean);
  if (tokens.length === 0) return true;

  const words = normalizeNameWords(display);
  const { first, middle, last } = splitPlayerNameParts(words);
  const fullLower = display.toLowerCase();

  return tokens.every((token) => {
    if (partMatchesToken(first, token)) return true;
    if (partMatchesToken(last, token)) return true;
    for (const m of middle) {
      if (partMatchesToken(m, token)) return true;
    }
    if (fullLower.includes(token)) return true;
    return false;
  });
}

function compareRows(a: Row, b: Row, sort: string, sortDir: SortDir): number {
  const m = sortDir === "asc" ? 1 : -1;
  if (sort === "player") {
    return (
      m *
      compareNames(a.p.raw.player, b.p.raw.player)
    );
  }
  if (sort === "position") {
    return (
      m *
      compareNames(a.p.raw.position, b.p.raw.position)
    );
  }
  if (sort === "score") {
    return m * (a.score - b.score);
  }
  if (sort === "vsAge") {
    return m * (a.vsAge - b.vsAge);
  }
  if (sort === "age") {
    return m * (a.p.raw.age - b.p.raw.age);
  }
  if (sort === "potential") {
    return m * ((a.potential ?? -1) - (b.potential ?? -1));
  }
  if (sort === "value") {
    return m * ((a.value ?? -1) - (b.value ?? -1));
  }
  if (sort === "wage") {
    return m * ((a.wage ?? -1) - (b.wage ?? -1));
  }
  if (sort === "delta") {
    return m * (a.avg - b.avg);
  }
  if (sort.startsWith("attr:")) {
    const key = sort.slice(5) as AttributeKey;
    return (
      m *
      (getPlayerAttributeValue(a.p, key) - getPlayerAttributeValue(b.p, key))
    );
  }
  return m * (a.score - b.score);
}

function nextSortFromClick(
  column: string,
  currentSort: string,
  currentDir: SortDir,
): { sort: string; sortDir: SortDir } {
  if (currentSort === column) {
    return {
      sort: column,
      sortDir: currentDir === "asc" ? "desc" : "asc",
    };
  }
  const defaultDir: SortDir =
    column === "player" || column === "position" || column === "age" || column === "wage" ? "asc" : "desc";
  return { sort: column, sortDir: defaultDir };
}

function SortableTh({
  label,
  align,
  columnSort,
  listSort,
  listSortDir,
  onSort,
}: {
  label: ReactNode;
  align: "left" | "right";
  columnSort: string;
  listSort: string;
  listSortDir: SortDir;
  onSort: () => void;
}) {
  const active = listSort === columnSort;
  const ariaSort = active
    ? listSortDir === "asc"
      ? "ascending"
      : "descending"
    : "none";

  return (
    <th
      scope="col"
      aria-sort={ariaSort}
      className={align === "left" ? "text-start" : "text-end"}
    >
      <button
        type="button"
        onClick={onSort}
        className={`inline-flex w-full cursor-pointer items-center gap-1 px-3 py-2 hover:text-ink focus-visible:-outline-offset-2 ${
          align === "right" ? "justify-end" : "justify-start"
        }`}
      >
        <span>{label}</span>
        {active &&
          (listSortDir === "asc" ? (
            <ArrowUp className="h-3.5 w-3.5 shrink-0" aria-hidden />
          ) : (
            <ArrowDown className="h-3.5 w-3.5 shrink-0" aria-hidden />
          ))}
      </button>
    </th>
  );
}

function NewTabPlayerLink({ uniqueId, name }: { uniqueId: string; name: string }) {
  const t = useTranslations("players.list");
  return (
    <Link
      href={`/players/${uniqueId}`}
      target="_blank"
      rel="noopener noreferrer"
      className="inline-flex shrink-0 rounded p-1 text-muted/70 hover:bg-ink/6 hover:text-ink"
      aria-label={t("openPlayerInNewTab", { name })}
      title={t("openInNewTab")}
    >
      <ExternalLink className="h-3.5 w-3.5" aria-hidden />
    </Link>
  );
}

function PlayersListClientInner({
  players,
  selectable = false,
  selectedIds = [],
  onToggleSelect,
  scoring,
  incumbent = null,
  shortlist,
  filters,
}: Props) {
  const t = useTranslations("players.list");
  const tScout = useTranslations("scouting.list");
  const tFm = useTranslations("fm.terms");
  const attributeLabel = useAttributeLabel();
  const formatNumber = useFormatNumber();
  const highlighted = useHighlightedAttributes();
  const activeProfile = useActiveWeightProfile();
  const { weights, emphasis } = scoring ?? activeProfile;
  const profile = useActiveAttributeProfile();
  const pathname = usePathname();
  const router = useRouter();
  const searchParams = useSearchParams();
  const pendingScrollYRef = useRef<number | null>(null);

  const replacePreservingScroll = useCallback(
    (href: string) => {
      pendingScrollYRef.current = window.scrollY;
      router.replace(href, { scroll: false });
    },
    [router],
  );

  const listQueryKey = searchParams.toString();

  useLayoutEffect(() => {
    const y = pendingScrollYRef.current;
    if (y === null) return;
    pendingScrollYRef.current = null;
    window.scrollTo(0, y);
  }, [listQueryKey]);

  const { sort: listSort, sortDir: listSortDir } = useMemo(
    () => parseListSort(searchParams, highlighted),
    [searchParams, highlighted],
  );

  const searchQuery = useMemo(
    () => getSearchQuery(searchParams),
    [searchParams],
  );
  /* Search box text. It follows the URL's `q` until the user types; typing pins
     it to the query it was typed against, so back/forward navigation still resets it. */
  const [draftState, setDraftState] = useState<{ q: string; value: string } | null>(null);
  const draft =
    draftState && draftState.q === searchQuery ? draftState.value : searchQuery;
  const setDraft = useCallback(
    (value: string) => setDraftState({ q: searchQuery, value }),
    [searchQuery],
  );

  const urlPage = parsePageParam(searchParams.get("page"));
  const urlPageSize = parsePageSizeParam(searchParams.get("pageSize"));
  const pageSize: PageSizeChoice = urlPageSize;

  const rows = useMemo<Row[]>(
    () =>
      players.map((p) => {
        const avg = computeWeightedAverage(p, weights, emphasis);
        const potentialAvg = p.potential
          ? computeWeightedAverageOf(p.potential.attributes, weights, emphasis)
          : null;
        return {
          p,
          score: scaleScore(avg),
          avg,
          vsAge: avg / ageBenchmark(p.raw.age),
          potential: potentialAvg === null ? null : scaleScore(potentialAvg),
          potentialAvg,
          value: transferValueSortKey(p.raw.transferValueRange),
          fee: feeStatus(p.raw),
          wage: weeklyWage(p.raw),
        };
      }),
    [players, weights, emphasis],
  );
  const hasPotential = useMemo(() => rows.some((r) => r.potential !== null), [rows]);
  // In the desktop app a new tab would open the system browser, which has none of the app's data.
  const desktop = useDesktopBridge() !== null;

  // Criteria from the URL, applied to every loaded row before sorting and paging.
  const criteria = useMemo(() => criteriaFromParams(searchParams), [searchParams]);
  const unknownCounts = useMemo(() => unknownCostCounts(players.map((p) => p.raw)), [players]);
  const filteredRows = useMemo(() => {
    const matches = matchCriteria(criteria);
    return rows.filter(
      (r) => matches(r.p.raw) && (!searchQuery || playerMatchesNameSearch(r.p.raw.player, searchQuery)),
    );
  }, [rows, searchQuery, criteria]);

  const sortedRows = useMemo(() => {
    const copy = [...filteredRows];
    copy.sort((a, b) => compareRows(a, b, listSort, listSortDir));
    return copy;
  }, [filteredRows, listSort, listSortDir]);

  const total = sortedRows.length;

  const pageCount =
    total === 0
      ? 1
      : pageSize === "all"
        ? 1
        : Math.max(1, Math.ceil(total / pageSize));

  const rawPage = urlPage;
  const page = Math.min(rawPage, pageCount);

  const listQueryOpts = useMemo(
    () => ({ page, pageSize, sort: listSort, sortDir: listSortDir, q: searchQuery }),
    [page, pageSize, listSort, listSortDir, searchQuery],
  );
  const baseParams = useMemo(() => new URLSearchParams(listQueryKey), [listQueryKey]);

  useEffect(() => {
    const trimmed = draft.trim();
    if (trimmed === searchQuery) return;
    const id = setTimeout(() => {
      replacePreservingScroll(
        buildListQuery(
          pathname,
          {
            page: 1,
            pageSize,
            sort: listSort,
            sortDir: listSortDir,
            q: trimmed,
          },
          baseParams,
        ),
      );
    }, 300);
    return () => clearTimeout(id);
  }, [
    draft,
    searchQuery,
    pathname,
    pageSize,
    listSort,
    listSortDir,
    replacePreservingScroll,
    baseParams,
  ]);

  useEffect(() => {
    if (rawPage === page) return;
    replacePreservingScroll(
      buildListQuery(pathname, { ...listQueryOpts, page }, baseParams),
    );
  }, [rawPage, page, pathname, replacePreservingScroll, listQueryOpts, baseParams]);

  const effectiveSize = pageSize === "all" ? Math.max(1, total) : pageSize;
  const pageItems =
    pageSize === "all"
      ? sortedRows
      : sortedRows.slice((page - 1) * pageSize, page * pageSize);

  const showingFrom = total === 0 ? 0 : (page - 1) * effectiveSize + 1;
  const showingTo =
    total === 0 ? 0 : Math.min(page * effectiveSize, total);

  const replaceListUrl = (opts: {
    page: number;
    pageSize: PageSizeChoice;
    sort: string;
    sortDir: SortDir;
    q?: string;
    criteria?: PlayerCriteria;
  }) => {
    replacePreservingScroll(buildListQuery(pathname, opts, baseParams));
  };

  const setCriteria = (next: PlayerCriteria) => {
    replaceListUrl({ page: 1, pageSize, sort: listSort, sortDir: listSortDir, q: searchQuery, criteria: next });
  };

  /** What a saved view stores: everything but the page. */
  const viewQuery = useMemo(() => {
    const p = new URLSearchParams(baseParams);
    p.delete("page");
    return p.toString();
  }, [baseParams]);

  const clearAll = () => {
    const p = new URLSearchParams(baseParams);
    for (const k of filters?.contextParams ?? []) p.delete(k);
    setDraftState(null);
    replacePreservingScroll(
      buildListQuery(pathname, { page: 1, pageSize, sort: listSort, sortDir: listSortDir, criteria: EMPTY_CRITERIA }, p),
    );
  };

  const setUrlPagination = (nextPage: number, nextSize: PageSizeChoice) => {
    const nextCount =
      total === 0
        ? 1
        : nextSize === "all"
          ? 1
          : Math.max(1, Math.ceil(total / nextSize));
    const clampedPage = Math.min(Math.max(1, nextPage), nextCount);
    replaceListUrl({
      page: clampedPage,
      pageSize: nextSize,
      sort: listSort,
      sortDir: listSortDir,
      q: searchQuery,
    });
  };

  const onPageChange = (next: number) => {
    setUrlPagination(next, pageSize);
  };

  const onPageSizeChange = (nextSize: PageSizeChoice) => {
    setUrlPagination(1, nextSize);
  };

  const onColumnSort = (column: string) => {
    const next = nextSortFromClick(column, listSort, listSortDir);
    replaceListUrl({
      page: 1,
      pageSize,
      sort: next.sort,
      sortDir: next.sortDir,
      q: searchQuery,
    });
  };

  return (
    <div className="text-ink">
      <div className="flex flex-col gap-2 px-4 py-3 sm:flex-row sm:items-center sm:justify-between">
        <h2 className="section-title">{tFm("players")}</h2>

        <label className="relative block w-full sm:w-96">
          <span className="sr-only">{t("searchLabel")}</span>
          <Search
            className="pointer-events-none absolute start-2.5 top-1/2 h-4 w-4 -translate-y-1/2 text-muted"
            aria-hidden
          />
          <input
            type="text"
            value={draft}
            onChange={(e) => setDraft(e.target.value)}
            placeholder={t("searchPlaceholder")}
            className="field h-9 w-full py-1.5 ps-8 pe-8 text-sm"
          />
          {draft && (
            <button
              type="button"
              onClick={() => setDraft("")}
              className="absolute end-1.5 top-1/2 -translate-y-1/2 rounded p-1 text-muted hover:bg-ink/6 hover:text-ink"
              aria-label={t("clearSearch")}
            >
              <X className="h-3.5 w-3.5" />
            </button>
          )}
        </label>
      </div>

      {filters && (
        <div className="px-4 pb-3">
          <CriteriaBar
            criteria={criteria}
            onChange={setCriteria}
            money={filters.money}
            currency={filters.currency}
            unknownFee={unknownCounts.fee}
            unknownWage={unknownCounts.wage}
            shown={total}
            total={players.length}
            scopeNote={filters.scopeNote}
            currentQuery={viewQuery}
            onApplyView={(query) => {
              setDraftState(null);
              replacePreservingScroll(query ? `${pathname}?${query}` : pathname);
            }}
            extraChips={
              searchQuery || filters.contextChip ? (
                <>
                  {searchQuery && (
                    <Chip
                      label={tScout("nameChip", { query: searchQuery })}
                      removeLabel={t("clearSearch")}
                      onRemove={() => setDraft("")}
                    />
                  )}
                  {filters.contextChip}
                </>
              ) : undefined
            }
            onClearAll={clearAll}
          />
        </div>
      )}

      {total === 0 && (searchQuery || filters) && (
        <p className="px-4 pb-3 text-sm text-muted">
          {searchQuery && !filters ? t("noMatch", { query: searchQuery }) : tScout("noMatch")}
        </p>
      )}

      <div className="overflow-x-auto border-y border-line">
        <table className="data-table">
          <thead>
            <tr>
              {selectable && (
                <th className="w-10 px-3 py-2 text-start">
                  <span className="sr-only">{t("select")}</span>
                </th>
              )}
              <SortableTh
                label={tFm("player")}
                align="left"
                columnSort="player"
                listSort={listSort}
                listSortDir={listSortDir}
                onSort={() => onColumnSort("player")}
              />
              <SortableTh
                label={t("columns.position")}
                align="left"
                columnSort="position"
                listSort={listSort}
                listSortDir={listSortDir}
                onSort={() => onColumnSort("position")}
              />
              <SortableTh
                label={tFm("age")}
                align="right"
                columnSort="age"
                listSort={listSort}
                listSortDir={listSortDir}
                onSort={() => onColumnSort("age")}
              />
              <SortableTh
                label={t("columns.score")}
                align="right"
                columnSort="score"
                listSort={listSort}
                listSortDir={listSortDir}
                onSort={() => onColumnSort("score")}
              />
              <SortableTh
                label={<span title={t("columns.vsAgeTitle")}>{t("columns.vsAge")}</span>}
                align="right"
                columnSort="vsAge"
                listSort={listSort}
                listSortDir={listSortDir}
                onSort={() => onColumnSort("vsAge")}
              />
              {hasPotential && (
                <SortableTh
                  label={<span title={t("columns.potentialTitle")}>{tFm("potential")}</span>}
                  align="right"
                  columnSort="potential"
                  listSort={listSort}
                  listSortDir={listSortDir}
                  onSort={() => onColumnSort("potential")}
                />
              )}
              {incumbent && (
                <SortableTh
                  label={<span title={tScout("deltaTitle", { name: incumbent.name })}>{tScout("delta")}</span>}
                  align="right"
                  columnSort="delta"
                  listSort={listSort}
                  listSortDir={listSortDir}
                  onSort={() => onColumnSort("delta")}
                />
              )}
              <SortableTh
                label={<span title={t("columns.valueTitle")}>{tFm("value")}</span>}
                align="right"
                columnSort="value"
                listSort={listSort}
                listSortDir={listSortDir}
                onSort={() => onColumnSort("value")}
              />
              <SortableTh
                label={<span title={tScout("wageTitle")}>{tFm("wage")}</span>}
                align="right"
                columnSort="wage"
                listSort={listSort}
                listSortDir={listSortDir}
                onSort={() => onColumnSort("wage")}
              />
              {highlighted.map((key) => (
                <SortableTh
                  key={key}
                  label={attributeLabel(key)}
                  align="right"
                  columnSort={`attr:${key}`}
                  listSort={listSort}
                  listSortDir={listSortDir}
                  onSort={() => onColumnSort(`attr:${key}`)}
                />
              ))}
              {shortlist && (
                <th className="w-10 px-2 py-2">
                  <span className="sr-only">{tScout("shortlistColumn")}</span>
                </th>
              )}
            </tr>
          </thead>
          <tbody>
            {pageItems.map(({ p, score, avg, vsAge, potential, potentialAvg, fee, wage }) => (
              <tr
                key={p.raw.uniqueId}
                data-selected={selectable && selectedIds.includes(p.raw.uniqueId)}
              >
                {selectable && (
                  <td className="px-3 py-2">
                    <input
                      type="checkbox"
                      className="h-4 w-4 cursor-pointer"
                      aria-label={t("selectPlayer", { name: p.raw.player })}
                      checked={selectedIds.includes(p.raw.uniqueId)}
                      onChange={() => onToggleSelect?.(p.raw.uniqueId)}
                    />
                  </td>
                )}
                <td className="px-3 py-2">
                  <div className="flex items-center gap-1 whitespace-nowrap">
                    <PlayerLink id={p.raw.uniqueId} scoring="profile" className="font-semibold hover:text-accent hover:underline">
                      {p.raw.player}
                    </PlayerLink>
                    {!desktop && <NewTabPlayerLink uniqueId={p.raw.uniqueId} name={p.raw.player} />}
                  </div>
                </td>
                <td className="px-3 py-2 text-[13px] text-muted"><Ltr>{p.raw.position}</Ltr></td>
                <td className="px-3 py-2 text-end">{p.raw.age}</td>
                <td className="px-3 py-2 text-end font-bold">
                  <span className="inline-flex items-center justify-end gap-2">
                    <span>
                      <EstimatedMark player={p.raw} />
                      {formatNumber(score, { minimumFractionDigits: 2, maximumFractionDigits: 2 })}
                    </span>
                    <GradeStamp score={avg} label={t("columns.score")} />
                  </span>
                </td>
                <td
                  className={`px-3 py-2 text-end ${
                    vsAge >= 1 ? "font-semibold text-positive" : "text-muted"
                  }`}
                >
                  {formatNumber(vsAge, { style: "percent", maximumFractionDigits: 0 })}
                </td>
                {hasPotential && (
                  <td className="px-3 py-2 text-end font-semibold">
                    {potential === null || potentialAvg === null ? (
                      "–"
                    ) : (
                      <span className="inline-flex items-center justify-end gap-2">
                        {formatNumber(potential, { minimumFractionDigits: 2, maximumFractionDigits: 2 })}
                        <GradeStamp score={potentialAvg} label={tFm("potential")} />
                      </span>
                    )}
                  </td>
                )}
                {incumbent && (
                  <td
                    className={`px-3 py-2 text-end tabular-nums ${avg - incumbent.avg > 0 ? "font-semibold text-positive" : "text-muted"}`}
                  >
                    {formatNumber(avg - incumbent.avg, { signDisplay: "exceptZero", minimumFractionDigits: 1, maximumFractionDigits: 1 })}
                  </td>
                )}
                <td className="whitespace-nowrap px-3 py-2 text-end text-[13px]">
                  <FeeText fee={fee} text={p.raw.transferValueRange} />
                </td>
                <td className="whitespace-nowrap px-3 py-2 text-end text-[13px] text-muted">
                  {wage === null ? <span className="italic">{tScout("unknown")}</span> : <bdi>{p.raw.wage}</bdi>}
                </td>
                {highlighted.map((key) => {
                  const value = getPlayerAttributeValue(p, key);
                  const band = getBandForValue(value, profile.thresholds);
                  return (
                    <td key={key} className="px-2 py-1.5 text-end">
                      <span className="attr" data-band={band}>
                        {value}
                      </span>
                    </td>
                  );
                })}
                {shortlist && (
                  <td className="px-2 py-1 text-center">
                    <ShortlistToggle
                      player={p.raw}
                      on={shortlist.isIn(p.raw.uniqueId)}
                      listName={shortlist.listName}
                      onToggle={() => shortlist.toggle(p.raw)}
                    />
                  </td>
                )}
              </tr>
            ))}
          </tbody>
        </table>
      </div>

      <div className="px-4 py-3">
      <PaginationControls
        page={page}
        pageCount={pageCount}
        pageSize={pageSize}
        totalItems={total}
        showingFrom={showingFrom}
        showingTo={showingTo}
        onPageChange={onPageChange}
        onPageSizeChange={onPageSizeChange}
      />
      </div>
    </div>
  );
}

export default function PlayersListClient(props: Props) {
  const t = useTranslations("players.list");
  return (
    <Suspense
      fallback={
        <div className="px-4 py-6 text-sm text-muted">
          {t("loading")}
        </div>
      }
    >
      <PlayersListClientInner {...props} />
    </Suspense>
  );
}
