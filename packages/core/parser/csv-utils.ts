export type CsvDelimiter = ";" | "," | "\t";

const CANDIDATES: CsvDelimiter[] = [";", ",", "\t"];

/** Strip a leading UTF-8 BOM, which FM exports include. */
export function stripBom(text: string): string {
  return text.charCodeAt(0) === 0xfeff ? text.slice(1) : text;
}

/**
 * Pick the delimiter from the header line. FM26 exports use `;`; FM27 exports use `,`.
 * The header never contains the delimiter as data, so the most frequent candidate wins.
 */
export function detectDelimiter(headerLine: string): CsvDelimiter {
  let best: CsvDelimiter = ";";
  let bestCount = 0;
  for (const d of CANDIDATES) {
    const count = headerLine.split(d).length - 1;
    if (count > bestCount) {
      best = d;
      bestCount = count;
    }
  }
  return best;
}

/**
 * Split one CSV line, honouring double-quoted fields (needed for comma-delimited
 * exports, where values like "AM (R), ST (C)" or "1,234" get quoted).
 */
export function splitCsvLine(line: string, delimiter: CsvDelimiter): string[] {
  if (!line.includes('"')) return line.split(delimiter).map((x) => x.trim());

  // Plain text between quotes and delimiters is copied in slices rather than a character at a time:
  // a full-database import splits millions of cells.
  const QUOTE = 34;
  const delim = delimiter.charCodeAt(0);
  const out: string[] = [];
  let cur = "";
  let from = 0;
  let inQuotes = false;
  for (let i = 0; i < line.length; i += 1) {
    const ch = line.charCodeAt(i);
    if (inQuotes) {
      if (ch === QUOTE) {
        cur += line.slice(from, i);
        if (line.charCodeAt(i + 1) === QUOTE) {
          cur += '"';
          i += 1;
        } else {
          inQuotes = false;
        }
        from = i + 1;
      }
    } else if (ch === QUOTE) {
      cur += line.slice(from, i);
      inQuotes = true;
      from = i + 1;
    } else if (ch === delim) {
      out.push((cur + line.slice(from, i)).trim());
      cur = "";
      from = i + 1;
    }
  }
  out.push((cur + line.slice(from)).trim());
  return out;
}

/** Non-empty, trimmed lines of a CSV document with the BOM removed. */
export function csvLines(csv: string): string[] {
  return stripBom(csv)
    .split(/\r?\n/)
    .map((l) => l.trim())
    .filter((l) => l.length > 0);
}
