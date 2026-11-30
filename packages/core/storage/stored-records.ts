/**
 * Imports that did not come from a CSV: already-parsed records, for example from a desktop scan.
 * They are stored in the import store (IndexedDB) next to, and under the same keys as, CSV imports.
 */
import type { PlayerAttributes } from "@scoutreporter/core/types/player-attributes";
import type { ScanScope } from "@scoutreporter/core/scan/schema";
import type { StaffMember } from "@scoutreporter/core/staff/staff-parser";
import type { StaffAttributeKey } from "@scoutreporter/core/staff/staff-attributes";

/** Where a records import came from, for labels ("Scan of 14 Aug 2027"). */
export interface ImportSource {
  kind: "scan";
  label: string;
  snapshotId?: string;
  scannedAt?: string;
  gameDate?: string | null;
  /** How many the whole scan had, when only part of it was loaded (see LoadScope). */
  total?: number;
  /** Size of FM's search result, when only people from it (plus your club) were loaded. */
  search?: number;
  /** Your club in the save the scan came from (for "show my club" on the staff list). */
  myClub?: string | null;
  /** Only the managed club was loaded from the stored scan. */
  clubOnly?: boolean;
  /**
   * Unique IDs of players your club owns who are out on loan elsewhere. Used by the Players filter
   * and by Squad availability when loading only your club.
   */
  loanedOut?: string[];
  /** "FM27" / "FM26", from the scan. With `manager` and `database`, it names the career. */
  game?: string;
  manager?: string | null;
  database?: string;
  /** The part of the save that the scan itself holds. */
  scanScope?: ScanScope;
  /** The bundled sample scan. */
  sample?: boolean;
  /** False when the game version was not one the reader is verified on. */
  versionOk?: boolean;
}

/**
 * Where a CSV import came from. Stored next to the import (in localStorage), because the import
 * itself is just the CSV text.
 */
export interface CsvOrigin {
  kind: "csv" | "sample";
  /** File name, or the fixture name for the sample. */
  name: string;
  /** ISO time of the import. */
  importedAt: string;
  /**
   * The career this CSV belongs to, named by the user ("Default" until then). FM player IDs repeat
   * across saves, so shortlists are kept per career.
   */
  career: string;
}

export interface StoredPlayerRecords {
  kind: "records";
  version: 1;
  source: ImportSource;
  players: PlayerAttributes[];
}

export interface StoredStaffRecords {
  kind: "records";
  version: 1;
  source: ImportSource;
  staff: StaffMember[];
  columns: StaffAttributeKey[];
}

function isRecords(value: unknown): value is { kind: "records"; version: number; source: ImportSource } {
  const v = value as { kind?: unknown; version?: unknown; source?: unknown } | null;
  return !!v && typeof v === "object" && v.kind === "records" && v.version === 1 && typeof v.source === "object";
}

export function isStoredPlayerRecords(value: unknown): value is StoredPlayerRecords {
  return isRecords(value) && Array.isArray((value as Partial<StoredPlayerRecords>).players);
}

export function isStoredStaffRecords(value: unknown): value is StoredStaffRecords {
  return (
    isRecords(value) &&
    Array.isArray((value as Partial<StoredStaffRecords>).staff) &&
    Array.isArray((value as Partial<StoredStaffRecords>).columns)
  );
}
