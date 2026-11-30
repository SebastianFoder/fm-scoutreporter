"use client";

import { useCallback, useMemo, useSyncExternalStore } from "react";
import { EMPTY_STORE, parseStore, type ScoutingStore } from "@scoutreporter/core/scouting/shortlists";
import { describeDataset, type DatasetInfo } from "@scoutreporter/core/scouting/dataset";
import { usePlayersData } from "@scoutreporter/ui/components/PlayersDataProvider";

/** localStorage key of shortlists and saved views. Nothing here leaves the browser or the app. */
export const SCOUTING_STORAGE_KEY = "scoutReporterScouting";

const listeners = new Set<() => void>();
/** Used while storage is blocked: kept until the page closes. */
let memory: ScoutingStore | null = null;
let cache: { raw: string | null; store: ScoutingStore } | null = null;

function read(): ScoutingStore {
  let raw: string | null;
  try {
    raw = window.localStorage.getItem(SCOUTING_STORAGE_KEY);
  } catch {
    return memory ?? EMPTY_STORE;
  }
  if (cache && cache.raw === raw) return cache.store;
  let store = EMPTY_STORE;
  try {
    store = raw ? parseStore(JSON.parse(raw)) : EMPTY_STORE;
  } catch {
    store = EMPTY_STORE;
  }
  cache = { raw, store };
  return store;
}

function write(store: ScoutingStore) {
  try {
    const raw = JSON.stringify(store);
    window.localStorage.setItem(SCOUTING_STORAGE_KEY, raw);
    cache = { raw, store };
  } catch {
    memory = store;
  }
  listeners.forEach((l) => l());
}

function subscribe(callback: () => void) {
  listeners.add(callback);
  const onStorage = (e: StorageEvent) => {
    if (e.key === SCOUTING_STORAGE_KEY) callback();
  };
  window.addEventListener("storage", onStorage);
  return () => {
    listeners.delete(callback);
    window.removeEventListener("storage", onStorage);
  };
}

/** Shortlists and saved views, shared by every component and kept in step across tabs. */
export function useScoutingStore(): [ScoutingStore, (update: (s: ScoutingStore) => ScoutingStore) => void] {
  const store = useSyncExternalStore(subscribe, read, () => EMPTY_STORE);
  const update = useCallback((f: (s: ScoutingStore) => ScoutingStore) => {
    const current = read();
    const next = f(current);
    if (next !== current) write(next);
  }, []);
  return [store, update];
}

/** What the player import is: its kind, coverage and the scope shortlists are kept under. */
export function useDataset(): DatasetInfo {
  const { state } = usePlayersData();
  return useMemo(
    () => describeDataset(state.players.length, state.source, state.origin),
    [state.players.length, state.source, state.origin],
  );
}

/** The time a dataset's rows were seen: the scan's, the import's, else now. */
export function seenAt(d: DatasetInfo): string {
  return d.takenAt || new Date().toISOString();
}
