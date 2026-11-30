/**
 * Reading a scan database: the meta, the players and staff the screens load (a "load scope", so a
 * 400,000-player database does not have to fit in the window), and rows turned back into the same
 * ScanPlayer / ScanStaff records the JSON scan had.
 */
import type { LoadScope, LoadedScan } from "../../desktop/bridge";
import type { ScanMeta, ScanPersonality, ScanPlayer, ScanStaff } from "../schema";
import {
  HIDDEN_KEYS,
  PERSONALITY_KEYS,
  PLAYER_ATTRIBUTE_KEYS,
  POSITION_KEYS,
  STAFF_ATTRIBUTE_KEYS,
  SCAN_DB_VERSION,
  attrCol,
  hidCol,
  perCol,
  posCol,
} from "./schema";
import { num, str, type SqlDatabase, type SqlRow, type SqlValue } from "./sql";

/** Throws unless `db` is a scan database this version of the app can read. */
export function assertScanDb(db: SqlDatabase) {
  const version = Number((db.prepare("PRAGMA user_version").get() as { user_version: number } | undefined)?.user_version);
  let schema: string | null = null;
  try {
    schema = str((db.prepare("SELECT value FROM meta WHERE key = 'schema'").get() as SqlRow | undefined)?.value);
  } catch {
    // no meta table: not a scan database
  }
  if (schema !== "scoutreporter-scan") throw new Error("Not a Scout Reporter scan database.");
  if (version !== SCAN_DB_VERSION) {
    throw new Error(`Scan database version ${version} is not supported (expected ${SCAN_DB_VERSION}). Scan again.`);
  }
}

export function readScanMeta(db: SqlDatabase): ScanMeta {
  const row = db.prepare("SELECT value FROM meta WHERE key = 'meta'").get() as SqlRow | undefined;
  if (!row) throw new Error("The scan database has no meta.");
  return JSON.parse(String(row.value)) as ScanMeta;
}

export function scanDbCounts(db: SqlDatabase): { players: number; staff: number } {
  const count = (table: string) => Number((db.prepare(`SELECT count(*) AS n FROM ${table}`).get() as SqlRow).n);
  return { players: count("player"), staff: count("staff") };
}

const PLAYER_SELECT = `
SELECT p.*, c.name AS club_name, c.division AS club_division, c.reputation AS club_reputation, oc.name AS owner_name, n.name AS nation_name
FROM player p
LEFT JOIN club c ON c.id = p.club_id
LEFT JOIN club oc ON oc.id = p.owner_club_id
LEFT JOIN nation n ON n.id = p.nation_id`;

const STAFF_SELECT = `
SELECT s.*, c.name AS club_name, c.division AS club_division, c.reputation AS club_reputation, n.name AS nation_name
FROM staff s
LEFT JOIN club c ON c.id = s.club_id
LEFT JOIN nation n ON n.id = s.nation_id`;

/** The non-null columns of `keys` as a map (attributes, hidden, positions). */
function keyed(row: SqlRow, keys: readonly string[], col: (k: string) => string): Record<string, number> {
  const out: Record<string, number> = {};
  for (const k of keys) {
    const v = row[col(k)];
    if (v !== null && v !== undefined) out[k] = Number(v);
  }
  return out;
}

function personFields(row: SqlRow) {
  const personality = {} as ScanPersonality;
  for (const k of PERSONALITY_KEYS) personality[k] = num(row[perCol(k)]);
  const fmNation = num(row.fm_nation_id);
  const clubReputation = num(row.club_reputation);
  return {
    uid: Number(row.uid),
    name: String(row.name),
    birthDate: str(row.birth_date),
    age: num(row.age),
    nationality: str(row.nation_name),
    ...(fmNation !== null && { nationId: fmNation }),
    ...(Number(row.female) === 1 && { female: true }),
    club: str(row.club_name),
    division: str(row.club_division),
    ...(clubReputation !== null && { clubReputation }),
    ...(Number(row.in_search) === 1 && { inSearch: true }),
    ca: Number(row.ca),
    pa: Number(row.pa),
    wage: num(row.wage),
    contractExpires: str(row.contract_expires),
    personality,
    reputation: { current: Number(row.rep_current ?? 0), world: Number(row.rep_world ?? 0) },
  };
}

export function rowToPlayer(row: SqlRow): ScanPlayer {
  const flags = Number(row.transfer_flags ?? 0);
  const owner = str(row.owner_name);
  const teamType = num(row.team_type);
  return {
    ...personFields(row),
    ...(owner !== null && { ownerClub: owner }),
    ...(teamType !== null && { teamType }),
    positions: keyed(row, POSITION_KEYS, posCol),
    foot: { left: Number(row.foot_left ?? 0), right: Number(row.foot_right ?? 0) },
    height: num(row.height),
    value: num(row.value),
    askingPrice: num(row.asking_price),
    transferStatus: {
      listed: (flags & 1) !== 0,
      loanListed: (flags & 2) !== 0,
      notForSale: (flags & 4) !== 0,
      setForRelease: (flags & 8) !== 0,
    },
    attributes: keyed(row, PLAYER_ATTRIBUTE_KEYS, attrCol),
    hidden: keyed(row, HIDDEN_KEYS, hidCol),
  };
}

const list = (v: SqlValue | undefined): number[] =>
  v === null || v === undefined || v === "" ? [] : String(v).split(",").map(Number);

export function rowToStaff(row: SqlRow): ScanStaff {
  const jobId = num(row.job_id);
  return {
    ...personFields(row),
    job: str(row.job),
    ...(jobId !== null && { jobId }),
    preferredJobs: list(row.preferred_jobs),
    jobPreferences: row.job_preferences === null || row.job_preferences === undefined ? null : list(row.job_preferences),
    attributes: keyed(row, STAFF_ATTRIBUTE_KEYS, attrCol),
  };
}

/** Players by uid (any order); missing uids are skipped. */
export function playersByUid(db: SqlDatabase, uids: number[]): ScanPlayer[] {
  if (uids.length === 0) return [];
  const rows = db.prepare(`${PLAYER_SELECT} WHERE p.uid IN (SELECT value FROM json_each(?))`).all(JSON.stringify(uids)) as SqlRow[];
  return rows.map(rowToPlayer);
}

/** Every player (tests and small scans only: a full database does not fit in memory as objects). */
export function allPlayers(db: SqlDatabase): ScanPlayer[] {
  return (db.prepare(`${PLAYER_SELECT} ORDER BY p.uid`).all() as SqlRow[]).map(rowToPlayer);
}

export function allStaff(db: SqlDatabase): ScanStaff[] {
  return (db.prepare(`${STAFF_SELECT} ORDER BY s.uid`).all() as SqlRow[]).map(rowToStaff);
}

/**
 * What the screens get from a scan: your club, plus a pool of other people.
 *
 * The pool is the whole scan, or, with `scope.onlySearch` and a scan that has one, the result of
 * FM's search (the players FM found with the filters on its Player Search screen, such as
 * "Player's interest"; staff likewise). A scan that kept only the search (`meta.scope` "search")
 * is its own pool: everything in it is wanted. A pool that fits under the limit is loaded whole. A bigger
 * one (a full FM database is about 400,000 players) keeps every player at or above `minCa`, plus
 * young players (up to `youngMaxAge`) with a PA of at least `youngMinPa`, best CA first, up to
 * `maxPlayers`; and for staff everyone at or above `staffMinCa`, up to `maxStaff`.
 */
export function loadScan(db: SqlDatabase, scope: LoadScope): LoadedScan {
  const meta = readScanMeta(db);
  const totals = scanDbCounts(db);
  const myClub = meta.myClub;
  const inSearch = (table: string) => Number((db.prepare(`SELECT count(*) AS n FROM ${table} WHERE in_search = 1`).get() as SqlRow).n);
  const searchPlayers = inSearch("player");
  const searchStaff = inSearch("staff");
  const searchScan = meta.scope === "search";
  const source: Omit<LoadedScan, "players" | "staff" | "bySearch"> = {
    meta,
    totalPlayers: totals.players,
    totalStaff: totals.staff,
    searchPlayers,
    searchStaff,
    scope: meta.scope === "club" ? "club" : searchScan ? "search" : "full",
  };

  if (scope.onlyClub || source.scope === "club") {
    if (!myClub) throw new Error("This scan has no managed club.");
    // Match the current club (including loans in) or the contract club (loans out).
    const players = db.prepare(`${PLAYER_SELECT} WHERE c.name = ? OR oc.name = ? ORDER BY p.ca DESC, p.uid`)
      .all(myClub, myClub) as SqlRow[];
    const staff = db.prepare(`${STAFF_SELECT} WHERE c.name = ? ORDER BY s.ca DESC, s.uid`)
      .all(myClub) as SqlRow[];
    return {
      ...source,
      players: players.map(rowToPlayer),
      staff: staff.map(rowToStaff),
      bySearch: { players: false, staff: false },
    };
  }

  /** Your club first, then the pool (cut down by `worthIt` when it is over the limit), best CA first. */
  const load = (select: string, t: string, bySearch: boolean, poolSize: number, limit: number, worthIt: string, worthItParams: SqlValue[]) => {
    const pool = bySearch ? `${t}.in_search = 1` : "1";
    const wanted = poolSize <= limit ? pool : `${pool} AND (${worthIt})`;
    const mine = "(c.name IS NOT NULL AND c.name = ?)";
    return db
      .prepare(`${select} WHERE ${mine} OR (${wanted}) ORDER BY ${mine} DESC, ${t}.ca DESC, ${t}.uid LIMIT ?`)
      .all(myClub, ...(poolSize <= limit ? [] : worthItParams), myClub, limit) as SqlRow[];
  };

  // A search scan holds nothing but the search and your club, so it needs no filter.
  const playersBySearch = (searchScan || scope.onlySearch) && searchPlayers > 0;
  const filterPlayers = playersBySearch && !searchScan;
  const players = load(
    PLAYER_SELECT,
    "p",
    filterPlayers,
    filterPlayers ? searchPlayers : totals.players,
    scope.maxPlayers,
    "p.ca >= ? OR (p.age <= ? AND p.pa >= ?)",
    [scope.minCa, scope.youngMaxAge, scope.youngMinPa],
  ).map(rowToPlayer);

  const staffBySearch = (searchScan || scope.onlySearch) && searchStaff > 0;
  const filterStaff = staffBySearch && !searchScan;
  const staff = load(
    STAFF_SELECT,
    "s",
    filterStaff,
    filterStaff ? searchStaff : totals.staff,
    scope.maxStaff,
    "s.ca >= ?",
    [scope.staffMinCa],
  ).map(rowToStaff);

  return {
    ...source,
    players,
    staff,
    bySearch: { players: playersBySearch, staff: staffBySearch },
  };
}
