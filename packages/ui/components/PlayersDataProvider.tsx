"use client";

import {
  createContext,
  useCallback,
  useContext,
  useMemo,
  useState,
  type Dispatch,
  type SetStateAction,
} from "react";
import { parsePlayersCsv } from "@scoutreporter/core/parser/csv-parser";
import { groupPlayerAttributes } from "@scoutreporter/core/parser/attribute-grouper";
import { computeDatasetPotentials, type CaModelSet } from "@scoutreporter/core/fm27/potential";
import type { PlayerWithGroups } from "@scoutreporter/core/players";
import type { PlayerAttributes } from "@scoutreporter/core/types/player-attributes";
import {
  isStoredPlayerRecords,
  type CsvOrigin,
  type ImportSource,
  type StoredPlayerRecords,
} from "@scoutreporter/core/storage/stored-records";
import { DEFAULT_CAREER } from "@scoutreporter/core/scouting/dataset";
import { useStoredImport } from "./useStoredImport";

export type { PlayerWithGroups };

type PlayersDataState = {
  csvText: string | null;
  /** Set when the import came from records (a desktop scan) instead of a CSV. */
  source: ImportSource | null;
  /** Where a CSV import came from (file or sample) and its career; null for scans and older imports. */
  origin: CsvOrigin | null;
  players: PlayerWithGroups[];
  /** CA model used for potential projections; null when the import has no CA/PA (Standard view). */
  caModels: CaModelSet | null;
};

/** How a CSV was imported: a file the user chose, or the bundled sample. */
export type CsvImportInfo = { kind: "csv" | "sample"; name: string };

type PlayersDataContextValue = {
  state: PlayersDataState;
  setState: Dispatch<SetStateAction<PlayersDataState>>;
  /**
   * Import a CSV. Resolves false if it could not be persisted (storage blocked or full); the
   * in-memory state is updated either way.
   */
  setCsvText: (csvText: string, info?: CsvImportInfo) => Promise<boolean>;
  /** Import already-parsed records (a desktop scan). Resolves false if they could not be persisted. */
  importRecords: (players: PlayerAttributes[], source: ImportSource) => Promise<boolean>;
  /** Name the career a CSV import belongs to (shortlists are kept per career). */
  setCareer: (career: string) => void;
  clear: () => void;
};

/** IndexedDB key of the player import (also its old localStorage key, migrated on first load). */
export const PLAYERS_STORAGE_KEY = "importedPlayersCsv";
const STORAGE_KEY = PLAYERS_STORAGE_KEY;
/** The oldest imports were kept in sessionStorage under this key. */
const LEGACY_SESSION_KEY = "importedPlayersCsv";
/** localStorage: the CsvOrigin of the current CSV import. */
const ORIGIN_KEY = "importedPlayersOrigin";

const PlayersDataContext = createContext<PlayersDataContextValue | null>(null);

/** Parse a CSV export into the grouped dataset the app works with. */
export function parseAndGroup(csvText: string): Omit<PlayersDataState, "csvText" | "source" | "origin"> {
  return groupRecords(parsePlayersCsv(csvText));
}

/** Group parsed player records (from a CSV or a desktop scan) into the dataset the app works with. */
export function groupRecords(parsed: PlayerAttributes[]): Omit<PlayersDataState, "csvText" | "source" | "origin"> {
  const potentials = computeDatasetPotentials(parsed);
  return {
    players: parsed.map((p) => ({
      raw: p,
      grouped: groupPlayerAttributes(p),
      potential: potentials.byId.get(p.uniqueId) ?? null,
    })),
    caModels: potentials.available ? potentials.models : null,
  };
}

const EMPTY: PlayersDataState = { csvText: null, source: null, origin: null, players: [], caModels: null };

function readOrigin(): CsvOrigin | null {
  try {
    const raw = window.localStorage.getItem(ORIGIN_KEY);
    if (!raw) return null;
    const o = JSON.parse(raw) as Partial<CsvOrigin>;
    if ((o.kind !== "csv" && o.kind !== "sample") || typeof o.name !== "string") return null;
    return {
      kind: o.kind,
      name: o.name,
      importedAt: typeof o.importedAt === "string" ? o.importedAt : "",
      career: typeof o.career === "string" && o.career.trim() ? o.career : DEFAULT_CAREER,
    };
  } catch {
    return null;
  }
}

function writeOrigin(origin: CsvOrigin | null) {
  try {
    if (origin) window.localStorage.setItem(ORIGIN_KEY, JSON.stringify(origin));
    else window.localStorage.removeItem(ORIGIN_KEY);
  } catch {
    // storage blocked: the origin lasts for this visit only
  }
}

/** State for a stored import: CSV text or a records object. Null when it is neither. */
function stateForStored(stored: unknown): PlayersDataState | null {
  if (typeof stored === "string") return { csvText: stored, source: null, origin: readOrigin(), ...parseAndGroup(stored) };
  if (isStoredPlayerRecords(stored)) return { csvText: null, source: stored.source, origin: null, ...groupRecords(stored.players) };
  return null;
}

export function PlayersDataProvider({
  children,
}: {
  children: React.ReactNode;
}) {
  const [state, setState] = useState<PlayersDataState>(EMPTY);

  const { save, remove } = useStoredImport(
    STORAGE_KEY,
    (stored) => {
      try {
        setState(stateForStored(stored) ?? EMPTY);
      } catch {
        setState(EMPTY);
      }
    },
    LEGACY_SESSION_KEY,
  );

  const setCsvText = useCallback(
    (csvText: string, info?: CsvImportInfo) => {
      // A new file of the same career keeps the career name; the sample is its own scope.
      const previous = readOrigin();
      const origin: CsvOrigin = {
        kind: info?.kind ?? "csv",
        name: info?.name ?? "",
        importedAt: new Date().toISOString(),
        career: previous?.career ?? DEFAULT_CAREER,
      };
      writeOrigin(origin);
      setState({ csvText, source: null, origin, ...parseAndGroup(csvText) });
      return save(csvText);
    },
    [save],
  );

  const importRecords = useCallback(
    (players: PlayerAttributes[], source: ImportSource) => {
      setState({ csvText: null, source, origin: null, ...groupRecords(players) });
      const stored: StoredPlayerRecords = { kind: "records", version: 1, source, players };
      return save(stored);
    },
    [save],
  );

  const setCareer = useCallback((career: string) => {
    setState((s) => {
      if (!s.origin) return s;
      const origin = { ...s.origin, career: career.replace(/\s+/g, " ").trim().slice(0, 60) || DEFAULT_CAREER };
      writeOrigin(origin);
      return { ...s, origin };
    });
  }, []);

  const clear = useCallback(() => {
    setState(EMPTY);
    void remove();
  }, [remove]);

  const value = useMemo(
    () => ({ state, setState, setCsvText, importRecords, setCareer, clear }),
    [state, setCsvText, importRecords, setCareer, clear],
  );

  return (
    <PlayersDataContext.Provider value={value}>
      {children}
    </PlayersDataContext.Provider>
  );
}

export function usePlayersData() {
  const ctx = useContext(PlayersDataContext);
  if (!ctx) {
    throw new Error("usePlayersData must be used within PlayersDataProvider");
  }
  return ctx;
}
