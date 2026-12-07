//! CSV helpers shared by the player, squad and staff parsers (port of parser/csv-utils.ts).

use crate::util::js_trim;
use std::borrow::Cow;

/// `;` (FM26), `,` (FM27) or tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CsvDelimiter {
    Semicolon,
    Comma,
    Tab,
}

impl CsvDelimiter {
    pub const fn as_char(self) -> char {
        match self {
            CsvDelimiter::Semicolon => ';',
            CsvDelimiter::Comma => ',',
            CsvDelimiter::Tab => '\t',
        }
    }

    #[inline]
    pub const fn as_byte(self) -> u8 {
        self.as_char() as u8
    }
}

const CANDIDATES: [CsvDelimiter; 3] = [CsvDelimiter::Semicolon, CsvDelimiter::Comma, CsvDelimiter::Tab];

/// Strip a leading UTF-8 BOM, which FM exports include.
pub fn strip_bom(text: &str) -> &str {
    text.strip_prefix('\u{feff}').unwrap_or(text)
}

/// Pick the delimiter from the header line. FM26 exports use `;`; FM27 exports use `,`. The header
/// never contains the delimiter as data, so the most frequent candidate wins.
pub fn detect_delimiter(header_line: &str) -> CsvDelimiter {
    let mut best = CsvDelimiter::Semicolon;
    let mut best_count = 0;
    for d in CANDIDATES {
        let count = header_line.bytes().filter(|&b| b == d.as_byte()).count();
        if count > best_count {
            best = d;
            best_count = count;
        }
    }
    best
}

/// Split one CSV line into `out` (cleared first), honouring double-quoted fields (needed for
/// comma-delimited exports, where values like "AM (R), ST (C)" or "1,234" get quoted). Cells are
/// trimmed. Unquoted cells borrow from the line.
pub fn split_csv_line_into<'a>(line: &'a str, delimiter: CsvDelimiter, out: &mut Vec<Cow<'a, str>>) {
    out.clear();
    let delim = delimiter.as_byte();
    if !line.contains('"') {
        for cell in line.split(delimiter.as_char()) {
            out.push(Cow::Borrowed(js_trim(cell)));
        }
        return;
    }
    let bytes = line.as_bytes();
    let mut cur = String::new();
    let mut quoted = false; // the current cell had a quote, so `cur` holds part of it
    let mut from = 0;
    let mut in_quotes = false;
    let mut i = 0;
    while i < bytes.len() {
        let ch = bytes[i];
        if in_quotes {
            if ch == b'"' {
                cur.push_str(&line[from..i]);
                if bytes.get(i + 1) == Some(&b'"') {
                    cur.push('"');
                    i += 1;
                } else {
                    in_quotes = false;
                }
                from = i + 1;
            }
        } else if ch == b'"' {
            cur.push_str(&line[from..i]);
            quoted = true;
            in_quotes = true;
            from = i + 1;
        } else if ch == delim {
            push_cell(out, line, &mut cur, quoted, from, i);
            quoted = false;
            from = i + 1;
        }
        i += 1;
    }
    push_cell(out, line, &mut cur, quoted, from, bytes.len());
}

fn push_cell<'a>(out: &mut Vec<Cow<'a, str>>, line: &'a str, cur: &mut String, quoted: bool, from: usize, to: usize) {
    if quoted {
        cur.push_str(&line[from..to]);
        let t = js_trim(cur);
        out.push(Cow::Owned(t.to_string()));
        cur.clear();
    } else {
        out.push(Cow::Borrowed(js_trim(&line[from..to])));
    }
}

/// Split one CSV line (see [`split_csv_line_into`]).
pub fn split_csv_line(line: &str, delimiter: CsvDelimiter) -> Vec<String> {
    let mut out = Vec::new();
    split_csv_line_into(line, delimiter, &mut out);
    out.into_iter().map(Cow::into_owned).collect()
}

/// Non-empty, trimmed lines of a CSV document with the BOM removed.
pub fn csv_lines(csv: &str) -> impl Iterator<Item = &str> {
    strip_bom(csv).split('\n').map(js_trim).filter(|l| !l.is_empty())
}
