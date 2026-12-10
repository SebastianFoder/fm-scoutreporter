//! Tests with LevelDB folders written here (tables, Snappy, logs, MANIFEST) and with one written by
//! Electron itself (tests/fixtures/electron-local-storage).

use std::fs;
use std::path::Path;

use super::leveldb::{self, crc32c, mask};
use super::*;

// --- A small LevelDB writer, enough to build test folders ---

fn put_varint(out: &mut Vec<u8>, mut v: u64) {
    while v >= 0x80 {
        out.push((v as u8) | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

fn put_slice(out: &mut Vec<u8>, s: &[u8]) {
    put_varint(out, s.len() as u64);
    out.extend_from_slice(s);
}

/// A log file of `records`, fragmented over 32 KiB blocks as leveldb does.
fn log_file(records: &[Vec<u8>]) -> Vec<u8> {
    const BLOCK: usize = 32 * 1024;
    let mut out = Vec::new();
    for r in records {
        let mut rest: &[u8] = r;
        let mut first = true;
        loop {
            let left = BLOCK - out.len() % BLOCK;
            if left < 7 {
                out.resize(out.len() + left, 0);
                continue;
            }
            let n = rest.len().min(left - 7);
            let last = n == rest.len();
            let kind = match (first, last) {
                (true, true) => 1u8,
                (true, false) => 2,
                (false, false) => 3,
                (false, true) => 4,
            };
            let (frag, tail) = rest.split_at(n);
            out.extend_from_slice(&mask(crc32c(&[&[kind], frag])).to_le_bytes());
            out.extend_from_slice(&(n as u16).to_le_bytes());
            out.push(kind);
            out.extend_from_slice(frag);
            rest = tail;
            first = false;
            if last {
                break;
            }
        }
    }
    out
}

/// A write batch: puts (`Some`) and deletes (`None`) from sequence `seq` on.
fn batch(seq: u64, ops: &[(Vec<u8>, Option<Vec<u8>>)]) -> Vec<u8> {
    let mut out = seq.to_le_bytes().to_vec();
    out.extend_from_slice(&(ops.len() as u32).to_le_bytes());
    for (k, v) in ops {
        out.push(u8::from(v.is_some()));
        put_slice(&mut out, k);
        if let Some(v) = v {
            put_slice(&mut out, v);
        }
    }
    out
}

fn ikey(user: &[u8], seq: u64, put: bool) -> Vec<u8> {
    let mut k = user.to_vec();
    k.extend_from_slice(&((seq << 8) | u64::from(put)).to_le_bytes());
    k
}

fn block(entries: &[(Vec<u8>, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut restarts = Vec::new();
    let mut prev: &[u8] = &[];
    for (i, (k, v)) in entries.iter().enumerate() {
        let shared = if i % 4 == 0 {
            restarts.push(out.len() as u32);
            0
        } else {
            prev.iter().zip(k).take_while(|(a, b)| a == b).count()
        };
        put_varint(&mut out, shared as u64);
        put_varint(&mut out, (k.len() - shared) as u64);
        put_varint(&mut out, v.len() as u64);
        out.extend_from_slice(&k[shared..]);
        out.extend_from_slice(v);
        prev = k;
    }
    if restarts.is_empty() {
        restarts.push(0);
    }
    for r in &restarts {
        out.extend_from_slice(&r.to_le_bytes());
    }
    out.extend_from_slice(&(restarts.len() as u32).to_le_bytes());
    out
}

/// Append a block with its trailer; returns its handle.
fn put_block(file: &mut Vec<u8>, contents: &[u8], snappy: bool) -> Vec<u8> {
    let (body, kind) = if snappy { (snap::raw::Encoder::new().compress_vec(contents).unwrap(), 1u8) } else { (contents.to_vec(), 0) };
    let mut handle = Vec::new();
    put_varint(&mut handle, file.len() as u64);
    put_varint(&mut handle, body.len() as u64);
    file.extend_from_slice(&body);
    file.push(kind);
    file.extend_from_slice(&mask(crc32c(&[&body, &[kind]])).to_le_bytes());
    handle
}

/// A table of (internal key, value), `per_block` entries per data block.
fn table(entries: &[(Vec<u8>, Vec<u8>)], per_block: usize, snappy: bool) -> Vec<u8> {
    let mut file = Vec::new();
    let mut index = Vec::new();
    for chunk in entries.chunks(per_block) {
        let h = put_block(&mut file, &block(chunk), snappy);
        index.push((chunk.last().unwrap().0.clone(), h));
    }
    let meta = put_block(&mut file, &block(&[]), false);
    let index = put_block(&mut file, &block(&index), false);
    let mut footer = meta;
    footer.extend_from_slice(&index);
    footer.resize(40, 0);
    footer.extend_from_slice(&0xdb47_7524_8b80_fb57u64.to_le_bytes());
    file.extend_from_slice(&footer);
    file
}

/// A version edit: log number, then new and deleted tables.
fn edit(log_number: u64, added: &[u64], deleted: &[u64]) -> Vec<u8> {
    let mut e = Vec::new();
    put_varint(&mut e, 1);
    put_slice(&mut e, b"leveldb.BytewiseComparator");
    put_varint(&mut e, 2);
    put_varint(&mut e, log_number);
    for &n in deleted {
        put_varint(&mut e, 6);
        put_varint(&mut e, 0);
        put_varint(&mut e, n);
    }
    for &n in added {
        put_varint(&mut e, 7);
        put_varint(&mut e, 0);
        put_varint(&mut e, n);
        put_varint(&mut e, 100);
        put_slice(&mut e, b"a");
        put_slice(&mut e, b"z");
    }
    e
}

fn latin1(s: &str) -> Vec<u8> {
    let mut v = vec![1];
    v.extend(s.chars().map(|c| u8::try_from(u32::from(c)).unwrap()));
    v
}

fn utf16(s: &str) -> Vec<u8> {
    let mut v = vec![0];
    v.extend(s.encode_utf16().flat_map(u16::to_le_bytes));
    v
}

fn ls_key(origin: &str, key: &str) -> Vec<u8> {
    let mut k = format!("_{origin}\0").into_bytes();
    k.extend(latin1(key));
    k
}

fn put(origin: &str, key: &str, value: Vec<u8>) -> (Vec<u8>, Option<Vec<u8>>) {
    (ls_key(origin, key), Some(value))
}

fn del(origin: &str, key: &str) -> (Vec<u8>, Option<Vec<u8>>) {
    (ls_key(origin, key), None)
}

fn write(dir: &Path, files: &[(&str, Vec<u8>)]) {
    fs::create_dir_all(dir).unwrap();
    for (name, data) in files {
        fs::write(dir.join(name), data).unwrap();
    }
}

fn items(found: &Found) -> std::collections::BTreeMap<&str, &str> {
    found.items.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect()
}

const APP: &str = APP_ORIGIN;

// --- Tests ---

#[test]
fn reads_a_log_newest_wins_deletes_hide_and_both_encodings() {
    let dir = tempfile::tempdir().unwrap();
    let log = log_file(&[
        batch(1, &[(b"VERSION".to_vec(), Some(b"1".to_vec())), put(APP, "theme", latin1("light")), put(APP, "gone", latin1("x"))]),
        batch(4, &[(b"META:scoutreporter://app".to_vec(), Some(vec![8, 1])), put(APP, "theme", latin1("dark")), del(APP, "gone")]),
        batch(7, &[put(APP, "savedFormations", utf16(r#"[{"name":"Ölçü 4-4-2 中文"}]"#))]),
    ]);
    write(dir.path(), &[("000003.log", log), ("CURRENT", b"MANIFEST-000002\n".to_vec()), ("MANIFEST-000002", log_file(&[edit(3, &[], &[])]))]);
    let found = read(dir.path()).unwrap().unwrap();
    assert_eq!(found.origin, APP);
    let items = items(&found);
    assert_eq!(items.len(), 2, "{items:?}");
    assert_eq!(items["theme"], "dark");
    assert_eq!(items["savedFormations"], r#"[{"name":"Ölçü 4-4-2 中文"}]"#);
}

#[test]
fn reads_tables_with_snappy_and_follows_the_manifest() {
    let dir = tempfile::tempdir().unwrap();
    let big = format!("{{\"profiles\":[{}]}}", vec![r#"{"name":"Winger","weights":{"pace":5,"acceleration":5}}"#; 300].join(","));
    // Table 5 (live): an old theme, the weights and a key deleted later in the log.
    let mut t5: Vec<_> = (0..40).map(|i| (ikey(&ls_key(APP, &format!("k{i:02}")), 10 + i, true), latin1(&format!("v{i}")))).collect();
    t5.push((ikey(&ls_key(APP, "theme"), 2, true), latin1("light")));
    t5.push((ikey(&ls_key(APP, "weightProfiles"), 3, true), latin1(&big)));
    t5.sort();
    // Table 6 (live, newer): deletes k00, puts k01 again.
    let t6 = vec![(ikey(&ls_key(APP, "k00"), 60, false), vec![]), (ikey(&ls_key(APP, "k01"), 61, true), latin1("new"))];
    // Table 4: compacted away (the MANIFEST deletes it) but still on disk; must be ignored.
    let t4 = vec![(ikey(&ls_key(APP, "stale"), 1, true), latin1("old"))];
    // Log 7: theme changes, k02 deleted. Log 2 is older than the MANIFEST's log number: ignored.
    let log7 = log_file(&[batch(70, &[put(APP, "theme", latin1("dark")), del(APP, "k02")])]);
    let log2 = log_file(&[batch(1, &[put(APP, "fromOldLog", latin1("x"))])]);
    let manifest = log_file(&[edit(2, &[4], &[]), edit(7, &[5, 6], &[4])]);
    write(
        dir.path(),
        &[
            ("000004.ldb", table(&t4, 16, false)),
            ("000005.ldb", table(&t5, 7, true)),
            ("000006.ldb", table(&t6, 16, false)),
            ("000002.log", log2),
            ("000007.log", log7),
            ("CURRENT", b"MANIFEST-000003\n".to_vec()),
            ("MANIFEST-000003", manifest),
        ],
    );
    let found = read(dir.path()).unwrap().unwrap();
    let items = items(&found);
    assert_eq!(items["theme"], "dark");
    assert_eq!(items["weightProfiles"], big);
    assert_eq!(items["k01"], "new");
    assert_eq!(items["k39"], "v39");
    for gone in ["k00", "k02", "stale", "fromOldLog"] {
        assert!(!items.contains_key(gone), "{gone}");
    }
    assert_eq!(items.len(), 2 + 38);

    // Without a MANIFEST every file is read (sequence numbers still decide).
    fs::remove_file(dir.path().join("CURRENT")).unwrap();
    let all = read(dir.path()).unwrap().unwrap();
    let all = super::tests::items(&all);
    assert_eq!(all["stale"], "old");
    assert_eq!(all["fromOldLog"], "x");
    assert_eq!(all["theme"], "dark");
}

#[test]
fn log_records_over_block_boundaries_damage_and_a_cut_off_tail() {
    let big: String = (0..100_000).map(|i| char::from(b'a' + (i % 26) as u8)).collect();
    let records = vec![
        batch(1, &[put(APP, "big", latin1(&big))]),
        batch(2, &[put(APP, "after", latin1("1"))]),
        batch(3, &[put(APP, "last", latin1("2"))]),
    ];
    let mut log = log_file(&records);
    let got = leveldb::log_records(&log);
    assert_eq!(got, records);

    // A cut-off last record is dropped, the others are kept.
    log.truncate(log.len() - 3);
    assert_eq!(leveldb::log_records(&log), records[..2]);

    // A bad checksum drops that record (and the rest of its block) only.
    let mut damaged = log_file(&records[1..]);
    damaged[0] ^= 0xff;
    assert!(damaged.len() < 32 * 1024);
    damaged.resize(32 * 1024, 0);
    damaged.extend_from_slice(&log_file(&records[2..]));
    assert_eq!(leveldb::log_records(&damaged), records[2..]);
}

#[test]
fn picks_the_app_origin_else_the_newest_local_server() {
    let dir = tempfile::tempdir().unwrap();
    let old = "http://127.0.0.1:50123";
    let newer = "http://127.0.0.1:61000";
    let web = "https://fm-scoutreporter.com";
    let log = log_file(&[
        batch(1, &[put(old, "theme", latin1("light")), put(old, "a", latin1("1"))]),
        batch(3, &[put(newer, "theme", latin1("dark"))]),
        batch(4, &[put(web, "theme", latin1("web"))]),
        batch(5, &[put(old, "a", latin1("2"))]),
        batch(6, &[put(newer, "savedFormations", latin1("[]")), put(newer, "importedPlayersCsv", latin1("Name,Age")), put(newer, "umami.disabled", latin1("1"))]),
    ]);
    write(dir.path(), &[("000001.log", log.clone())]);
    let found = read(dir.path()).unwrap().unwrap();
    assert_eq!(found.origin, newer);
    assert_eq!(items(&found), [("savedFormations", "[]"), ("theme", "dark")].into());

    // scoutreporter://app wins over any newer origin.
    let app = log_file(&[batch(2, &[put(APP, "theme", latin1("app"))])]);
    write(dir.path(), &[("000002.log", app)]);
    let found = read(dir.path()).unwrap().unwrap();
    assert_eq!(found.origin, APP);
    assert_eq!(items(&found), [("theme", "app")].into());

    // Only other sites: nothing.
    let other = tempfile::tempdir().unwrap();
    write(other.path(), &[("000001.log", log_file(&[batch(1, &[put(web, "theme", latin1("web"))])]))]);
    assert!(read(other.path()).unwrap().is_none());
}

#[test]
fn imports_once_and_never_replaces_what_is_set() {
    let ud = tempfile::tempdir().unwrap();
    let log = log_file(&[batch(1, &[put(APP, "theme", latin1("dark")), put(APP, "bestXiSettings", latin1(r#"{"formation":"4-3-3"}"#))])]);
    write(&folder(ud.path()), &[("000001.log", log)]);
    let mut store = LocalStore::open(ud.path());
    store.set(keys::THEME, "light");
    import_once(ud.path(), &mut store);
    assert_eq!(store.get(keys::THEME), Some("light"));
    assert_eq!(store.get(keys::BEST_XI_SETTINGS), Some(r#"{"formation":"4-3-3"}"#));
    assert!(store.get(keys::ELECTRON_IMPORT).is_some());

    // Saved, and not run again: a key removed since stays removed.
    let mut again = LocalStore::open(ud.path());
    assert_eq!(again.get(keys::BEST_XI_SETTINGS), Some(r#"{"formation":"4-3-3"}"#));
    again.remove(keys::BEST_XI_SETTINGS);
    import_once(ud.path(), &mut again);
    assert_eq!(again.get(keys::BEST_XI_SETTINGS), None);

    // No Electron data: just the marker.
    let fresh = tempfile::tempdir().unwrap();
    let mut store = LocalStore::open(fresh.path());
    import_once(fresh.path(), &mut store);
    assert_eq!(store.keys().collect::<Vec<_>>(), [keys::ELECTRON_IMPORT]);
}

#[test]
fn damaged_files_never_panic() {
    let entries: Vec<_> = (0..50).map(|i| (ikey(&ls_key(APP, &format!("key{i}")), i, true), latin1(&"x".repeat(i as usize * 7)))).collect();
    let tables = [table(&entries, 5, true), table(&entries, 9, false)];
    let log = log_file(&[batch(1, &[put(APP, "a", latin1("1"))]), edit(3, &[1, 2], &[3])]);
    let mut seed = 0x1234_5678_u32;
    let mut rand = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed
    };
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), &[("CURRENT", b"MANIFEST-000002".to_vec())]);
    for original in tables.iter().chain([&log]) {
        for cut in (0..original.len()).step_by(7) {
            leveldb::table_entries(&original[..cut], |_, _| {});
            leveldb::log_records(&original[..cut]);
        }
        for i in 0..2000 {
            let mut d = original.clone();
            for _ in 0..1 + rand() % 4 {
                let at = rand() as usize % d.len();
                d[at] = rand() as u8;
            }
            leveldb::table_entries(&d, |_, _| {});
            leveldb::log_records(&d);
            if i % 10 == 0 {
                // The same bytes as a MANIFEST, a log and a table.
                write(dir.path(), &[("MANIFEST-000002", d.clone()), ("000001.log", d.clone()), ("000002.ldb", d.clone())]);
                let _ = read(dir.path());
            }
        }
    }
    // A missing folder is empty, not an error.
    assert!(read(Path::new("does/not/exist")).unwrap().is_none());
}

/// Local Storage written by Electron 45 (the version the Electron app ships) under
/// scoutreporter://app, made by tests/fixtures/make-electron-local-storage.cjs.
#[test]
fn reads_local_storage_written_by_electron() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/electron-local-storage");
    let found = read(&dir).unwrap().unwrap();
    assert_eq!(found.origin, APP);
    let items = items(&found);
    assert_eq!(items["theme"], "dark");
    assert_eq!(items["savedFormations"], r#"[{"name":"Ölçü 4-4-2 中文 عربي","formation":"4-4-2"}]"#);
    assert_eq!(items["playersShowMyClub"], "0");
    assert!(items["weightProfiles"].starts_with(r#"{"profiles":["#));
    assert!(!items.contains_key("removedKey"));
    assert!(!items.contains_key("importedPlayersCsv"));
    // The fillers are in the table (Snappy blocks), their removal in the log.
    let mut fillers = 0;
    leveldb::table_entries(&fs::read(dir.join("000005.ldb")).unwrap(), |k, v| {
        if k.starts_with(&ls_key(APP, "filler")) {
            fillers += 1;
            assert_eq!(v.len(), 20_001);
        }
    });
    assert_eq!(fillers, 4);
    assert!(!items.keys().any(|k| k.starts_with("filler")));
}

/// The real thing, on demand: `SR_ELECTRON_LS=<folder> cargo test -p scoutreporter-desktop --release
/// -- --ignored --nocapture electron_local_storage_summary`. Prints key names and sizes only.
#[test]
#[ignore]
fn electron_local_storage_summary() {
    let dir = std::env::var("SR_ELECTRON_LS").expect("SR_ELECTRON_LS");
    let entries = leveldb::read_dir(Path::new(&dir)).unwrap();
    let mut origins = std::collections::BTreeMap::<String, usize>::new();
    for key in entries.keys() {
        let origin = split_key(key).map_or_else(|| String::from_utf8_lossy(key.split(|&b| b == 0).next().unwrap_or(key)).into_owned(), |(o, _)| format!("_{o}"));
        *origins.entry(origin).or_default() += 1;
    }
    println!("{} live entries: {origins:?}", entries.len());
    let found = read(Path::new(&dir)).unwrap().expect("no web app items");
    println!("origin {}, {} items", found.origin, found.items.len());
    for (k, v) in &found.items {
        println!("  {k}: {} chars", v.chars().count());
    }
}
