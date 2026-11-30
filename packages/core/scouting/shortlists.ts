import type { PlayerAttributes } from "../types/player-attributes";

/**
 * Named shortlists and saved views, kept in this browser (or the desktop app) only.
 *
 * A shortlist belongs to one dataset scope (a career, the sample, ...; see dataset.ts): FM player
 * IDs repeat across saves, so an entry is only matched to players of the same scope. Each entry
 * keeps a copy of what it last saw, so a player missing from new data still shows who they were.
 */

export type EntryStatus = "watching" | "compare" | "passed";
export const ENTRY_STATUSES: EntryStatus[] = ["watching", "compare", "passed"];

export interface EntrySnapshot {
  name: string;
  position: string;
  age: number;
  fee: string | null;
  wage: string | null;
  /** Confirmed free agent (scans only). */
  freeAgent?: boolean;
}

export interface ShortlistEntry {
  /** FM Unique ID, within the list's scope. */
  id: string;
  addedAt: string;
  status: EntryStatus;
  note: string;
  snapshot: EntrySnapshot;
  /** When the player was last in the loaded data (the data's own time where known). */
  lastSeenAt: string;
}

export interface Shortlist {
  id: string;
  name: string;
  scope: string;
  /** The scope's name when the list was made, to tell lists of other careers apart. */
  scopeLabel: string;
  createdAt: string;
  entries: ShortlistEntry[];
}

export interface SavedView {
  id: string;
  name: string;
  /** The Players URL query it restores (criteria, sort, search, scoring profile). */
  query: string;
  createdAt: string;
}

export interface ScoutingStore {
  version: 1;
  shortlists: Shortlist[];
  views: SavedView[];
  /** The list the Players screen adds to, per scope. */
  active: Record<string, string>;
}

export const EMPTY_STORE: ScoutingStore = { version: 1, shortlists: [], views: [], active: {} };

const isObj = (v: unknown): v is Record<string, unknown> => typeof v === "object" && v !== null && !Array.isArray(v);
const str = (v: unknown, fallback = ""): string => (typeof v === "string" ? v : fallback);

function parseEntry(v: unknown): ShortlistEntry | null {
  if (!isObj(v) || typeof v.id !== "string" || !v.id) return null;
  const s = isObj(v.snapshot) ? v.snapshot : {};
  const status = (["watching", "compare", "passed"] as const).find((x) => x === v.status) ?? "watching";
  return {
    id: v.id,
    addedAt: str(v.addedAt),
    status,
    note: str(v.note),
    snapshot: {
      name: str(s.name, v.id),
      position: str(s.position),
      age: typeof s.age === "number" ? s.age : 0,
      fee: typeof s.fee === "string" ? s.fee : null,
      wage: typeof s.wage === "string" ? s.wage : null,
      ...(s.freeAgent === true && { freeAgent: true }),
    },
    lastSeenAt: str(v.lastSeenAt),
  };
}

/** A stored value as a store; anything unreadable is dropped rather than failing the page. */
export function parseStore(raw: unknown): ScoutingStore {
  if (!isObj(raw) || raw.version !== 1) return EMPTY_STORE;
  const shortlists = (Array.isArray(raw.shortlists) ? raw.shortlists : []).flatMap((l): Shortlist[] => {
    if (!isObj(l) || typeof l.id !== "string" || typeof l.scope !== "string") return [];
    const seen = new Set<string>();
    const entries = (Array.isArray(l.entries) ? l.entries : [])
      .map(parseEntry)
      .filter((e): e is ShortlistEntry => e !== null && !seen.has(e.id) && Boolean(seen.add(e.id)));
    return [{ id: l.id, name: str(l.name, "Shortlist"), scope: l.scope, scopeLabel: str(l.scopeLabel), createdAt: str(l.createdAt), entries }];
  });
  const views = (Array.isArray(raw.views) ? raw.views : []).flatMap((v): SavedView[] =>
    isObj(v) && typeof v.id === "string" && typeof v.query === "string"
      ? [{ id: v.id, name: str(v.name, "View"), query: v.query, createdAt: str(v.createdAt) }]
      : [],
  );
  const active: Record<string, string> = {};
  if (isObj(raw.active)) for (const [k, v] of Object.entries(raw.active)) if (typeof v === "string") active[k] = v;
  return { version: 1, shortlists, views, active };
}

export function snapshotOf(p: PlayerAttributes): EntrySnapshot {
  return {
    name: p.player,
    position: p.position,
    age: p.age,
    fee: p.transferValueRange,
    wage: p.wage,
    ...(p.freeAgent && { freeAgent: true }),
  };
}

let counter = 0;
export function newId(prefix: string): string {
  counter = (counter + 1) % 1e6;
  return `${prefix}_${Date.now().toString(36)}${counter.toString(36)}${Math.random().toString(36).slice(2, 6)}`;
}

export function createShortlist(store: ScoutingStore, name: string, scope: string, scopeLabel: string, now: string): [ScoutingStore, Shortlist] {
  const list: Shortlist = { id: newId("sl"), name: name.trim() || "Shortlist", scope, scopeLabel, createdAt: now, entries: [] };
  return [{ ...store, shortlists: [...store.shortlists, list], active: { ...store.active, [scope]: list.id } }, list];
}

function mapList(store: ScoutingStore, id: string, f: (l: Shortlist) => Shortlist): ScoutingStore {
  return { ...store, shortlists: store.shortlists.map((l) => (l.id === id ? f(l) : l)) };
}

export function renameShortlist(store: ScoutingStore, id: string, name: string): ScoutingStore {
  return mapList(store, id, (l) => ({ ...l, name: name.trim() || l.name }));
}

export function deleteShortlist(store: ScoutingStore, id: string): ScoutingStore {
  return { ...store, shortlists: store.shortlists.filter((l) => l.id !== id) };
}

/** Add a player; a player already on the list keeps their note and status. */
export function addToShortlist(store: ScoutingStore, listId: string, p: PlayerAttributes, seenAt: string, now: string): ScoutingStore {
  return mapList(store, listId, (l) =>
    l.entries.some((e) => e.id === p.uniqueId)
      ? l
      : {
          ...l,
          entries: [...l.entries, { id: p.uniqueId, addedAt: now, status: "watching", note: "", snapshot: snapshotOf(p), lastSeenAt: seenAt }],
        },
  );
}

export function removeFromShortlist(store: ScoutingStore, listId: string, playerId: string): ScoutingStore {
  return mapList(store, listId, (l) => ({ ...l, entries: l.entries.filter((e) => e.id !== playerId) }));
}

export function updateEntry(
  store: ScoutingStore,
  listId: string,
  playerId: string,
  patch: Partial<Pick<ShortlistEntry, "status" | "note">>,
): ScoutingStore {
  return mapList(store, listId, (l) => ({ ...l, entries: l.entries.map((e) => (e.id === playerId ? { ...e, ...patch } : e)) }));
}

/**
 * Refresh the entries of `scope`'s lists from the loaded players: a fresh snapshot and last-seen
 * time for everyone present. Players not in the data keep what they had. Returns the same store
 * object when nothing changed, so callers can skip a write.
 */
export function refreshSeen(store: ScoutingStore, scope: string, byId: Map<string, PlayerAttributes>, seenAt: string): ScoutingStore {
  let changed = false;
  const shortlists = store.shortlists.map((l) => {
    if (l.scope !== scope) return l;
    let listChanged = false;
    const entries = l.entries.map((e) => {
      const p = byId.get(e.id);
      if (!p) return e;
      const snapshot = snapshotOf(p);
      if (e.lastSeenAt === seenAt && JSON.stringify(snapshot) === JSON.stringify(e.snapshot)) return e;
      listChanged = true;
      return { ...e, snapshot, lastSeenAt: seenAt };
    });
    if (!listChanged) return l;
    changed = true;
    return { ...l, entries };
  });
  return changed ? { ...store, shortlists } : store;
}

export type ResolvedEntry<P> = ShortlistEntry & { player: P | null };

/** A list's entries with the loaded player for each; null when the player is not in the data (or the list is another scope's). */
export function resolveEntries<P>(list: Shortlist, scope: string, byId: Map<string, P>): ResolvedEntry<P>[] {
  const same = list.scope === scope;
  return list.entries.map((e) => ({ ...e, player: same ? (byId.get(e.id) ?? null) : null }));
}

export function saveView(store: ScoutingStore, name: string, query: string, now: string): [ScoutingStore, SavedView] {
  const clean = name.trim() || "View";
  const existing = store.views.find((v) => v.name.toLowerCase() === clean.toLowerCase());
  if (existing) {
    const updated = { ...existing, query };
    return [{ ...store, views: store.views.map((v) => (v.id === existing.id ? updated : v)) }, updated];
  }
  const view: SavedView = { id: newId("view"), name: clean, query, createdAt: now };
  return [{ ...store, views: [...store.views, view] }, view];
}

export function deleteView(store: ScoutingStore, id: string): ScoutingStore {
  return { ...store, views: store.views.filter((v) => v.id !== id) };
}

export function setActiveShortlist(store: ScoutingStore, scope: string, id: string): ScoutingStore {
  return store.active[scope] === id ? store : { ...store, active: { ...store.active, [scope]: id } };
}

/** The list to add to in `scope`: the chosen one, else the first of the scope. */
export function activeShortlist(store: ScoutingStore, scope: string): Shortlist | null {
  const inScope = store.shortlists.filter((l) => l.scope === scope);
  return inScope.find((l) => l.id === store.active[scope]) ?? inScope[0] ?? null;
}
