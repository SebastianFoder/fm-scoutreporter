//! Finds every player and staff member in fm.exe's memory. Adapted from FMSuperScout's Dumper
//! (MIT): the scan walks FM's private heap in parallel, recognises database objects by their
//! vtable's class offset, reads players and staff, then links players to clubs through the squad
//! lists and reads the in-game date from the human manager's team.

use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use rayon::prelude::*;
use rustc_hash::{FxHashMap, FxHashSet};

use crate::date::fmt::{n0, n0f, p1, round_even};
use crate::date::{Date, DateTime};
use crate::decode;
use crate::error::{ErrorCode, ScanError};
use crate::fields::{self, Fields, JOB_PREF_GROUPS, PLAYER_ATTRS, PLAYER_HIDDEN_ATTRS, POSITIONS, STAFF_ATTRS, STAFF_ATTRS_RAW};
use crate::mem::{self, MemScan, ObjKind, CHUNK_BYTES, MAX_WORKERS};
use crate::person::{Name, Person};
use crate::platform::{self, GameProcess};
use crate::sqlite::{Encoded, PersonSink};
use crate::util::{OrderedSet, ShardedMap, StepTimer};

/// Which half of the database to keep.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DatabaseChoice {
    #[default]
    Men,
    Women,
    Both,
}

impl DatabaseChoice {
    pub fn as_str(self) -> &'static str {
        match self {
            DatabaseChoice::Men => "men",
            DatabaseChoice::Women => "women",
            DatabaseChoice::Both => "both",
        }
    }
}

/// What a scan keeps: the whole save, FM's search result and your club, or only your club.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ScanScope {
    #[default]
    Full,
    Search,
    Club,
}

impl ScanScope {
    /// As written in the scan's meta ("full", "search", "club").
    pub fn as_str(self) -> &'static str {
        match self {
            ScanScope::Full => "full",
            ScanScope::Search => "search",
            ScanScope::Club => "club",
        }
    }
    /// As named in the log ("Search scan: ...").
    pub fn title(self) -> &'static str {
        match self {
            ScanScope::Full => "Full",
            ScanScope::Search => "Search",
            ScanScope::Club => "Club",
        }
    }
}

/// Everything one scan found, ready for the writers.
/// Where the scan's game date came from (`gameDateSource` in the scan file).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GameDateSource {
    /// FM's own current date (the transfer manager's).
    Game,
    /// My team's fixture schedule (a match date near today).
    Schedule,
    #[default]
    None,
}

impl GameDateSource {
    pub fn as_str(self) -> &'static str {
        match self {
            GameDateSource::Game => "game",
            GameDateSource::Schedule => "schedule",
            GameDateSource::None => "none",
        }
    }
}

#[derive(Default)]
pub struct ScanResult {
    pub players: Vec<Person>,
    pub staff: Vec<Person>,
    pub game: Option<String>,
    pub game_version: Option<String>,
    pub supported_version: Option<String>,
    pub version_ok: bool,
    /// FM's current date (see fields::TRANSFER_MANAGER_TYPE), else my team's next match date; None =
    /// not found.
    pub game_date: Option<Date>,
    /// Where `game_date` came from.
    pub game_date_source: GameDateSource,
    pub game_year: i32,
    pub manager: Option<String>,
    pub my_club: Option<Name>,
    /// Players and staff in FM's search result at scan time; 0 = no search found.
    pub search_players: i64,
    pub search_staff: i64,
    /// Everyone the scan found. A scoped scan reads only the people it keeps, so `players` and
    /// `staff` can hold fewer.
    pub found_players: i64,
    pub found_staff: i64,
    pub scope: ScanScope,
    /// Share of the scanned memory that could not be read (0..1).
    pub unread_fraction: f64,
    pub from_snapshot: bool,
    pub elapsed_ms: i64,
    /// How long each step of the scan took, in order (see [`StepTimer`]).
    pub timings: Vec<(String, i64)>,
    /// Class-offset histogram (largest first), for diagnostics and re-pinning.
    pub class_histogram: Vec<(i32, i64)>,
    pub log: Vec<String>,
    /// Player object and player block addresses, to UID (for the probe commands).
    pub person_to_uid: FxHashMap<u64, u32>,
}

impl ScanResult {
    /// Keep your club, including its loans. In search mode, also keep FM's search results.
    pub fn keep_only(&mut self, scope: ScanScope) {
        let players = (self.players.len() as i64).max(self.found_players);
        let staff = (self.staff.len() as i64).max(self.found_staff);
        let mine = self.my_club.clone();
        let keep = |p: &Person| (scope == ScanScope::Search && p.in_search) || belongs_to_club(mine.as_deref(), p.club.as_deref(), p.owner_club.as_deref());
        self.players.retain(keep);
        self.staff.retain(keep);
        self.scope = scope;
        let label = if scope == ScanScope::Search { "FM's search result and your club" } else { "your club" };
        self.log.push(format!(
            "Kept {label}: {} of {} players, {} of {} staff.",
            n0(self.players.len() as i64),
            n0(players),
            n0(self.staff.len() as i64),
            n0(staff)
        ));
    }
}

/// How an entry of FM's search list leads to its person: a pointer to the person at this offset
/// (FM26, 27.0 and 27.1) or the person's UID as a u32 at this offset (27.2, where the entry starts
/// with a small vector instead).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryLink {
    Person(u64),
    Uid(u64),
}

/// The bytes of each search entry looked at to find the person.
pub const SEARCH_ENTRY_BYTES: usize = 0x60;

/// The link that leads the most entries (their first [`SEARCH_ENTRY_BYTES`] bytes; empty = not
/// readable) to known people, with the UIDs in list order. The pinned links are tried first and
/// win ties; then every 8-aligned pointer and 4-aligned UID place, so a patch that moves the person
/// within the entry still reads (and is logged). `person` maps a person address to its UID; `known`
/// says whether a UID is a person of the scan. None when no link reaches 90% of the entries.
pub fn search_entry_link(
    entries: &[Vec<u8>],
    pinned: &[EntryLink],
    person: impl Fn(u64) -> Option<u32>,
    known: impl Fn(u32) -> bool,
) -> Option<(EntryLink, Vec<u32>)> {
    let at = |e: &[u8], link: EntryLink| -> Option<u32> {
        match link {
            EntryLink::Person(o) => {
                let o = o as usize;
                let p = u64::from_le_bytes(e.get(o..o + 8)?.try_into().ok()?);
                if p < 0x10000 { None } else { person(p) }
            }
            EntryLink::Uid(o) => {
                let o = o as usize;
                let uid = u32::from_le_bytes(e.get(o..o + 4)?.try_into().ok()?);
                (uid != 0 && uid != u32::MAX && known(uid)).then_some(uid)
            }
        }
    };
    let scanned = (0..SEARCH_ENTRY_BYTES as u64)
        .step_by(8)
        .map(EntryLink::Person)
        .chain((0..SEARCH_ENTRY_BYTES as u64).step_by(4).map(EntryLink::Uid));
    let mut best: Option<(EntryLink, Vec<u32>)> = None;
    for link in pinned.iter().copied().chain(scanned) {
        let uids: Vec<u32> = entries.iter().filter_map(|e| at(e, link)).collect();
        if uids.len() > best.as_ref().map_or(0, |b| b.1.len()) {
            best = Some((link, uids));
        }
        if pinned.contains(&link) && best.as_ref().is_some_and(|b| b.1.len() == entries.len()) {
            break; // a pinned link that reads every entry: nothing can beat it
        }
    }
    best.filter(|(_, uids)| uids.len() as f64 >= entries.len() as f64 * 0.9)
}

pub fn belongs_to_club(mine: Option<&str>, club: Option<&str>, owner: Option<&str>) -> bool {
    match mine {
        Some(m) if !m.is_empty() => club == Some(m) || owner == Some(m),
        _ => false,
    }
}

/// One person the scan pass found: where the object is, and the values the pass checked from the
/// copied memory. Reading the person (name, attributes, contract...) happens afterwards.
#[derive(Debug, Clone, Copy, Default)]
pub struct Found {
    pub obj: u64,   // the person object
    pub block: u64, // its player or staff block
    pub uid: u32,
    pub ca: u16,
    pub pa: u16,
    pub female: bool,
    pub contract: u64, // the person's contract (0 = none)
    pub dob: u32,      // raw FM birth date
}

/// What the pass found in one piece of memory, in the order it met it. Workers take pieces from a
/// shared queue, so which worker reads which piece varies; the pieces are merged in a fixed order
/// instead (see `scan`), so the result does not depend on it.
#[derive(Default)]
struct PieceFinds {
    players: Vec<Found>,
    staff: Vec<Found>,
    managers: Vec<(u64, u64)>,
    staff_addrs: Vec<(u64, u32)>,
    clubs: Vec<u64>,
    search_sessions: Vec<u64>,
    transfer_managers: Vec<u64>,
}

/// Per worker: the class histogram and where its time went, for the log.
struct WorkerStats {
    hist: Vec<i64>, // by class offset (0..0x2000)
    copy_ns: u128,
    check_ns: u128,
    objects: i64,
    club_checks: i64,
    /// Class offset per vtable candidate (a word pointing into a module), so the module images are
    /// looked up once per distinct value, not once per word (two cache misses each).
    offsets: FxHashMap<u64, i32>,
}

impl WorkerStats {
    fn new() -> WorkerStats {
        WorkerStats { hist: vec![0; 0x2000], copy_ns: 0, check_ns: 0, objects: 0, club_checks: 0, offsets: FxHashMap::default() }
    }
}

/// A player's squad: club, team type, team reputation and competition.
#[derive(Clone)]
struct Squad {
    club: Name,
    tt: i32,
    rep: i32,
    div: Option<Name>,
}

/// One thing a club's teams hold: a squad entry, or the human manager managing a team.
struct SquadEvent {
    manager: bool,
    uid: u32,
    club: Name,
    tt: i32,
    rep: i32,
    div: Option<Name>,
}

type TeamClub = (Option<Name>, i32, Option<Name>);

/// Progress share of the scan pass; reading the people found takes it up to 0.85.
const FIND_SHARE: f64 = 0.30;
/// People per batch handed to the sink while the next batch is read.
const EMIT_BATCH: usize = 8192;

/// Lets one thread at a time report progress, at most every 500 ms (others skip).
struct Throttle {
    last: AtomicI64,
}

impl Throttle {
    fn new() -> Throttle {
        Throttle { last: AtomicI64::new(0) }
    }
    fn claim(&self, now: i64) -> bool {
        let last = self.last.load(Ordering::Relaxed);
        now - last >= 500 && self.last.compare_exchange(last, now, Ordering::Relaxed, Ordering::Relaxed).is_ok()
    }
}

// Values the scan pass reads from the copied block when they lie inside it (`at` is the index in
// `buf`, `len` the copied length), and from FM's memory otherwise (`mem`).
#[inline]
pub fn buf_u8(buf: &[u8], len: usize, at: i64, mem: impl FnOnce() -> u8) -> u8 {
    if at >= 0 && (at as usize) < len { buf[at as usize] } else { mem() }
}
#[inline]
pub fn buf_u16(buf: &[u8], len: usize, at: i64, mem: impl FnOnce() -> u16) -> u16 {
    if at >= 0 && at as usize + 2 <= len { u16::from_le_bytes([buf[at as usize], buf[at as usize + 1]]) } else { mem() }
}
#[inline]
pub fn buf_u32(buf: &[u8], len: usize, at: i64, mem: impl FnOnce() -> u32) -> u32 {
    if at >= 0 && at as usize + 4 <= len { u32::from_le_bytes(buf[at as usize..at as usize + 4].try_into().unwrap()) } else { mem() }
}
#[inline]
pub fn buf_ptr(buf: &[u8], len: usize, at: i64, mem: impl FnOnce() -> u64) -> u64 {
    if at >= 0 && at as usize + 8 <= len { u64::from_le_bytes(buf[at as usize..at as usize + 8].try_into().unwrap()) } else { mem() }
}

pub struct Scanner<'a> {
    game: &'a GameProcess,
    db: DatabaseChoice,
    scope: ScanScope,
    progress: &'a (dyn Fn(&str, f64) + Sync),
    /// Developer option (--force-retry): retry from a snapshot even when memory read fine.
    pub force_retry: bool,
    /// Takes the people while they are read, in order, a batch at a time (whole-save scans written
    /// straight into the scan database: writing then overlaps reading). Only the run whose result
    /// is kept feeds it, never a first try that is retried from a snapshot.
    pub sink: Option<&'a dyn PersonSink>,
    f: &'static Fields,
    /// Vtable of FM's person search session (0 = not found), see fields::SEARCH_SESSION_TYPE.
    search_vt: u64,
    /// Vtable of FM's transfer manager (0 = not found), see fields::TRANSFER_MANAGER_TYPE.
    transfer_vt: u64,
    // Hundreds of thousands of people share a few hundred nations and a few tens of thousands of
    // teams: each one's name, reputation and competition is read once per scan, not once per person
    // (a few memory pages each, which made up about half of reading a person).
    nation_of: ShardedMap<u64, (Option<Name>, u32)>,
    team_club: ShardedMap<u64, TeamClub>,
    /// Read buffers of the scan pass, one per worker, kept for the retry.
    buf_pool: Mutex<Vec<Vec<u8>>>,
}

impl<'a> Scanner<'a> {
    /// `scope`: read the whole save, the search and your club, or only your club. The initial pass
    /// still finds everyone so the club and loan relationships can be resolved.
    pub fn new(game: &'a GameProcess, db: DatabaseChoice, progress: &'a (dyn Fn(&str, f64) + Sync), scope: ScanScope) -> Scanner<'a> {
        Scanner {
            game,
            db,
            scope,
            progress,
            force_retry: false,
            sink: None,
            f: fields::ALL[0],
            search_vt: 0,
            transfer_vt: 0,
            nation_of: ShardedMap::new(),
            team_club: ShardedMap::new(),
            buf_pool: Mutex::new(Vec::new()),
        }
    }

    /// Scan live first (fast, no extra memory pressure). Only when more than 10% of the regions could
    /// not be read is there one automatic retry from a frozen snapshot (VA clone), so nobody pays the
    /// snapshot's cost unless it is needed.
    pub fn run(&mut self) -> Result<ScanResult, ScanError> {
        let (first, retry) = self.run_once(false)?;
        if !retry {
            self.buf_pool.lock().unwrap().clear();
            return Ok(first);
        }
        let (mut second, _) = self.run_once(true)?;
        self.buf_pool.lock().unwrap().clear();
        let mut log = first.log;
        log.append(&mut second.log);
        second.log = log;
        second.timings.insert(0, ("first try".to_string(), first.elapsed_ms));
        Ok(second)
    }

    fn run_once(&mut self, use_snapshot: bool) -> Result<(ScanResult, bool), ScanError> {
        let mut retry_with_snapshot = false;
        self.nation_of.clear();
        self.team_club.clear();
        let sw = Instant::now();
        let mut result = ScanResult::default();
        let mut steps = StepTimer::new();

        let (avail_phys, avail_commit, mem_load) = platform::memory_status();
        const MB: u64 = 1024 * 1024;
        if avail_phys != 0 {
            result.log.push(format!(
                "Memory: {} MB physical free, {} MB commit free, load {mem_load}%",
                n0((avail_phys / MB) as i64),
                n0((avail_commit / MB) as i64)
            ));
        }

        // At most MAX_WORKERS: each worker holds a 32 MB buffer, and beyond ~8 ReadProcessMemory is
        // the bottleneck, not the CPU. With little free memory, fewer workers: slower, but it does
        // not fail.
        let cpus = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
        let mut max_dop = (cpus as i64 - 1).clamp(1, MAX_WORKERS as i64) as usize;
        if avail_phys != 0 && avail_phys < 2048 * MB && max_dop > 2 {
            max_dop = 2;
            result.log.push(format!("Little memory free ({} MB): scanning with 2 workers.", n0((avail_phys / MB) as i64)));
        }
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(max_dop)
            .thread_name(|i| format!("scoutreporter-reader-{i}"))
            .build()
            .map_err(ScanError::failed)?;

        let mut mem = MemScan::new(self.game, use_snapshot);
        steps.lap(&mut result.timings, "open");
        result.from_snapshot = mem.snapshotted;
        if use_snapshot {
            result.log.push(if mem.snapshotted {
                "Retry reads from a frozen memory snapshot (VA clone).".to_string()
            } else {
                format!("Snapshot unavailable ({}): retry reads live memory.", mem.snapshot_error.as_deref().unwrap_or("unknown"))
            });
        }
        if let Some(note) = &mem.image_note {
            result.log.push(note.clone());
        }
        result.log.push(format!("Opening: {}", mem.open_timings));
        if mem.ga_base == 0 {
            return Err(ScanError::new(ErrorCode::NotLoaded, "GameAssembly.dll not found. Is Football Manager fully loaded?"));
        }
        self.detect_game_version(&mem, &mut result);
        // game_plugin.dll (the native database) loads while FM starts up. A scan before that is
        // guaranteed to be empty, so stop instead of producing an empty file.
        if mem.gp_base == 0 {
            return Err(ScanError::new(
                ErrorCode::NotLoaded,
                "Football Manager is still starting up (the game database is not loaded yet). Load your save, then try again.",
            ));
        }

        let search_vts = mem.game_plugin_vtables(fields::SEARCH_SESSION_TYPE);
        self.search_vt = search_vts.first().copied().unwrap_or(0);
        if search_vts.len() != 1 {
            result.log.push(format!(
                "FM's search class was found {} times (expected once): {}.",
                search_vts.len(),
                if search_vts.is_empty() { "search results are not read" } else { "using the first" }
            ));
        }
        self.transfer_vt = mem.game_plugin_vtables(fields::TRANSFER_MANAGER_TYPE).first().copied().unwrap_or(0);
        steps.lap(&mut result.timings, "version");

        let unread = self.scan(&mem, &pool, max_dop, &mut result, sw, &mut steps, use_snapshot);
        result.unread_fraction = unread;
        if !use_snapshot && (unread > 0.10 || self.force_retry) {
            result.log.push(if self.force_retry {
                "--force-retry: retrying from a snapshot.".to_string()
            } else {
                format!("{}% of the memory regions could not be read live: retrying from a snapshot.", (unread * 100.0).round_ties_even())
            });
            retry_with_snapshot = true;
        }
        result.elapsed_ms = sw.elapsed().as_millis() as i64;
        mem.release_snapshot();
        Ok((result, retry_with_snapshot))
    }

    fn detect_game_version(&mut self, mem: &MemScan, result: &mut ScanResult) {
        self.f = fields::ALL[0];
        result.version_ok = false;
        match mem.game_version_info() {
            Ok((version, major, minor)) => {
                result.game_version = version.clone();
                if let Some(v) = version.filter(|v| !v.is_empty()) {
                    let (f, ok) = Fields::resolve(major, minor);
                    self.f = f;
                    result.version_ok = ok;
                    result.log.push(format!(
                        "game_plugin.dll {v}: layout {}, verified on {} ({})",
                        f.game,
                        f.supported_version(),
                        if ok { "ok" } else { "DIFFERENT VERSION" }
                    ));
                }
            }
            Err(e) => result.log.push(format!("Version detection failed: {e}")),
        }
        result.game = Some(self.f.game.to_string());
        result.supported_version = Some(self.f.supported_version());
    }

    fn take_buf(&self) -> Vec<u8> {
        self.buf_pool.lock().unwrap().pop().unwrap_or_else(|| vec![0u8; CHUNK_BYTES])
    }

    fn report(&self, phase: &str, progress: f64) {
        (self.progress)(phase, progress);
    }

    /// The scan works in two steps. The pass copies FM's heap in big blocks and only notes the people
    /// in it (UID, address, CA/PA, contract, birth date), taken from the copied memory: almost no
    /// extra reads. Reading each person's fields comes after, in `read_people`, and only for the
    /// people the scan keeps. Returns the share of memory that could not be read.
    #[allow(clippy::too_many_arguments)]
    fn scan(
        &self,
        mem: &MemScan,
        pool: &rayon::ThreadPool,
        max_dop: usize,
        result: &mut ScanResult,
        sw: Instant,
        steps: &mut StepTimer,
        use_snapshot: bool,
    ) -> f64 {
        let f = self.f;
        let total_bytes: u64 = mem.scan_regions.iter().map(|r| r.1).sum();
        let (mod_lo, mod_hi) = (mem.mod_lo(), mem.mod_hi());
        let regions: Vec<(u64, u64)> = mem.scan_regions.iter().copied().filter(|r| r.1 >= 0x40).collect();
        let chunk = CHUNK_BYTES as u64;

        // The regions cut into pieces of at most one block. Consecutive pieces of a region overlap by
        // 16 bytes, so an object starting right at a border is not missed (seeing it twice is
        // harmless: UIDs de-duplicate).
        let mut pieces: Vec<(usize, u64, u64)> = Vec::new();
        for (ri, &(start, size)) in regions.iter().enumerate() {
            let mut off = 0u64;
            loop {
                let len = chunk.min(size - off);
                pieces.push((ri, start + off, len));
                if off + len >= size {
                    break;
                }
                off += chunk - 16;
            }
        }

        let next_piece = AtomicUsize::new(0);
        let done_bytes = AtomicI64::new(0);
        let unread_bytes = AtomicI64::new(0);
        let throttle = Throttle::new();
        let outputs: Vec<(Vec<(usize, PieceFinds)>, WorkerStats)> = std::thread::scope(|s| {
            let workers: Vec<_> = (0..max_dop)
                .map(|_| {
                    s.spawn(|| {
                        mem::set_bypass_page_cache(true); // the pass reads from its own copied blocks
                        let mut buf = self.take_buf();
                        let mut stats = WorkerStats::new();
                        let mut mine = Vec::new();
                        loop {
                            let pi = next_piece.fetch_add(1, Ordering::Relaxed);
                            if pi >= pieces.len() {
                                break;
                            }
                            let (_, start, size) = pieces[pi];
                            let mut finds = PieceFinds::default();
                            let mut scanned = 0u64;
                            while scanned < size {
                                let mut want = chunk.min(size - scanned) as usize;
                                let chunk_base = start + scanned;
                                let t0 = Instant::now();
                                let copied = mem.read_block(chunk_base, &mut buf[..want]);
                                stats.copy_ns += t0.elapsed().as_nanos();
                                if !copied {
                                    // One unreadable page must not cost 32 MB: try a 1 MB window. If
                                    // that fails too, count it as unread (that count decides about
                                    // the retry).
                                    let fine = (1u64 << 20).min(size - scanned) as usize;
                                    if want <= fine || !mem.read_block(chunk_base, &mut buf[..fine]) {
                                        scanned += fine as u64;
                                        done_bytes.fetch_add(fine as i64, Ordering::Relaxed);
                                        unread_bytes.fetch_add(fine as i64, Ordering::Relaxed);
                                        continue;
                                    }
                                    want = fine;
                                }
                                let t1 = Instant::now();
                                self.scan_chunk(mem, &buf[..want], chunk_base, mod_lo, mod_hi, &mut finds, &mut stats);
                                stats.check_ns += t1.elapsed().as_nanos();
                                let step = if (want as u64) < size - scanned { want - 16 } else { want };
                                scanned += step as u64;
                                let done = done_bytes.fetch_add(step as i64, Ordering::Relaxed) + step as i64;
                                let now = sw.elapsed().as_millis() as i64;
                                if total_bytes > 0 && throttle.claim(now) {
                                    self.report("memory", FIND_SHARE * done as f64 / total_bytes as f64);
                                }
                            }
                            mine.push((pi, finds));
                        }
                        mem::set_bypass_page_cache(false);
                        self.buf_pool.lock().unwrap().push(buf);
                        (mine, stats)
                    })
                })
                .collect();
            workers.into_iter().map(|w| w.join().expect("scan worker")).collect()
        });
        steps.lap(&mut result.timings, "find");

        let mut finds: Vec<Option<PieceFinds>> = (0..pieces.len()).map(|_| None).collect();
        let mut stats = Vec::with_capacity(outputs.len());
        for (list, st) in outputs {
            for (pi, pf) in list {
                finds[pi] = Some(pf);
            }
            stats.push(st);
        }
        let per_worker_ms = |ns: u128| ns as f64 / 1e6 / max_dop as f64;
        result.log.push(format!(
            "Find pass ({max_dop} workers, average per worker): copying {} ms, checking {} ms; {} database objects, {} club checks.",
            n0f(per_worker_ms(stats.iter().map(|w| w.copy_ns).sum())),
            n0f(per_worker_ms(stats.iter().map(|w| w.check_ns).sum())),
            n0(stats.iter().map(|w| w.objects).sum()),
            n0(stats.iter().map(|w| w.club_checks).sum())
        ));

        // Merge in a fixed order: as if region r had been read by "lane" r % max_dop, lanes one after
        // the other. Within a lane the first object for a UID counts and later copies are dropped;
        // across lanes the first lane's object wins, but every lane's address still maps to the UID
        // (squad lists may point at either). This keeps which object is read for a UID stable.
        let mut order: Vec<usize> = (0..pieces.len()).collect();
        order.sort_by_key(|&i| (pieces[i].0 % max_dop, i));
        let mut lane_players: Vec<FxHashSet<u32>> = (0..max_dop).map(|_| FxHashSet::default()).collect();
        let mut lane_staff: Vec<FxHashSet<u32>> = (0..max_dop).map(|_| FxHashSet::default()).collect();
        let mut found_players: Vec<Found> = Vec::new();
        let mut found_staff: Vec<Found> = Vec::new();
        let mut player_uids: FxHashSet<u32> = FxHashSet::default();
        let mut staff_uids: FxHashSet<u32> = FxHashSet::default();
        let mut managers: Vec<(u64, u64)> = Vec::new();
        let mut person_to_uid: FxHashMap<u64, u32> = FxHashMap::with_capacity_and_hasher(1 << 17, Default::default());
        let mut club_objs: Vec<u64> = Vec::new();
        let mut staff_to_uid: FxHashMap<u64, u32> = FxHashMap::with_capacity_and_hasher(1 << 17, Default::default());
        let mut search_sessions: OrderedSet<u64> = OrderedSet::new();
        let mut transfer_managers: Vec<u64> = Vec::new();
        for &pi in &order {
            let Some(p) = &finds[pi] else { continue };
            let lane = pieces[pi].0 % max_dop;
            for &(addr, uid) in &p.staff_addrs {
                staff_to_uid.insert(addr, uid);
            }
            for &s in &p.search_sessions {
                search_sessions.add(s);
            }
            transfer_managers.extend_from_slice(&p.transfer_managers);
            for fp in &p.players {
                if !lane_players[lane].insert(fp.uid) {
                    continue;
                }
                if player_uids.insert(fp.uid) {
                    found_players.push(*fp);
                }
                person_to_uid.insert(fp.obj, fp.uid);
                person_to_uid.insert(fp.block, fp.uid);
            }
            for fs in &p.staff {
                if lane_staff[lane].insert(fs.uid) && staff_uids.insert(fs.uid) {
                    found_staff.push(*fs);
                }
            }
            managers.extend_from_slice(&p.managers);
            club_objs.extend_from_slice(&p.clubs);
        }
        drop(finds);
        let mut hist = vec![0i64; 0x2000];
        for w in &stats {
            for (k, v) in w.hist.iter().enumerate() {
                hist[k] += v;
            }
        }
        let unread_fraction = if total_bytes > 0 { unread_bytes.load(Ordering::Relaxed) as f64 / total_bytes as f64 } else { 0.0 };
        if unread_fraction > 0.0 {
            result.log.push(format!(
                "Unreadable during the scan: {} of {} MB.",
                p1(unread_fraction),
                n0((total_bytes / (1024 * 1024)) as i64)
            ));
        }
        let mut histogram: Vec<(i32, i64)> = hist.iter().enumerate().filter(|(_, c)| **c > 0).map(|(k, c)| (k as i32, *c)).collect();
        histogram.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        result.class_histogram = histogram;

        // Every person also has a staff facet, so a player can be picked up as staff too. Real staff
        // (coaches, scouts, physios) have no player facet and stay; the others are not read as staff.
        let staff_raw = found_staff.len();
        found_staff.retain(|fs| !player_uids.contains(&fs.uid));
        staff_uids.retain(|u| !player_uids.contains(u));
        result.found_players = found_players.len() as i64;
        result.found_staff = found_staff.len() as i64;
        steps.lap(&mut result.timings, "merge");

        // Each player's contract club (the owner), from the contract pointer the pass took along.
        // The squad walk needs it for every player (loans), so it is read for all of them.
        let club_names: ShardedMap<u64, Option<Name>> = ShardedMap::new();
        let club_name = |club: u64| if club == 0 { None } else { club_names.get_or_add(club, |c| self.club_name_of(mem, c)) };
        let owner_club = self.contract_clubs(mem, pool, &found_players);
        let mut owners: FxHashMap<u32, Option<Name>> = FxHashMap::with_capacity_and_hasher(found_players.len(), Default::default());
        let mut contract_clubs: OrderedSet<u64> = OrderedSet::new();
        for (i, fp) in found_players.iter().enumerate() {
            owners.insert(fp.uid, club_name(owner_club[i]));
            if owner_club[i] != 0 {
                contract_clubs.add(owner_club[i]);
            }
        }
        steps.lap(&mut result.timings, "contracts");
        self.report("clubs", 0.40);

        let squad_club = self.walk_squads(mem, pool, &owners, &person_to_uid, &club_objs, &contract_clubs.items, &managers, result);
        steps.lap(&mut result.timings, "squads");

        // The human manager's team (person -> contract -> team): source of the in-game date.
        let mut my_team = 0u64;
        for &(_, person) in &managers {
            let con = mem.ptr(person + f.pero_full_contract);
            let team = if con == 0 { 0 } else { mem.ptr(con + f.con_team) };
            if team == 0 {
                continue;
            }
            my_team = team;
            if result.my_club.is_none() {
                result.my_club = self.club_name_of(mem, mem.ptr(team + f.team_club));
            }
            if result.manager.is_none() {
                result.manager = self.read_name(mem, person);
            }
            break;
        }

        // The current season year from the data: every youth intake adds a big cohort of
        // 16-year-olds, so the latest birth year with a large cohort, plus 16, is about the in-game
        // year.
        let mut by_year: FxHashMap<i32, i32> = FxHashMap::default();
        for fp in &found_players {
            let year = decode::fm_date(fp.dob).0;
            if (1990..=2100).contains(&year) {
                *by_year.entry(year).or_insert(0) += 1;
            }
        }
        let youngest = by_year.iter().filter(|(_, n)| **n >= 30).map(|(y, _)| *y).max().unwrap_or(0);
        let now = DateTime::local_now();
        result.game_year = if youngest > 0 { youngest + 16 } else { now.date.year };
        self.find_game_date(mem, my_team, &transfer_managers, result);
        let today = result.game_date.unwrap_or_else(|| Date::new(result.game_year, now.date.month, now.date.day.min(28)));
        result.log.push(format!(
            "Found {} players and {} staff ({} staff entries were players).",
            n0(found_players.len() as i64),
            n0(found_staff.len() as i64),
            n0((staff_raw - found_staff.len()) as i64)
        ));
        steps.lap(&mut result.timings, "date");

        if self.scope == ScanScope::Club && result.my_club.as_deref().is_none_or(str::is_empty) {
            result.person_to_uid = person_to_uid;
            return unread_fraction;
        }
        let (search_players, search_staff) = if self.scope == ScanScope::Club {
            (FxHashSet::default(), FxHashSet::default())
        } else {
            self.read_search_results(mem, &search_sessions.items, &person_to_uid, &staff_to_uid, &player_uids, &staff_uids, result)
        };
        steps.lap(&mut result.timings, "search");

        // A club player plays there (squad walk) or is owned by it. Staff belong by contract.
        let read_players: Vec<Found>;
        let read_staff: Vec<Found>;
        let (players_to_read, staff_to_read): (&[Found], &[Found]) = if self.scope != ScanScope::Full {
            let mine = result.my_club.clone();
            read_players = found_players
                .iter()
                .filter(|fp| {
                    let owner = owners.get(&fp.uid).cloned().flatten();
                    let club = match squad_club.get(&fp.uid) {
                        Some(sq) => Some(sq.club.clone()),
                        None => owner.clone(),
                    };
                    search_players.contains(&fp.uid) || belongs_to_club(mine.as_deref(), club.as_deref(), owner.as_deref())
                })
                .copied()
                .collect();
            let staff_club = self.contract_clubs(mem, pool, &found_staff);
            read_staff = found_staff
                .iter()
                .enumerate()
                .filter(|(i, fs)| search_staff.contains(&fs.uid) || belongs_to_club(mine.as_deref(), club_name(staff_club[*i]).as_deref(), None))
                .map(|(_, fs)| *fs)
                .collect();
            result.log.push(format!(
                "{} scan: reading {} players and {} staff.",
                self.scope.title(),
                n0(read_players.len() as i64),
                n0(read_staff.len() as i64)
            ));
            steps.lap(&mut result.timings, "pick");
            (&read_players, &read_staff)
        } else {
            (&found_players, &found_staff)
        };

        // What the squad walk, the search and the date add to each person, applied as soon as they
        // are read.
        let post_player = |p: &mut Person| {
            if let Some(sc) = squad_club.get(&p.uid) {
                p.club = Some(sc.club.clone());
                if sc.rep > 0 {
                    p.club_rep = sc.rep;
                }
                if sc.div.is_some() {
                    p.division = sc.div.clone();
                }
                p.team_type = sc.tt;
            }
            p.in_search = search_players.contains(&p.uid);
            p.age = decode::age_at(p.birth_year, p.birth_doy, today);
        };
        let post_staff = |s: &mut Person| {
            s.in_search = search_staff.contains(&s.uid);
            s.age = decode::age_at(s.birth_year, s.birth_doy, today);
        };
        // A first try that will be retried from a snapshot is thrown away: it feeds no sink.
        let retried = !use_snapshot && (unread_fraction > 0.10 || self.force_retry);
        let sink = if retried { None } else { self.sink };
        let players = self.read_people(
            pool,
            players_to_read,
            0.45,
            0.80,
            result,
            |fp| self.read_player(mem, fp),
            post_player,
            sink,
            false,
        );
        let staff = self.read_people(pool, staff_to_read, 0.80, 0.85, result, |fs| self.read_staff(mem, fs), post_staff, sink, true);
        result.search_players = search_players.len() as i64;
        result.search_staff = search_staff.len() as i64;
        result.players = players;
        result.staff = staff;
        result.person_to_uid = person_to_uid;
        steps.lap(&mut result.timings, "read people");
        unread_fraction
    }

    /// The club on each found person's contract (contract -> team -> club), 0 when there is none, in
    /// the order of `found`. Teams repeat a lot, so each team's club is read once.
    fn contract_clubs(&self, mem: &MemScan, pool: &rayon::ThreadPool, found: &[Found]) -> Vec<u64> {
        let f = self.f;
        let team_club: ShardedMap<u64, u64> = ShardedMap::new();
        pool.install(|| {
            found
                .par_iter()
                .map(|fp| {
                    let con = fp.contract;
                    let team = if con == 0 { 0 } else { mem.ptr(con + f.con_team) };
                    if team == 0 { 0 } else { team_club.get_or_add(team, |t| mem.ptr(t + f.team_club)) }
                })
                .collect()
        })
    }

    /// Read every found person (in parallel: each field is a ReadProcessMemory call, so this is where
    /// most of a full scan's time goes). The result keeps the order of `found`; a UID read twice is
    /// kept once, the first time.
    #[allow(clippy::too_many_arguments)]
    fn read_people(
        &self,
        pool: &rayon::ThreadPool,
        found: &[Found],
        from: f64,
        to: f64,
        _result: &mut ScanResult,
        read: impl Fn(&Found) -> Person + Sync,
        post: impl Fn(&mut Person) + Sync,
        sink: Option<&dyn PersonSink>,
        staff: bool,
    ) -> Vec<Person> {
        let done = AtomicI64::new(0);
        let clock = Instant::now();
        let throttle = Throttle::new();
        let mut people: Vec<Person> = Vec::with_capacity(found.len());
        let mut seen: FxHashSet<u32> = FxHashSet::with_capacity_and_hasher(found.len(), Default::default());
        // In batches, so each finished batch can go to the sink while the next one is read.
        let mut start = 0;
        while start < found.len() {
            let end = found.len().min(start + EMIT_BATCH);
            let read_batch: Vec<(Person, Option<Encoded>)> = pool.install(|| {
                found[start..end]
                    .par_iter()
                    .map(|fp| {
                        let mut p = read(fp);
                        post(&mut p);
                        let encoded = sink.map(|s| s.prepare(&p));
                        let n = done.fetch_add(1, Ordering::Relaxed) + 1;
                        let now = clock.elapsed().as_millis() as i64;
                        if throttle.claim(now) {
                            self.report("people", from + (to - from) * n as f64 / found.len() as f64);
                        }
                        (p, encoded)
                    })
                    .collect()
            });
            let mut batch: Vec<Encoded> = Vec::with_capacity(if sink.is_some() { end - start } else { 0 });
            for (p, encoded) in read_batch {
                if seen.insert(p.uid) {
                    if let Some(e) = encoded {
                        batch.push(e);
                    }
                    people.push(p);
                }
            }
            if let Some(s) = sink {
                if staff { s.staff(batch) } else { s.players(batch) }
            }
            start = end;
        }
        people
    }

    /// The people in FM's search result (the Player Search or Staff Search screen, after its filters
    /// such as "Player's interest"), as UIDs. Each session object holds a vector of entry pointers,
    /// one per row FM shows. How an entry leads to its person changed in 27.2 (see
    /// [`search_entry_link`]). With several lists of a kind, the longest wins. A list where fewer
    /// than 90% of the entries are people we know is something else: ignored.
    #[allow(clippy::too_many_arguments)]
    fn read_search_results(
        &self,
        mem: &MemScan,
        sessions: &[u64],
        person_to_uid: &FxHashMap<u64, u32>,
        staff_to_uid: &FxHashMap<u64, u32>,
        players: &FxHashSet<u32>,
        staff: &FxHashSet<u32>,
        result: &mut ScanResult,
    ) -> (FxHashSet<u32>, FxHashSet<u32>) {
        let f = self.f;
        let pinned = [EntryLink::Person(f.search_entry_person), EntryLink::Uid(f.search_entry_uid)];
        let person = |a: u64| person_to_uid.get(&a).or_else(|| staff_to_uid.get(&a)).copied();
        let known = |uid: u32| players.contains(&uid) || staff.contains(&uid);
        let mut best_players: Option<Vec<u32>> = None;
        let mut best_staff: Option<Vec<u32>> = None;
        let mut lists = Vec::new();
        for &session in sessions {
            let begin = mem.ptr(session + f.search_list);
            let end = mem.ptr(session + f.search_list + 8);
            if begin == 0 || end <= begin || !(end - begin).is_multiple_of(8) || end - begin > 8 * 2_000_000 {
                continue;
            }
            let n = ((end - begin) / 8) as usize;
            let mut slots = vec![0u8; n * 8];
            if !mem.read_block(begin, &mut slots) {
                continue;
            }
            let entries: Vec<Vec<u8>> = slots
                .as_chunks::<8>()
                .0
                .iter()
                .map(|s| {
                    let entry = u64::from_le_bytes(*s);
                    let mut buf = vec![0u8; SEARCH_ENTRY_BYTES];
                    if entry < 0x10000 || !mem.read_block(entry, &mut buf) {
                        buf.clear();
                    }
                    buf
                })
                .collect();
            lists.push(n0(n as i64));
            let Some((link, uids)) = search_entry_link(&entries, &pinned, person, known) else {
                result.log.push(format!(
                    "A search list of {} entries (session 0x{session:X}) was ignored: its entries do not lead to known people.",
                    n0(n as i64)
                ));
                continue;
            };
            if !pinned.contains(&link) {
                result.log.push(format!("The search entries lead to the person by {link:?}, not by a pinned offset: update search_entry_* in fields.rs."));
            }
            let (found_players, found_staff): (Vec<u32>, Vec<u32>) = uids.into_iter().partition(|u| players.contains(u));
            if found_players.len() >= found_staff.len() {
                if found_players.len() > best_players.as_ref().map_or(0, Vec::len) {
                    best_players = Some(found_players);
                }
            } else if found_staff.len() > best_staff.as_ref().map_or(0, Vec::len) {
                best_staff = Some(found_staff);
            }
        }
        if lists.len() > 1 {
            result.log.push(format!("FM has {} search lists: {} entries.", lists.len(), lists.join(", ")));
        }
        let in_players: FxHashSet<u32> = best_players.unwrap_or_default().into_iter().collect();
        let in_staff: FxHashSet<u32> = best_staff.unwrap_or_default().into_iter().collect();
        if !in_players.is_empty() || !in_staff.is_empty() {
            result.log.push(format!(
                "FM search result: {} players, {} staff.",
                n0(in_players.len() as i64),
                n0(in_staff.len() as i64)
            ));
        }
        (in_players, in_staff)
    }

    #[allow(clippy::too_many_arguments)]
    fn scan_chunk(&self, mem: &MemScan, buf: &[u8], chunk_base: u64, mod_lo: u64, mod_hi: u64, l: &mut PieceFinds, w: &mut WorkerStats) {
        let f = self.f;
        let want = buf.len();
        let mut i = 0usize;
        while i + 0x10 <= want {
            let vt = u64::from_le_bytes(buf[i..i + 8].try_into().unwrap());
            if vt < mod_lo || vt >= mod_hi {
                i += 8;
                continue; // fast rejection
            }
            let at = i;
            i += 8;
            if !mem.in_gp(vt) && !mem.in_ga(vt) {
                continue; // only database/managed vtables
            }
            let p = chunk_base + at as u64;
            if vt == self.search_vt {
                l.search_sessions.push(p);
                continue;
            }
            if vt == self.transfer_vt {
                l.transfer_managers.push(p);
                continue;
            }
            let off = match w.offsets.get(&vt) {
                Some(&o) => o,
                None => {
                    if w.offsets.len() >= 1 << 20 {
                        w.offsets.clear();
                    }
                    let o = mem.dynamic_offset_from_vtable(vt); // from the cached images: no syscall
                    w.offsets.insert(vt, o);
                    o
                }
            };
            if off == 0 {
                continue;
            }
            let cls = mem::class_of(off, f);
            w.objects += 1;
            let uid_at = at + f.obj_duni as usize;
            let uid = if uid_at + 4 <= want {
                u32::from_le_bytes(buf[uid_at..uid_at + 4].try_into().unwrap())
            } else {
                mem.u32(p + f.obj_duni)
            };
            if uid == 0 || uid == 0xFFFF_FFFF {
                continue;
            }
            if cls.hist != 0 {
                w.hist[cls.hist as usize] += 1;
            }
            if cls.kind == ObjKind::None {
                w.club_checks += 1;
                if self.is_club(mem, buf, want, at as i64, p) {
                    l.clubs.push(p);
                }
                continue;
            }

            // The player or staff block, as an address and as an index into the copied block.
            let block = p.wrapping_add(cls.block_off as u64);
            let block_at = at as i64 + cls.block_off;
            let ati = at as i64;
            if cls.kind == ObjKind::Player {
                let ca = buf_u16(buf, want, block_at + f.plao_ca as i64, || mem.u16(block.wrapping_add(f.plao_ca)));
                let pa = buf_u16(buf, want, block_at + f.plao_pa as i64, || mem.u16(block.wrapping_add(f.plao_pa)));
                if !(1..=200).contains(&ca) || !(1..=200).contains(&pa) {
                    continue;
                }
                let female = (buf_u8(buf, want, ati + f.pero_gender as i64, || mem.u8(p + f.pero_gender)) & f.gender_female_bit) != 0;
                if if female { self.db == DatabaseChoice::Men } else { self.db == DatabaseChoice::Women } {
                    continue;
                }
                l.players.push(Found {
                    obj: p,
                    block,
                    uid,
                    ca,
                    pa,
                    female,
                    contract: buf_ptr(buf, want, ati + f.pero_full_contract as i64, || mem.ptr(p + f.pero_full_contract)),
                    dob: buf_u32(buf, want, ati + f.pero_dob as i64, || mem.u32(p + f.pero_dob)),
                });
            } else {
                let ca = buf_u16(buf, want, block_at + f.nplo_ca as i64, || mem.u16(block.wrapping_add(f.nplo_ca)));
                let pa = buf_u16(buf, want, block_at + f.nplo_pa as i64, || mem.u16(block.wrapping_add(f.nplo_pa)));
                if !(1..=200).contains(&ca) || !(1..=200).contains(&pa) {
                    continue;
                }
                if cls.kind == ObjKind::HumanManager {
                    l.managers.push((p, p));
                }
                l.staff.push(Found {
                    obj: p,
                    block,
                    uid,
                    ca,
                    pa,
                    female: false,
                    contract: buf_ptr(buf, want, ati + f.pero_full_contract as i64, || mem.ptr(p + f.pero_full_contract)),
                    dob: 0,
                });
                l.staff_addrs.push((p, uid));
                l.staff_addrs.push((block, uid));
            }
        }
    }

    // ---------- players ----------

    fn read_player(&self, m: &MemScan, fp: &Found) -> Person {
        let f = self.f;
        let (person, pl) = (fp.obj, fp.block);
        let mut e = Person {
            uid: fp.uid,
            ca: fp.ca as i32,
            pa: fp.pa as i32,
            is_player: true,
            person_addr: person,
            gender: if fp.female { 1 } else { 0 },
            ..Person::default()
        };
        self.read_common(m, person, &mut e);
        e.height = m.u16(pl.wrapping_add(f.plao_height)) as i32;
        if !(140..=220).contains(&e.height) {
            e.height = 0;
        }

        let attrs = pl.wrapping_add(f.plao_attrs);
        for (i, (_, off)) in PLAYER_ATTRS.iter().enumerate() {
            e.attributes[i] = decode::attribute(m.u8(attrs.wrapping_add(*off))) as i8;
        }
        for (i, (_, off)) in PLAYER_HIDDEN_ATTRS.iter().enumerate() {
            e.hidden[i] = decode::attribute(m.u8(attrs.wrapping_add(*off))) as i8;
        }
        e.foot_left = decode::attribute(m.u8(attrs.wrapping_add(fields::FOOT_LEFT)));
        e.foot_right = decode::attribute(m.u8(attrs.wrapping_add(fields::FOOT_RIGHT)));
        let positions = pl.wrapping_add(f.plao_positions);
        for (i, (_, off)) in POSITIONS.iter().enumerate() {
            let v = m.u8(positions.wrapping_add(*off));
            if (1..=20).contains(&v) {
                e.positions[i] = v as i8;
            }
        }

        // 0x234 is FM's transfer value (verified upstream against in-game amounts); 0x238 the asking price.
        e.value = decode::money_value(m.u32(pl.wrapping_add(f.plao_value)));
        e.asking_price = decode::money(m.u32(pl.wrapping_add(f.plao_asking_price)));
        let con = m.ptr(person + f.pero_full_contract);
        if con != 0 {
            let flags = m.u8(con + f.con_status_flags);
            e.listed = (flags & (1 << 0)) != 0 || (flags & (1 << 3)) != 0;
            e.loan_listed = (flags & (1 << 1)) != 0; // not verified in game yet
            e.not_for_sale = (flags & (1 << 4)) != 0;
            e.set_for_release = (flags & (1 << 5)) != 0;
        }
        e.cur_rep = m.u16(pl.wrapping_add(f.plao_cur_rep)) as i32;
        e.world_rep = m.u16(pl.wrapping_add(f.plao_world_rep)) as i32;
        // The contract's club is the owner. For loaned players it differs from where they play now;
        // the squad walk overwrites `club` with the current club.
        e.owner_club = e.club.clone();
        e
    }

    // ---------- staff ----------

    fn read_staff(&self, m: &MemScan, fs: &Found) -> Person {
        let f = self.f;
        let (person, st) = (fs.obj, fs.block);
        let mut e = Person { uid: fs.uid, ca: fs.ca as i32, pa: fs.pa as i32, is_player: false, person_addr: person, ..Person::default() };
        e.gender = if (m.u8(person + f.pero_gender) & f.gender_female_bit) != 0 { 1 } else { 0 };
        self.read_common(m, person, &mut e);
        let attrs = st.wrapping_add(f.nplo_attrs);
        for (i, (key, off)) in STAFF_ATTRS.iter().enumerate() {
            let raw = m.u8(attrs.wrapping_add(*off));
            e.staff_attributes[i] = if STAFF_ATTRS_RAW.contains(key) { decode::raw20(raw as i32) } else { decode::attribute(raw) } as i8;
        }
        // FM27 shows staff Adaptability under Mental; it is the personality value (raw 1-20).
        if e.adaptability > 0 {
            e.staff_attributes[STAFF_ATTRS.len()] = e.adaptability as i8;
        }

        let con = m.ptr(person + f.pero_full_contract);
        if con != 0 {
            e.job_id = m.u8(con + f.con_job) as i32;
            e.job = decode::job_name(e.job_id);
        }
        e.cur_rep = rep(m.u16(st.wrapping_add(f.nplo_cur_rep)) as i32);
        e.world_rep = rep(m.u16(st.wrapping_add(f.nplo_world_rep)) as i32);
        let prefs = m.ptr(person + f.pero_job_prefs);
        if prefs != 0 {
            let mut table = [0u8; JOB_PREF_GROUPS];
            if m.read_block(prefs, &mut table) {
                (e.preferred_jobs, e.job_preferences) = decode::job_preferences(Some(&table));
            }
        }
        e
    }

    /// Name, birth date, nationality, contract (wage, expiry, club) and personality.
    fn read_common(&self, m: &MemScan, person: u64, e: &mut Person) {
        let f = self.f;
        e.name = self.read_name(m, person);
        (e.birth_year, e.birth_doy) = decode::fm_date(m.u32(person + f.pero_dob));
        let nat = m.ptr(person + f.pero_nation);
        if nat != 0 {
            (e.nationality, e.nation_id) = self.nation_of.get_or_add(nat, |a| self.read_nation(m, a));
        }
        let con = m.ptr(person + f.pero_full_contract);
        if con != 0 {
            e.wage = decode::money(m.u32(con + f.con_weekly_wage));
            e.contract_expires = decode::fm_date_iso(m.u32(con + f.con_expiry), 2000);
        }
        let (club, rep, div) = self.resolve_club(m, person);
        e.club = club;
        e.club_rep = rep;
        e.division = div;
        e.ambition = decode::raw20(m.u8(person + f.pero_ambition) as i32);
        e.loyalty = decode::raw20(m.u8(person + f.pero_loyalty) as i32);
        e.professionalism = decode::raw20(m.u8(person + f.pero_professionalism) as i32);
        e.adaptability = decode::raw20(m.u8(person + f.pero_adaptability) as i32);
        e.pressure = decode::raw20(m.u8(person + f.pero_pressure) as i32);
        e.sportsmanship = decode::raw20(m.u8(person + f.pero_sportsmanship) as i32);
        e.temperament = decode::raw20(m.u8(person + f.pero_temperament) as i32);
        e.controversy = decode::raw20(m.u8(person + f.pero_controversy) as i32);
    }

    fn read_nation(&self, m: &MemScan, nat: u64) -> (Option<Name>, u32) {
        let f = self.f;
        let name = m.indirect_string(nat + f.nation_short_name).or_else(|| m.indirect_string(nat + f.nation_name));
        let id = m.u32(nat + f.obj_duni);
        (name.map(Arc::from), if id == 0xFFFF_FFFF { 0 } else { id })
    }

    pub(crate) fn read_name(&self, m: &MemScan, person: u64) -> Option<String> {
        let f = self.f;
        if let Some(common) = m.nested_string(person + f.pero_common_name) {
            return Some(common);
        }
        let first = m.nested_string(person + f.pero_first_name);
        let second = m.nested_string(person + f.pero_second_name);
        let name = [first, second].into_iter().flatten().collect::<Vec<_>>().join(" ");
        if name.is_empty() { None } else { Some(name) }
    }

    // ---------- clubs ----------

    /// Club through the contract chain: contract [person+0xA8] -> team [+0x10] -> club [+0x30].
    fn resolve_club(&self, m: &MemScan, person: u64) -> TeamClub {
        let f = self.f;
        let con = m.ptr(person + f.pero_full_contract);
        if con == 0 {
            return (None, 0, None);
        }
        let team = m.ptr(con + f.con_team);
        if team == 0 {
            return (None, 0, None);
        }
        self.team_club.get_or_add(team, |t| self.team_club_of(m, t))
    }

    /// A team's club name, reputation and competition.
    fn team_club_of(&self, m: &MemScan, team: u64) -> TeamClub {
        let f = self.f;
        let mut rep = m.u16(team + f.team_rep) as i32;
        if rep > 12000 {
            rep = 0;
        }
        let club = m.ptr(team + f.team_club);
        (if club == 0 { None } else { self.club_name_of(m, club) }, rep, self.comp_name_of(m, team))
    }

    /// A team's competition: the full name first (the short name drops the country for unlicensed
    /// leagues), the short name as a fallback.
    fn comp_name_of(&self, m: &MemScan, team: u64) -> Option<Name> {
        let f = self.f;
        for off in [f.team_comp, f.team_comp_alt] {
            let comp = m.ptr(team + off);
            if comp == 0 {
                continue;
            }
            let mut s = m.indirect_string(comp + f.comp_name);
            if !decode::plausible_name(s.as_deref()) {
                s = m.indirect_string(comp + f.comp_short_name);
            }
            if decode::plausible_name(s.as_deref()) {
                return s.map(Arc::from);
            }
        }
        None
    }

    /// A club object: a team vector of 1..64 teams and a readable name. The vector comes from the
    /// copied block (`at` is the object's index in `buf`) when it lies inside it.
    fn is_club(&self, m: &MemScan, buf: &[u8], len: usize, at: i64, p: u64) -> bool {
        let f = self.f;
        let tb = buf_ptr(buf, len, at + f.club_teams_begin as i64, || m.ptr(p + f.club_teams_begin));
        let te = buf_ptr(buf, len, at + f.club_teams_end as i64, || m.ptr(p + f.club_teams_end));
        if !(tb != 0 && te > tb && (te - tb).is_multiple_of(8) && (1..=64).contains(&((te - tb) / 8))) {
            return false;
        }
        // The name as club_name_of reads it, its pointers taken from the copied block.
        let string_at = |ptr: u64| if ptr == 0 { None } else { m.c_str(ptr.wrapping_add(4), 128) };
        let name = string_at(buf_ptr(buf, len, at + f.club_name as i64, || m.ptr(p + f.club_name)))
            .or_else(|| string_at(buf_ptr(buf, len, at + f.club_short_name as i64, || m.ptr(p + f.club_short_name))));
        decode::plausible_name(name.as_deref())
    }

    pub(crate) fn club_name_of(&self, m: &MemScan, club: u64) -> Option<Name> {
        if club == 0 {
            return None;
        }
        let f = self.f;
        let name = m.indirect_string(club + f.club_name).or_else(|| m.indirect_string(club + f.club_short_name));
        if decode::plausible_name(name.as_deref()) { name.map(Arc::from) } else { None }
    }

    /// Link players to the club whose squad they are in: clubs found by shape during the scan, then
    /// the clubs on players' contracts. Squad entries are not always person pointers, so an entry is
    /// also probed for a pointer field that points at a known person (upstream, 15-07-2026). The
    /// clubs are read in parallel; what each one holds is then applied in club order, so ties
    /// between squads are settled as they always were.
    #[allow(clippy::too_many_arguments)]
    fn walk_squads(
        &self,
        mem: &MemScan,
        pool: &rayon::ThreadPool,
        owners: &FxHashMap<u32, Option<Name>>,
        person_to_uid: &FxHashMap<u64, u32>,
        shape_clubs: &[u64],
        contract_clubs: &[u64],
        managers: &[(u64, u64)],
        result: &mut ScanResult,
    ) -> FxHashMap<u32, Squad> {
        let mut squad: FxHashMap<u32, Squad> = FxHashMap::default();
        let manager_addrs: FxHashSet<u64> = managers.iter().flat_map(|&(o, p)| [o, p]).collect();
        let mut clubs: OrderedSet<u64> = OrderedSet::new();
        for &c in shape_clubs.iter().chain(contract_clubs) {
            clubs.add(c);
        }
        let per_club: Vec<Option<Vec<SquadEvent>>> =
            pool.install(|| clubs.items.par_iter().map(|&c| self.read_club_squads(mem, c, person_to_uid, &manager_addrs)).collect());
        for events in per_club.into_iter().flatten() {
            for e in events {
                if e.manager {
                    if result.my_club.is_none() || e.tt == 0 {
                        result.my_club = Some(e.club);
                    }
                } else {
                    pick_squad(&mut squad, owners, e);
                }
            }
        }
        result.log.push(format!("Squad walk: {} players linked to clubs.", n0(squad.len() as i64)));
        squad
    }

    /// A club's squad entries and human-manager teams, in team order (None: not a club).
    fn read_club_squads(&self, mem: &MemScan, club: u64, person_to_uid: &FxHashMap<u64, u32>, manager_addrs: &FxHashSet<u64>) -> Option<Vec<SquadEvent>> {
        let f = self.f;
        let mut events = Vec::new();
        let cname = self.club_name_of(mem, club)?;
        let tb = mem.ptr(club + f.club_teams_begin);
        let te = mem.ptr(club + f.club_teams_end);
        if tb == 0 || te <= tb || !(te - tb).is_multiple_of(8) || (te - tb) / 8 > 64 {
            return None;
        }
        for ti in 0..(te - tb) / 8 {
            let team = mem.ptr(tb + ti * 8);
            if team == 0 {
                continue;
            }
            let tt = mem.u8(team + f.team_type) as i32;
            let mut trep = mem.u16(team + f.team_rep) as i32;
            if trep > 12000 {
                trep = 0;
            }
            let mgr = mem.ptr(team + f.team_manager);
            if mgr != 0 && manager_addrs.contains(&mgr) {
                events.push(SquadEvent { manager: true, uid: 0, club: cname.clone(), tt, rep: 0, div: None });
            }
            let div = self.comp_name_of(mem, team);
            let pb = mem.ptr(team + f.team_players_begin);
            let pe = mem.ptr(team + f.team_players_end);
            if pb == 0 || pe <= pb || !(pe - pb).is_multiple_of(8) || (pe - pb) / 8 > 200 {
                continue;
            }
            for pi in 0..(pe - pb) / 8 {
                let entry = mem.ptr(pb + pi * 8);
                if entry == 0 {
                    continue;
                }
                let uid = match person_to_uid.get(&entry) {
                    Some(&u) => u,
                    None => {
                        let mut hit = None;
                        let mut off = 0u64;
                        while off <= 0x80 && hit.is_none() {
                            let q = mem.ptr(entry.wrapping_add(off));
                            if q != 0 {
                                hit = person_to_uid.get(&q).copied();
                            }
                            off += 8;
                        }
                        match hit {
                            Some(u) => u,
                            None => continue,
                        }
                    }
                };
                events.push(SquadEvent { manager: false, uid, club: cname.clone(), tt, rep: trep, div: div.clone() });
            }
        }
        Some(events)
    }

    /// FM's current date. First the transfer manager's (see fields::TRANSFER_MANAGER_TYPE): FM's
    /// own "today", two copies that must agree. Else my team's fixture schedule
    /// ([team+0xA0]+0x94), which is not today: on 27.2 it held the last match (28 Jan with FM on
    /// 1 Feb), so ages around a birthday came out a year low.
    fn find_game_date(&self, mem: &MemScan, my_team: u64, transfer_managers: &[u64], result: &mut ScanResult) {
        let f = self.f;
        result.game_date = None;
        result.game_date_source = GameDateSource::None;
        let near = |y: i32, year: i32| y >= year - 1 && y <= year + 1;
        let mut dates: Vec<u32> = transfer_managers
            .iter()
            .filter_map(|&tm| {
                let raw = mem.u32(tm + f.transfer_today);
                (raw == mem.u32(tm + f.transfer_today + 4)).then_some(raw)
            })
            .filter(|&raw| near(decode::fm_date(raw).0, result.game_year))
            .collect();
        dates.sort_unstable();
        dates.dedup();
        if transfer_managers.len() != 1 || dates.len() != 1 {
            result.log.push(format!(
                "FM's transfer manager: {} found, {} usable dates (expected 1 and 1).",
                transfer_managers.len(),
                dates.len()
            ));
        }
        if let [raw] = dates[..] {
            let (y, d) = decode::fm_date(raw);
            result.game_date = Some(Date::from_ordinal(y, d));
            result.game_date_source = GameDateSource::Game;
            result.game_year = y;
            return;
        }
        if my_team == 0 {
            return;
        }
        let sched = mem.ptr(my_team + f.team_schedule);
        if sched == 0 {
            return;
        }
        for off in [f.sched_next_match, f.sched_next_match_alt] {
            let (y, d) = decode::fm_date(mem.u32(sched + off));
            if !near(y, result.game_year) {
                continue;
            }
            result.game_date = Some(Date::from_ordinal(y, d));
            result.game_date_source = GameDateSource::Schedule;
            result.game_year = y;
            return;
        }
    }
}

fn rep(v: i32) -> i32 {
    if (1..=10000).contains(&v) { v } else { 0 }
}

/// Which squad wins for a player. Within one club: the highest team (lowest team type). Across two
/// clubs the player is on loan, and the club that is not the contract owner is where he plays.
fn pick_squad(squad: &mut FxHashMap<u32, Squad>, owners: &FxHashMap<u32, Option<Name>>, e: SquadEvent) {
    let owner = owners.get(&e.uid).and_then(|o| o.as_deref());
    let Some(cur) = squad.get(&e.uid) else {
        squad.insert(e.uid, Squad { club: e.club, tt: e.tt, rep: e.rep, div: e.div });
        return;
    };
    let take = if cur.club == e.club {
        e.tt < cur.tt
    } else {
        let cur_is_owner = owner.is_some_and(|o| &*cur.club == o);
        let new_is_owner = owner.is_some_and(|o| &*e.club == o);
        if cur_is_owner == new_is_owner { e.tt < cur.tt } else { cur_is_owner }
    };
    if take {
        squad.insert(e.uid, Squad { club: e.club, tt: e.tt, rep: e.rep, div: e.div });
    }
}

/// .NET's Math.Round(progress, 3) for progress lines.
pub fn round_progress(p: f64) -> f64 {
    round_even(p, 3)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_inside_the_copied_block_come_from_it() {
        let mut buf = [0u8; 32];
        buf[10..12].copy_from_slice(&147u16.to_le_bytes());
        buf[16..24].copy_from_slice(&0x1234_5678_9ABCu64.to_le_bytes());
        buf[31] = 0x10;
        // A value read from the block never touches FM's memory.
        let never = || -> u64 { panic!("read FM's memory") };
        assert_eq!(buf_u16(&buf, buf.len(), 10, || never() as u16), 147);
        assert_eq!(buf_ptr(&buf, buf.len(), 16, never), 0x1234_5678_9ABC);
        assert_eq!(buf_u8(&buf, buf.len(), 31, || never() as u8), 0x10);
        // Only the copied length counts, not the buffer's size.
        assert_eq!(buf_u16(&buf, 12, 10, || never() as u16), 147);
    }

    #[test]
    fn values_past_the_copied_block_are_read_from_memory() {
        let buf = [0u8; 32];
        // Each of these needs FM's memory.
        assert_eq!(buf_u16(&buf, 11, 10, || 7), 7);
        assert_eq!(buf_ptr(&buf, buf.len(), 28, || 8), 8);
        assert_eq!(buf_u8(&buf, buf.len(), -1, || 9), 9);
        assert_eq!(buf_u32(&buf, buf.len(), 30, || 10), 10);
    }
}
