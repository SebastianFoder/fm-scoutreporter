//! A minimal, read-only LevelDB reader: every live key and value in a database folder, as Chromium
//! keeps Local Storage. It opens files for reading only and never takes the `LOCK`, so it works
//! while Electron runs and cannot change anything.
//!
//! What it reads (see leveldb's doc/table_format.md and doc/log_format.md):
//! - `CURRENT` names the MANIFEST; its version edits list the live tables (`.ldb`, `.sst`) and the
//!   oldest log still needed. Without a readable MANIFEST every table and log in the folder is read.
//! - Tables: footer, index block, data blocks (uncompressed or Snappy), prefix-compressed entries.
//! - Logs (`.log`): 32 KiB blocks of checksummed records holding write batches (puts and deletes).
//!
//! Each entry carries a sequence number; the newest one per key wins, and a delete hides the key.
//! Damaged records and blocks (bad checksum, cut off) are skipped, as leveldb does when not
//! paranoid. Nothing here panics on bad input (release builds abort on panic).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::io;
use std::path::Path;

/// Live keys with their newest value and its sequence number.
pub type Entries = BTreeMap<Vec<u8>, (u64, Vec<u8>)>;

/// Every live key in the database at `dir`. A missing folder reads as empty.
pub fn read_dir(dir: &Path) -> io::Result<Entries> {
    // Electron may compact while we read (a table or log can vanish between listing and reading):
    // read again once from the new MANIFEST.
    match read_once(dir) {
        Err(e) if e.kind() == io::ErrorKind::NotFound && dir.is_dir() => read_once(dir),
        r => r,
    }
}

fn read_once(dir: &Path) -> io::Result<Entries> {
    let listing = match fs::read_dir(dir) {
        Ok(l) => l,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Entries::new()),
        Err(e) => return Err(e),
    };
    let mut tables = Vec::new();
    let mut logs = Vec::new();
    for entry in listing {
        let name = entry?.file_name();
        let Some(name) = name.to_str() else { continue };
        let Some((stem, ext)) = name.split_once('.') else { continue };
        let Ok(number) = stem.parse::<u64>() else { continue };
        match ext {
            "ldb" | "sst" => tables.push((number, name.to_string())),
            "log" => logs.push((number, name.to_string())),
            _ => {}
        }
    }
    if let Some(m) = manifest(dir) {
        tables.retain(|(n, _)| m.tables.contains(n));
        logs.retain(|(n, _)| *n >= m.log_number || (m.prev_log_number != 0 && *n == m.prev_log_number));
    }
    let mut merge = Merge::default();
    for (_, name) in &tables {
        table_entries(&fs::read(dir.join(name))?, |key, value| merge.internal(key, value));
    }
    logs.sort();
    for (_, name) in &logs {
        for record in log_records(&fs::read(dir.join(name))?) {
            write_batch(&record, &mut merge);
        }
    }
    Ok(merge.live())
}

/// Newest entry per user key; `None` is a delete.
#[derive(Default)]
struct Merge {
    map: HashMap<Vec<u8>, (u64, Option<Vec<u8>>)>,
}

impl Merge {
    fn put(&mut self, key: &[u8], seq: u64, value: Option<&[u8]>) {
        match self.map.get_mut(key) {
            Some(old) if old.0 > seq => {}
            Some(old) => *old = (seq, value.map(<[u8]>::to_vec)),
            None => {
                self.map.insert(key.to_vec(), (seq, value.map(<[u8]>::to_vec)));
            }
        }
    }

    /// A table entry: the user key, then 8 bytes of (sequence << 8 | type), type 1 a value, 0 a delete.
    fn internal(&mut self, key: &[u8], value: &[u8]) {
        let Some(split) = key.len().checked_sub(8) else { return };
        let (user, tag) = key.split_at(split);
        let tag = u64::from_le_bytes(tag.try_into().unwrap_or_default());
        match tag & 0xff {
            1 => self.put(user, tag >> 8, Some(value)),
            0 => self.put(user, tag >> 8, None),
            _ => {}
        }
    }

    fn live(self) -> Entries {
        self.map.into_iter().filter_map(|(k, (seq, v))| Some((k, (seq, v?)))).collect()
    }
}

/// A write batch from a log: sequence (8 bytes), count (4), then per entry a type byte, the key and
/// for puts the value (both length-prefixed). Entries take consecutive sequence numbers.
fn write_batch(b: &[u8], merge: &mut Merge) {
    let Some(head) = b.get(..12) else { return };
    let mut seq = u64::from_le_bytes(head[..8].try_into().unwrap_or_default());
    let mut pos = 12;
    while pos < b.len() {
        let kind = b[pos];
        pos += 1;
        let Some(key) = slice(b, &mut pos) else { return };
        match kind {
            1 => {
                let Some(value) = slice(b, &mut pos) else { return };
                merge.put(key, seq, Some(value));
            }
            0 => merge.put(key, seq, None),
            _ => return,
        }
        seq += 1;
    }
}

// --- Log files (also the MANIFEST) ---

const LOG_BLOCK: usize = 32 * 1024;
const LOG_HEADER: usize = 7;

/// The records of a log file, fragments joined. A damaged record drops the rest of its block.
pub(crate) fn log_records(data: &[u8]) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    let mut pending: Option<Vec<u8>> = None;
    let mut pos = 0;
    while pos < data.len() {
        let block_end = (pos / LOG_BLOCK + 1) * LOG_BLOCK;
        if block_end - pos < LOG_HEADER {
            pos = block_end;
            continue;
        }
        let Some(h) = data.get(pos..pos + LOG_HEADER) else { break };
        let crc = u32::from_le_bytes([h[0], h[1], h[2], h[3]]);
        let len = u16::from_le_bytes([h[4], h[5]]) as usize;
        let kind = h[6];
        let start = pos + LOG_HEADER;
        let end = start + len;
        if kind == 0 && len == 0 {
            // Zero padding (preallocated space): nothing more in this block.
            pos = block_end;
            continue;
        }
        if end > block_end.min(data.len()) {
            if end > data.len() {
                break; // cut off at the end of the file (a write in progress)
            }
            pending = None;
            pos = block_end;
            continue;
        }
        let payload = &data[start..end];
        if unmask(crc) != crc32c(&[&[kind], payload]) {
            pending = None;
            pos = block_end;
            continue;
        }
        pos = end;
        match kind {
            1 => {
                pending = None;
                out.push(payload.to_vec());
            }
            2 => pending = Some(payload.to_vec()),
            3 => {
                if let Some(p) = &mut pending {
                    p.extend_from_slice(payload);
                }
            }
            4 => {
                if let Some(mut p) = pending.take() {
                    p.extend_from_slice(payload);
                    out.push(p);
                }
            }
            _ => pending = None,
        }
    }
    out
}

// --- MANIFEST ---

struct Manifest {
    tables: BTreeSet<u64>,
    log_number: u64,
    prev_log_number: u64,
}

/// The live tables and logs from the MANIFEST that `CURRENT` names; None when unreadable.
fn manifest(dir: &Path) -> Option<Manifest> {
    let current = fs::read_to_string(dir.join("CURRENT")).ok()?;
    let name = current.trim_end();
    if !name.starts_with("MANIFEST-") || name.contains(['/', '\\']) {
        return None;
    }
    let data = fs::read(dir.join(name)).ok()?;
    let mut m = Manifest { tables: BTreeSet::new(), log_number: 0, prev_log_number: 0 };
    let mut edits = 0;
    for record in log_records(&data) {
        let mut added = Vec::new();
        let mut deleted = Vec::new();
        version_edit(&record, &mut m, &mut added, &mut deleted)?;
        for n in deleted {
            m.tables.remove(&n);
        }
        m.tables.extend(added);
        edits += 1;
    }
    (edits > 0).then_some(m)
}

/// One version edit: tagged fields (leveldb's version_edit.cc).
fn version_edit(b: &[u8], m: &mut Manifest, added: &mut Vec<u64>, deleted: &mut Vec<u64>) -> Option<()> {
    let mut pos = 0;
    while pos < b.len() {
        match varint(b, &mut pos)? {
            1 => {
                slice(b, &mut pos)?; // comparator
            }
            2 => m.log_number = varint(b, &mut pos)?,
            3 | 4 => {
                varint(b, &mut pos)?; // next file number, last sequence
            }
            5 => {
                varint(b, &mut pos)?; // compact pointer: level, key
                slice(b, &mut pos)?;
            }
            6 => {
                varint(b, &mut pos)?; // level
                deleted.push(varint(b, &mut pos)?);
            }
            7 => {
                varint(b, &mut pos)?; // level
                added.push(varint(b, &mut pos)?);
                varint(b, &mut pos)?; // size
                slice(b, &mut pos)?; // smallest key
                slice(b, &mut pos)?; // largest key
            }
            9 => m.prev_log_number = varint(b, &mut pos)?,
            _ => return None,
        }
    }
    Some(())
}

// --- Tables ---

const TABLE_MAGIC: u64 = 0xdb47_7524_8b80_fb57;
const FOOTER: usize = 48;

/// Calls `f` with every (internal key, value) in a table. Damaged blocks are skipped.
pub(crate) fn table_entries(data: &[u8], mut f: impl FnMut(&[u8], &[u8])) {
    let Some(footer) = data.len().checked_sub(FOOTER).and_then(|at| data.get(at..)) else { return };
    if u64::from_le_bytes(footer[40..48].try_into().unwrap_or_default()) != TABLE_MAGIC {
        return;
    }
    let mut pos = 0;
    let (Some(_meta), Some(index)) = (handle(footer, &mut pos), handle(footer, &mut pos)) else { return };
    let Some(index) = block(data, index) else { return };
    block_entries(&index, |_, h| {
        let mut p = 0;
        if let Some(b) = handle(h, &mut p).and_then(|h| block(data, h)) {
            block_entries(&b, &mut f);
        }
    });
}

/// A block handle: offset and size.
fn handle(b: &[u8], pos: &mut usize) -> Option<(usize, usize)> {
    let offset = usize::try_from(varint(b, pos)?).ok()?;
    let size = usize::try_from(varint(b, pos)?).ok()?;
    Some((offset, size))
}

/// A block's contents, checksum checked and uncompressed.
fn block(data: &[u8], (offset, size): (usize, usize)) -> Option<Vec<u8>> {
    let end = offset.checked_add(size)?;
    let raw = data.get(offset..end)?;
    let trailer = data.get(end..end.checked_add(5)?)?;
    let crc = u32::from_le_bytes([trailer[1], trailer[2], trailer[3], trailer[4]]);
    if unmask(crc) != crc32c(&[raw, &trailer[..1]]) {
        return None;
    }
    match trailer[0] {
        0 => Some(raw.to_vec()),
        1 => snap::raw::Decoder::new().decompress_vec(raw).ok(),
        _ => None,
    }
}

/// The entries of a block: shared key length, unshared length, value length, key suffix, value;
/// then restart offsets and their count (4 bytes each).
fn block_entries(b: &[u8], mut f: impl FnMut(&[u8], &[u8])) {
    let Some(count_at) = b.len().checked_sub(4) else { return };
    let restarts = u32::from_le_bytes(b[count_at..].try_into().unwrap_or_default()) as usize;
    let Some(end) = restarts.checked_mul(4).and_then(|r| count_at.checked_sub(r)) else { return };
    let mut key: Vec<u8> = Vec::new();
    let mut pos = 0;
    while pos < end {
        let (Some(shared), Some(unshared), Some(value_len)) =
            (varint(b, &mut pos), varint(b, &mut pos), varint(b, &mut pos))
        else {
            return;
        };
        let (shared, unshared, value_len) = (shared as usize, unshared as usize, value_len as usize);
        if shared > key.len() {
            return;
        }
        let Some(suffix) = pos.checked_add(unshared).filter(|&e| e <= end).map(|e| &b[pos..e]) else { return };
        pos += unshared;
        let Some(value) = pos.checked_add(value_len).filter(|&e| e <= end).map(|e| &b[pos..e]) else { return };
        pos += value_len;
        key.truncate(shared);
        key.extend_from_slice(suffix);
        f(&key, value);
    }
}

// --- Encoding helpers ---

fn varint(b: &[u8], pos: &mut usize) -> Option<u64> {
    let mut v = 0u64;
    for shift in (0..64).step_by(7) {
        let byte = *b.get(*pos)?;
        *pos += 1;
        v |= u64::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            return Some(v);
        }
    }
    None
}

/// A length-prefixed byte string.
fn slice<'a>(b: &'a [u8], pos: &mut usize) -> Option<&'a [u8]> {
    let len = usize::try_from(varint(b, pos)?).ok()?;
    let s = b.get(*pos..pos.checked_add(len)?)?;
    *pos += len;
    Some(s)
}

/// leveldb stores checksums masked (rotated, plus a constant).
fn unmask(masked: u32) -> u32 {
    let rot = masked.wrapping_sub(0xa282_ead8);
    rot.rotate_left(15)
}

#[cfg(test)]
pub(crate) fn mask(crc: u32) -> u32 {
    crc.rotate_right(15).wrapping_add(0xa282_ead8)
}

const CRC32C_TABLE: [u32; 256] = {
    let mut table = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 != 0 { 0x82f6_3b78 ^ (c >> 1) } else { c >> 1 };
            k += 1;
        }
        table[i] = c;
        i += 1;
    }
    table
};

/// CRC-32C (Castagnoli) of the parts one after the other.
pub(crate) fn crc32c(parts: &[&[u8]]) -> u32 {
    let mut c = !0u32;
    for part in parts {
        for &byte in *part {
            c = CRC32C_TABLE[((c ^ u32::from(byte)) & 0xff) as usize] ^ (c >> 8);
        }
    }
    !c
}
