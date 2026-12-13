//! Developer tools (`probe-lists`, `probe-find`, `probe-chain`, `probe-peek`): find lists of players
//! in fm.exe's memory, such as the result of the player search screen, by looking for long runs of
//! values that are all player object addresses (pointers, every 8, 16 or 24 bytes) or all player
//! UIDs (every 4 or 8 bytes). Read-only, like the scan. Plain-text output; see REPIN.md for how they
//! were used to find FM's search result.

use std::sync::Mutex;
use std::sync::atomic::{AtomicI32, AtomicUsize, Ordering};

use rustc_hash::{FxHashMap, FxHashSet};

use crate::date::fmt::n0;
use crate::error::{ErrorCode, ScanError};
use crate::mem::{CHUNK_BYTES, MemScan};
use crate::person::Person;
use crate::platform::{self, GameProcess};
use crate::scanner::{DatabaseChoice, ScanResult, ScanScope, Scanner};

/// Console line (Windows line ends, as the C# reader's Console.WriteLine).
macro_rules! say {
    ($($t:tt)*) => {{
        use std::io::Write as _;
        let mut out = std::io::stdout().lock();
        let _ = write!(out, $($t)*);
        let _ = out.write_all(if cfg!(windows) { b"\r\n" } else { b"\n" });
    }};
}

#[derive(Debug, Clone)]
pub struct Run {
    pub address: u64,
    pub kind: &'static str,
    pub stride: i32,
    pub length: i32,
    pub sample: Vec<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Hit {
    pub address: u64,
    pub kind: &'static str,
}

/// A place that leads to a target player: follow a pointer and add an offset, per step.
#[derive(Debug, Clone)]
pub struct Node {
    pub address: u64,
    pub target: usize,
    pub kind: &'static str,
    pub offsets: Vec<i32>,
}

/// Every region of at least 0x40 bytes, read in 32 MB pieces by `threads` threads (each with its own
/// buffer); `f` gets each piece that could be read.
fn for_each_piece(mem: &MemScan, threads: usize, f: impl Fn(u64, &[u8]) + Sync) {
    let regions: Vec<(u64, u64)> = mem.scan_regions.iter().copied().filter(|r| r.1 >= 0x40).collect();
    let next = AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..threads.max(1) {
            s.spawn(|| {
                let mut buf = vec![0u8; CHUNK_BYTES];
                loop {
                    let ri = next.fetch_add(1, Ordering::Relaxed);
                    let Some(&(start, size)) = regions.get(ri) else { break };
                    let mut done = 0u64;
                    while done < size {
                        let n = (CHUNK_BYTES as u64).min(size - done) as usize;
                        let chunk_base = start + done;
                        done += n as u64;
                        if !mem.read_block(chunk_base, &mut buf[..n]) {
                            continue;
                        }
                        f(chunk_base, &buf[..n]);
                    }
                }
            });
        }
    });
}

fn u32_at(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes(b[i..i + 4].try_into().unwrap())
}
fn u64_at(b: &[u8], i: usize) -> u64 {
    u64::from_le_bytes(b[i..i + 8].try_into().unwrap())
}

/// Lists of players. `index_to_uid`: FM's full player list (position to UID), to also find lists of
/// positions in it. None on the first pass.
pub fn lists(game: &GameProcess, scan: &ScanResult, min_length: i32, index_to_uid: Option<&[u32]>) -> Vec<Run> {
    let addr_to_uid = &scan.person_to_uid;
    let uids: FxHashSet<u32> = scan.players.iter().map(|p| p.uid).collect();
    let runs = Mutex::new(Vec::new());
    let mem = MemScan::new(game, false);
    let cpus = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
    for_each_piece(&mem, (cpus as i64 - 1).clamp(1, 6) as usize, |chunk_base, buf| {
        let mut found = Vec::new();
        // Pointers to player objects, every 8/16/24 bytes.
        let slots = buf.len() / 8;
        let ptr_uid: Vec<u32> = (0..slots)
            .map(|j| {
                let v = u64_at(buf, j * 8);
                if v != 0 { addr_to_uid.get(&v).copied().unwrap_or(0) } else { 0 }
            })
            .collect();
        for k in 1..=8 {
            collect(&ptr_uid, k, 8 * k, "pointer", chunk_base, min_length, &mut found, false);
        }
        // UIDs, every 4/8 bytes.
        let words = buf.len() / 4;
        let uid_at: Vec<u32> = (0..words)
            .map(|j| {
                let v = u32_at(buf, j * 4);
                if v > 0 && uids.contains(&v) { v } else { 0 }
            })
            .collect();
        for k in 1..=16 {
            collect(&uid_at, k, 4 * k, "uid", chunk_base, min_length, &mut found, false);
        }
        // Positions in FM's full player list (int32), every 4/8 bytes.
        if let Some(index) = index_to_uid {
            let idx_at: Vec<u32> = (0..words)
                .map(|j| {
                    let v = u32_at(buf, j * 4) as i32;
                    if v > 0 && (v as usize) < index.len() { index[v as usize] } else { 0 }
                })
                .collect();
            for k in 1..=2 {
                collect(&idx_at, k, 4 * k, "index", chunk_base, min_length, &mut found, true);
            }
        }
        runs.lock().unwrap().extend(found);
    });
    let mut runs = runs.into_inner().unwrap();
    runs.sort_by_key(|r| std::cmp::Reverse(r.length));
    runs
}

/// Runs of non-zero entries every `step` slots (each slot `stride_bytes / step` bytes apart).
#[allow(clippy::too_many_arguments)]
fn collect(at: &[u32], step: usize, stride_bytes: usize, kind: &'static str, chunk_base: u64, min_length: i32, runs: &mut Vec<Run>, distinct_only: bool) {
    let slot_bytes = stride_bytes / step;
    for phase in 0..step {
        let (mut run_start, mut len) = (0usize, 0i32);
        let mut j = phase;
        while j <= at.len() {
            let hit = j < at.len() && at[j] != 0;
            if hit {
                if len == 0 {
                    run_start = j;
                }
                len += 1;
                j += step;
                continue;
            }
            if len >= min_length {
                let sample: Vec<u32> = (0..(len as usize).min(5)).map(|s| at[run_start + s * step]).collect();
                // A stride-1 run also shows up as stride 2 and 3 at half/third the length: keep only
                // the finest stride for a run. Small numbers are everywhere: a list of positions must
                // name different players.
                let distinct = !distinct_only || distinct_share(at, run_start, len as usize, step) > 0.95;
                if distinct && (step == 1 || !is_denser(at, run_start, len as usize, step)) {
                    runs.push(Run {
                        address: chunk_base + (run_start * slot_bytes) as u64,
                        kind,
                        stride: stride_bytes as i32,
                        length: len,
                        sample,
                    });
                }
            }
            len = 0;
            j += step;
        }
    }
}

fn distinct_share(at: &[u32], run_start: usize, len: usize, step: usize) -> f64 {
    let n = len.min(5000);
    let seen: FxHashSet<u32> = (0..n).map(|s| at[run_start + s * step]).collect();
    seen.len() as f64 / n as f64
}

/// True when the entries between the run's entries are hits too (a finer stride covers it).
fn is_denser(at: &[u32], run_start: usize, len: usize, step: usize) -> bool {
    let checked = (len - 1).min(50);
    let between = (0..checked).filter(|s| at[run_start + s * step + 1] != 0).count();
    checked > 0 && between * 2 > checked
}

/// The players of a run (all entries).
pub fn entries(mem: &MemScan, r: &Run, index_to_uid: Option<&[u32]>, addr_to_uid: &FxHashMap<u64, u32>) -> Vec<u32> {
    (0..r.length as u64)
        .map(|i| {
            let a = r.address + i * r.stride as u64;
            match r.kind {
                "pointer" => addr_to_uid.get(&mem.ptr(a)).copied().unwrap_or(0),
                "uid" => mem.u32(a),
                _ => {
                    let ix = mem.i32(a);
                    match index_to_uid {
                        Some(idx) if ix >= 0 && (ix as usize) < idx.len() => idx[ix as usize],
                        _ => 0,
                    }
                }
            }
        })
        .collect()
}

/// Every place in memory that refers to one of `targets`: its UID (4 bytes), a pointer to its object
/// or player block, or its position in FM's full player list (4 bytes).
pub fn find(game: &GameProcess, scan: &ScanResult, targets: &[u32], index_to_uid: Option<&[u32]>) -> FxHashMap<u32, Vec<Hit>> {
    let want: FxHashSet<u32> = targets.iter().copied().collect();
    let ptrs: FxHashMap<u64, u32> = scan.person_to_uid.iter().filter(|(_, u)| want.contains(u)).map(|(k, v)| (*k, *v)).collect();
    let mut idx: FxHashMap<i32, u32> = FxHashMap::default();
    if let Some(index) = index_to_uid {
        for (i, u) in index.iter().enumerate().skip(1) {
            if want.contains(u) {
                idx.insert(i as i32, *u);
            }
        }
    }
    let hits: Mutex<FxHashMap<u32, Vec<Hit>>> = Mutex::new(targets.iter().map(|t| (*t, Vec::new())).collect());
    let mem = MemScan::new(game, false);
    for_each_piece(&mem, 6, |chunk_base, buf| {
        let n = buf.len();
        let mut found: Vec<(u32, Hit)> = Vec::new();
        let mut i = 0;
        while i + 4 <= n {
            let v = u32_at(buf, i);
            let at = chunk_base + i as u64;
            if want.contains(&v) {
                found.push((v, Hit { address: at, kind: "uid" }));
            }
            if let Some(&u) = idx.get(&(v as i32))
                && v > 1000
            {
                found.push((u, Hit { address: at, kind: "index" }));
            }
            if (i & 7) == 0
                && i + 8 <= n
                && let Some(&pu) = ptrs.get(&u64_at(buf, i))
            {
                found.push((pu, Hit { address: at, kind: "pointer" }));
            }
            i += 4;
        }
        if !found.is_empty() {
            let mut h = hits.lock().unwrap();
            for (u, hit) in found {
                h.entry(u).or_default().push(hit);
            }
        }
    });
    let mut hits = hits.into_inner().unwrap();
    for list in hits.values_mut() {
        list.sort_by_key(|h| h.address);
    }
    hits
}

/// One level up: every 8-byte value in memory that points at most `window` bytes before a node (the
/// start of an object that holds the node).
pub fn referrers(game: &GameProcess, nodes: &[Node], window: u64, per_node_cap: i32) -> Vec<Node> {
    let mut sorted: Vec<&Node> = nodes.iter().collect();
    sorted.sort_by_key(|n| n.address);
    let addrs: Vec<u64> = sorted.iter().map(|n| n.address).collect();
    if addrs.is_empty() {
        return Vec::new();
    }
    let lo = addrs[0].wrapping_sub(window);
    let hi = addrs[addrs.len() - 1];
    let found = Mutex::new(Vec::new());
    let counts: Vec<AtomicI32> = (0..sorted.len()).map(|_| AtomicI32::new(0)).collect();
    let mem = MemScan::new(game, false);
    for_each_piece(&mem, 6, |chunk_base, buf| {
        let mut mine = Vec::new();
        let mut i = 0;
        while i + 8 <= buf.len() {
            let v = u64_at(buf, i);
            i += 8;
            if v < lo || v > hi {
                continue;
            }
            let mut ix = addrs.partition_point(|&a| a < v);
            while ix < addrs.len() && addrs[ix] - v < window {
                if counts[ix].fetch_add(1, Ordering::Relaxed) + 1 > per_node_cap {
                    ix += 1;
                    continue;
                }
                let node = sorted[ix];
                let mut offsets = Vec::with_capacity(node.offsets.len() + 1);
                offsets.push((addrs[ix] - v) as i32);
                offsets.extend_from_slice(&node.offsets);
                mine.push(Node { address: chunk_base + (i - 8) as u64, target: node.target, kind: node.kind, offsets });
                ix += 1;
            }
        }
        found.lock().unwrap().extend(mine);
    });
    found.into_inner().unwrap()
}

/// The player a list slot leads to, following the node's offsets.
pub fn resolve(mem: &MemScan, slot: u64, kind: &str, offsets: &[i32], index_to_uid: Option<&[u32]>, addr_to_uid: &FxHashMap<u64, u32>) -> u32 {
    let mut a = slot;
    for &off in offsets {
        let ptr = mem.ptr(a);
        if ptr < 0x10000 {
            return 0;
        }
        a = ptr.wrapping_add(off as i64 as u64);
    }
    match kind {
        "uid" => mem.u32(a),
        "pointer" => addr_to_uid.get(&mem.ptr(a)).copied().unwrap_or(0),
        _ => {
            let ix = mem.i32(a);
            match index_to_uid {
                Some(idx) if ix > 0 && (ix as usize) < idx.len() => idx[ix as usize],
                _ => 0,
            }
        }
    }
}

// ---------- the commands ----------

fn arg<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    let i = args.iter().position(|a| a == name)?;
    args.get(i + 1).map(String::as_str)
}

fn open() -> Result<GameProcess, ScanError> {
    let (pid, denied) = platform::find_fm();
    let Some(pid) = pid else {
        return Err(ScanError::new(if denied { ErrorCode::NoAccess } else { ErrorCode::NotRunning }, "Football Manager is not running."));
    };
    GameProcess::open(pid).map_err(|_| ScanError::failed(format!("cannot open fm.exe (pid {pid})")))
}

fn full_scan(game: &GameProcess) -> Result<ScanResult, ScanError> {
    let noop = |_: &str, _: f64| {};
    Scanner::new(game, DatabaseChoice::Both, &noop, ScanScope::Full).run()
}

fn by_uid(result: &ScanResult) -> FxHashMap<u32, &Person> {
    let mut m = FxHashMap::default();
    for p in &result.players {
        m.entry(p.uid).or_insert(p);
    }
    m
}

/// FM's full player list (position to UID): the longest pointer list of 8-byte slots.
fn full_list(mem: &MemScan, result: &ScanResult, runs: &[Run]) -> Option<Vec<u32>> {
    let full = runs.iter().find(|r| r.kind == "pointer" && r.stride == 8)?;
    Some((0..full.length as u64).map(|i| result.person_to_uid.get(&mem.ptr(full.address + i * 8)).copied().unwrap_or(0)).collect())
}

fn age_range(ages: &[i32]) -> Option<String> {
    let (min, max) = (ages.iter().min()?, ages.iter().max()?);
    Some(format!("{min}-{max}"))
}

/// `probe-lists [--min 1000] [--top 40]`: arrays in FM's memory that hold players.
pub fn probe_lists(args: &[String]) -> Result<i32, ScanError> {
    let min: i32 = arg(args, "--min").and_then(|s| s.parse().ok()).unwrap_or(1000);
    let game = open()?;
    let result = full_scan(&game)?;
    let by_uid = by_uid(&result);
    say!("{} players, {} player addresses. Lists with at least {} players:", n0(result.players.len() as i64), n0(result.person_to_uid.len() as i64), n0(min as i64));
    let first = lists(&game, &result, min, None);
    let mem = MemScan::new(&game, false);
    // FM's full player list (the longest pointer list), to look for lists of positions in it.
    let index_to_uid = full_list(&mem, &result, &first);
    let runs = lists(&game, &result, min, index_to_uid.as_deref());
    let top: usize = arg(args, "--top").and_then(|s| s.parse().ok()).unwrap_or(40);
    for r in runs.iter().take(top) {
        let ages: Vec<i32> = entries(&mem, r, index_to_uid.as_deref(), &result.person_to_uid)
            .iter()
            .map(|u| by_uid.get(u).map_or(-1, |p| p.age))
            .filter(|a| *a > 0)
            .collect();
        let range = age_range(&ages).map_or("ages ?".to_string(), |r| format!("ages {r}"));
        let sample = r.sample.iter().map(|u| by_uid.get(u).and_then(|p| p.name.clone()).unwrap_or_else(|| u.to_string())).collect::<Vec<_>>().join(", ");
        say!("  {:>8}  {:<7} every {:>2} bytes  at 0x{:X}  {:<11} {}", n0(r.length as i64), r.kind, r.stride, r.address, range, sample);
    }
    say!("{} lists found.", n0(runs.len() as i64));
    Ok(0)
}

fn parse_uids(args: &[String]) -> Option<Vec<u32>> {
    arg(args, "--uids").unwrap_or("").split(',').filter(|s| !s.is_empty()).map(|s| s.trim().parse().ok()).collect()
}

/// `probe-find --uids 1,2,3,4`: where FM's memory refers to the given players, and evenly spaced
/// places where they appear in order (a table of rows).
pub fn probe_find(args: &[String]) -> Result<i32, ScanError> {
    let Some(targets) = parse_uids(args).filter(|t| t.len() >= 3) else { return Ok(64) };
    let game = open()?;
    let result = full_scan(&game)?;
    let by_uid = by_uid(&result);
    let mem = MemScan::new(&game, false);
    // FM's full player list (position to UID), as in probe-lists.
    let index_to_uid = full_list(&mem, &result, &lists(&game, &result, 300_000, None));
    let hits = find(&game, &result, &targets, index_to_uid.as_deref());
    for t in &targets {
        let h = &hits[t];
        let mut kinds: Vec<(&str, usize)> = Vec::new();
        for x in h {
            match kinds.iter_mut().find(|k| k.0 == x.kind) {
                Some(k) => k.1 += 1,
                None => kinds.push((x.kind, 1)),
            }
        }
        let name = by_uid.get(t).and_then(|p| p.name.clone()).unwrap_or_else(|| "?".to_string());
        say!("{t} ({name}): {} hits ({})", h.len(), kinds.iter().map(|(k, n)| format!("{n} {k}")).collect::<Vec<_>>().join(", "));
    }
    // Rows 1, 2, 3 (and 4) at an even spacing, same kind of reference.
    let a = &hits[&targets[0]];
    let c_set: FxHashSet<(u64, &str)> = hits[&targets[2]].iter().map(|x| (x.address, x.kind)).collect();
    let mut found = 0;
    'outer: for x in a {
        for y in hits[&targets[1]].iter().filter(|y| y.kind == x.kind && y.address > x.address && y.address - x.address <= 4096) {
            let stride = y.address - x.address;
            if !c_set.contains(&(y.address + stride, x.kind)) {
                continue;
            }
            // Walk the table while the entries are players.
            let mut len = 0;
            let mut ages = Vec::new();
            let mut at = x.address;
            while len < 2_000_000 {
                let u = match x.kind {
                    "uid" => mem.u32(at),
                    "pointer" => result.person_to_uid.get(&mem.ptr(at)).copied().unwrap_or(0),
                    _ => {
                        let ix = mem.i32(at);
                        match &index_to_uid {
                            Some(idx) if ix > 0 && (ix as usize) < idx.len() => idx[ix as usize],
                            _ => 0,
                        }
                    }
                };
                let Some(pp) = by_uid.get(&u).filter(|_| u != 0) else { break };
                ages.push(pp.age);
                at += stride;
                len += 1;
            }
            say!("TABLE {} at 0x{:X}, every {stride} bytes: {} players, ages {}", x.kind, x.address, n0(len), age_range(&ages).unwrap_or_else(|| "?".to_string()));
            found += 1;
            if found >= 30 {
                break 'outer;
            }
        }
    }
    if found == 0 {
        say!("No evenly spaced rows found.");
    }
    Ok(0)
}

/// `probe-chain --uids a,b,c,... [--depth 3] [--window 768] [--dump file]`: a list whose slots lead,
/// through one or more objects, to the given players in order (the rows of the player search on
/// screen).
pub fn probe_chain(args: &[String]) -> Result<i32, ScanError> {
    let Some(targets) = parse_uids(args).filter(|t| t.len() >= 4) else { return Ok(64) };
    let depth: i32 = arg(args, "--depth").and_then(|s| s.parse().ok()).unwrap_or(3);
    let window: u64 = arg(args, "--window").and_then(|s| s.parse().ok()).unwrap_or(768);
    let game = open()?;
    let result = full_scan(&game)?;
    let by_uid = by_uid(&result);
    let mem = MemScan::new(&game, false);
    let index_to_uid = full_list(&mem, &result, &lists(&game, &result, 300_000, None));
    // Chains are built from the first four rows, then checked against the rest.
    let seed = &targets[..4];
    let hits = find(&game, &result, seed, index_to_uid.as_deref());
    let mut level: Vec<Node> = Vec::new();
    for (t, uid) in seed.iter().enumerate() {
        for h in &hits[uid] {
            level.push(Node { address: h.address, target: t, kind: h.kind, offsets: Vec::new() });
        }
    }
    let mut tables = 0;
    for lv in 0..=depth {
        let per_row = (0..seed.len()).map(|t| level.iter().filter(|n| n.target == t).count().to_string()).collect::<Vec<_>>().join(", ");
        say!("level {lv}: {} places ({per_row} per row)", n0(level.len() as i64));
        let mut at: FxHashMap<(u64, usize), Vec<&Node>> = FxHashMap::default();
        for n in &level {
            at.entry((n.address, n.target)).or_default().push(n);
        }
        for n0_ in level.iter().filter(|n| n.target == 0) {
            let mut stride: i64 = -256;
            while stride <= 256 {
                let s = stride;
                stride += 8;
                if s == 0 {
                    continue;
                }
                let has = |t: usize| {
                    at.get(&(n0_.address.wrapping_add((s * t as i64) as u64), t))
                        .is_some_and(|list| list.iter().any(|x| x.kind == n0_.kind && x.offsets == n0_.offsets))
                };
                if !has(1) || !has(2) || !has(3) {
                    continue;
                }
                // The remaining rows from the screenshot must follow.
                let matched = targets
                    .iter()
                    .enumerate()
                    .filter(|(t, uid)| {
                        resolve(&mem, n0_.address.wrapping_add((s * *t as i64) as u64), n0_.kind, &n0_.offsets, index_to_uid.as_deref(), &result.person_to_uid) == **uid
                    })
                    .count();
                // Walk forward while slots lead to players.
                let mut uids = Vec::new();
                let mut slot = n0_.address;
                while uids.len() < 2_000_000 {
                    let u = resolve(&mem, slot, n0_.kind, &n0_.offsets, index_to_uid.as_deref(), &result.person_to_uid);
                    if u == 0 || !by_uid.contains_key(&u) {
                        break;
                    }
                    uids.push(u);
                    slot = slot.wrapping_add(s as u64);
                }
                let ages: Vec<i32> = uids.iter().map(|u| by_uid[u].age).filter(|a| *a > 0).collect();
                let distinct: FxHashSet<u32> = uids.iter().copied().collect();
                say!(
                    "LIST at 0x{:X}, slots {s} bytes apart, {} via offsets [{}]: {matched}/{} screenshot rows in order, {} players, {} distinct, ages {}",
                    n0_.address,
                    n0_.kind,
                    n0_.offsets.iter().map(|o| format!("0x{o:X}")).collect::<Vec<_>>().join(","),
                    targets.len(),
                    n0(uids.len() as i64),
                    n0(distinct.len() as i64),
                    age_range(&ages).unwrap_or_else(|| "?".to_string())
                );
                if let Some(dump) = arg(args, "--dump")
                    && matched == targets.len()
                    && uids.len() >= 100
                {
                    let file = format!("{dump}.{tables}.txt");
                    let text: String = uids.iter().map(|u| format!("{u}{}", if cfg!(windows) { "\r\n" } else { "\n" })).collect();
                    let _ = std::fs::write(&file, text);
                    say!("  written to {file}");
                }
                tables += 1;
            }
        }
        if lv == depth {
            break;
        }
        level = referrers(&game, &level, window, 64);
    }
    if tables == 0 {
        say!("No list found that leads to the rows in order.");
    }
    Ok(0)
}

/// `probe-peek --addr 0x1A198CCC040 [--count 8] [--rtti] [--refs]`: 8-byte values at an address, the
/// class name of a vtable, and every place in memory that holds that address (with what surrounds it).
pub fn probe_peek(args: &[String]) -> Result<i32, ScanError> {
    let raw = arg(args, "--addr").unwrap_or("");
    let hex = raw.strip_prefix("0x").or_else(|| raw.strip_prefix("0X")).unwrap_or(raw);
    let addr = u64::from_str_radix(hex, 16).map_err(|_| ScanError::failed("Could not find any recognizable digits."))?;
    let count: u64 = arg(args, "--count").and_then(|s| s.parse().ok()).unwrap_or(8);
    let game = open()?;
    let mem = MemScan::new(&game, false);
    say!("game_plugin 0x{:X}-0x{:X}, GameAssembly 0x{:X}-0x{:X}", mem.gp_base, mem.gp_end, mem.ga_base, mem.ga_end);
    for i in 0..count {
        say!("  0x{:X}: 0x{:X}", addr + i * 8, mem.ptr(addr + i * 8));
    }
    if args.iter().any(|a| a == "--rtti") {
        // addr is a vtable: [vtable - 8] is MSVC's complete object locator, which names the class.
        let meta = mem.ptr(addr.wrapping_sub(8));
        let td = mem.gp_base.wrapping_add(mem.u32(meta + 12) as u64);
        say!(
            "locator 0x{meta:X}: signature {}, offset {}, type descriptor 0x{td:X}, name \"{}\"",
            mem.u32(meta),
            mem.i32(meta + 4),
            mem.c_str(td + 16, 200).unwrap_or_default()
        );
    }
    if !args.iter().any(|a| a == "--refs") {
        return Ok(0);
    }
    let found = Mutex::new(Vec::new());
    for_each_piece(&mem, 6, |chunk_base, buf| {
        let mut mine = Vec::new();
        let mut i = 0;
        while i + 8 <= buf.len() {
            if u64_at(buf, i) == addr {
                mine.push(chunk_base + i as u64);
            }
            i += 8;
        }
        found.lock().unwrap().extend(mine);
    });
    let mut found = found.into_inner().unwrap();
    found.sort_unstable();
    for at in found {
        say!("ref at 0x{at:X}:");
        for i in -4i64..=6 {
            let v = mem.ptr(at.wrapping_add((i * 8) as u64));
            let note = if v >= addr && v - addr < 64_000_000 && v != addr {
                format!("  (= addr + {} slots)", n0(((v - addr) / 8) as i64))
            } else if mem.in_gp(v) {
                "  (game_plugin)".to_string()
            } else if mem.in_ga(v) {
                "  (GameAssembly)".to_string()
            } else {
                String::new()
            };
            say!("   {} {:>4}: 0x{v:X}{note}", if i == 0 { ">" } else { " " }, i * 8);
        }
    }
    Ok(0)
}

/// `probe-date --date 2037-02-01 [--save f] [--keep f] [--show n]`: every place in memory holding
/// that FM date (year << 16 | day of year in the low 9 bits), the class of the object around each
/// one (the nearest RTTI vtable before it) and the 4-byte words around it. To find FM's current
/// date after a patch: `--save` the places holding today's date, let FM go on a day, then `--keep`
/// the saved places that now hold the new date (see crates/reader/REPIN.md).
pub fn probe_date(args: &[String]) -> Result<i32, ScanError> {
    let Some(d) = arg(args, "--date") else { return Ok(64) };
    let parts: Vec<i32> = d.split('-').filter_map(|p| p.parse().ok()).collect();
    let [year, month, day] = parts[..] else { return Ok(64) };
    let date = crate::date::Date::new(year, month as u32, day as u32);
    let (y, doy) = (date.year as u32, date.day_of_year() as u32);
    let game = open()?;
    let mem = MemScan::new(&game, false);
    let is_hit = |v: u32| v >> 16 == y && v & 0x1ff == doy;
    let mut hits: Vec<(u64, u32)> = Vec::new();
    if let Some(keep) = arg(args, "--keep") {
        for line in std::fs::read_to_string(keep).unwrap_or_default().lines() {
            let a = u64::from_str_radix(line.trim(), 16).unwrap_or(0);
            let v = mem.u32(a);
            if a != 0 && is_hit(v) {
                hits.push((a, v));
            }
        }
    } else {
        let found = Mutex::new(Vec::new());
        for_each_piece(&mem, 6, |base, buf| {
            let mut mine = Vec::new();
            let mut i = 0;
            while i + 4 <= buf.len() {
                let v = u32_at(buf, i);
                if is_hit(v) {
                    mine.push((base + i as u64, v));
                }
                i += 4;
            }
            found.lock().unwrap().extend(mine);
        });
        hits = found.into_inner().unwrap();
        // game_plugin's own data (globals).
        let mut buf = vec![0u8; 4096];
        let mut a = mem.gp_base;
        while a < mem.gp_end {
            if mem.read_block(a, &mut buf) {
                for i in (0..4096).step_by(4) {
                    let v = u32_at(&buf, i);
                    if is_hit(v) {
                        hits.push((a + i as u64, v));
                    }
                }
            }
            a += 4096;
        }
    }
    hits.sort_unstable();
    hits.dedup();
    let mut by_raw: FxHashMap<u32, usize> = FxHashMap::default();
    for h in &hits {
        *by_raw.entry(h.1).or_insert(0) += 1;
    }
    say!("{} hits; raw values: {:?}", hits.len(), by_raw.iter().map(|(k, v)| format!("{k:#X}x{v}")).collect::<Vec<_>>());
    if let Some(save) = arg(args, "--save") {
        let text: String = hits.iter().map(|h| format!("{:X}\n", h.0)).collect();
        let _ = std::fs::write(save, text);
    }
    for (a, v) in hits.iter().take(arg(args, "--show").and_then(|s| s.parse().ok()).unwrap_or(40)) {
        let gp = if *a >= mem.gp_base && *a < mem.gp_end { format!(" game_plugin+{:#X}", a - mem.gp_base) } else { String::new() };
        let ctx: Vec<String> = (-4i64..=4).map(|k| format!("{:08X}", mem.u32(a.wrapping_add((k * 4) as u64)))).collect();
        let mut cls = String::new();
        for k in 0..512u64 {
            let p = mem.ptr((a & !7) - k * 8);
            if mem.in_gp(p) {
                let meta = mem.ptr(p.wrapping_sub(8));
                let td = mem.gp_base.wrapping_add(mem.u32(meta + 12) as u64);
                let name = mem.c_str(td + 16, 200).unwrap_or_default();
                if name.starts_with(".?A") {
                    cls = format!("{name} +{:#X}", a - ((a & !7) - k * 8));
                    break;
                }
            }
        }
        say!("0x{a:X} = {v:#X}{gp}  [{}] {cls}", ctx.join(" "));
    }
    Ok(0)
}

