//! Read-only memory access to the FM process. Adapted from FMSuperScout (MIT). The platform part
//! (platform/windows.rs) provides the regions, the module map, raw reads and the snapshot; the typed
//! reads, the page cache, class recognition and FM's string layouts are here.
//!
//! Every read goes through the operating system (ReadProcessMemory) and returns 0/false for an
//! invalid address. Nothing is ever written to the game.

use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicIsize, AtomicU64, Ordering};
use std::time::Instant;

use crate::date::fmt::n0;
use crate::fields::Fields;
use crate::platform::{self, GameProcess};

/// What a database object found by the scan is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObjKind {
    None,
    Player,
    Staff,
    HumanManager,
}

/// A recognised object class and where its field blocks are, counted from the address `p` where
/// the scan found the vtable. On Windows p is the person part (MSVC offset trick, see
/// [`MemScan::dynamic_offset_from_vtable`]).
#[derive(Debug, Clone, Copy)]
pub struct ObjClass {
    pub kind: ObjKind,
    /// player or staff block (plao_* / nplo_*) = p + block_off
    pub block_off: i64,
    /// key in the class histogram (diagnostics), 0 = none
    pub hist: i32,
}

/// Upper bound for parallel read threads.
pub const MAX_WORKERS: usize = 8;
/// Read block per worker: ReadProcessMemory is expensive per call, so big blocks.
pub const CHUNK_BYTES: usize = 32 * 1024 * 1024;

pub const PAGE_SIZE: usize = 4096;
const CACHE_PAGES: usize = 256; // per thread: 1 MB, direct-mapped by page number

// ---------- page cache ----------
//
// Every ReadProcessMemory call costs about a microsecond, whatever its size, and reading a person
// takes a couple of hundred small reads that mostly fall in the same few pages (the person, its
// player block, its contract, club and nation). So small reads fetch the whole 4 KB page once and
// serve the rest from it. Windows grants or refuses access per page, so a read inside a page
// succeeds exactly when reading the page does: the results are the same as reading directly.
// Each thread has its own cache (no locks); it is dropped when the reads switch process or a new
// MemScan starts (each has its own key).

struct PageCache {
    tags: Box<[u64; CACHE_PAGES]>, // page number + 1; 0 = empty
    data: Vec<u8>,
    key: u64,
}

thread_local! {
    static PAGES: RefCell<PageCache> = RefCell::new(PageCache { tags: Box::new([0; CACHE_PAGES]), data: Vec::new(), key: 0 });
    static BYPASS: Cell<bool> = const { Cell::new(false) };
}

/// Cache keys: unique per MemScan and per switch of its read source.
static NEXT_KEY: AtomicU64 = AtomicU64::new(1);

/// Set on a thread whose small reads are scattered one-offs (the scan pass checking a possible
/// club): fetching a whole page for each would cost more than it saves.
pub fn set_bypass_page_cache(on: bool) {
    BYPASS.with(|b| b.set(on));
}

pub struct MemScan<'g> {
    game: &'g GameProcess,
    /// The read source: the live process, or the snapshot's clone.
    proc: AtomicIsize,
    snap: isize,
    va_clone: isize,
    pub snapshotted: bool,

    /// Regions to scan for database objects (FM's heap).
    pub scan_regions: Vec<(u64, u64)>,

    pub ga_base: u64, // GameAssembly (Unity/C# layer)
    pub ga_end: u64,
    pub gp_base: u64, // game_plugin (native C++ database: person objects live here)
    pub gp_end: u64,
    pub gp_path: Option<String>, // file path of game_plugin (version detection)

    // Fast lower/upper bound spanning exactly the two modules where database objects have their
    // vtable. Most 8-byte words in the heap are small numbers far below this, so the scan's hot
    // loop rejects them with one comparison before the exact in_gp/in_ga check.
    lo_mod: u64,
    hi_mod: u64,

    // Cached module images for vtable/meta lookups without a syscall per candidate.
    gp: Option<Vec<u8>>, // game_plugin.dll
    ga: Option<Vec<u8>>, // GameAssembly.dll

    /// Set when the image cache was skipped on purpose (little free memory), for the log.
    pub image_note: Option<String>,
    /// Why the snapshot failed (None = it worked or was not asked for).
    pub snapshot_error: Option<String>,
    /// How long opening took, step by step (for the log).
    pub open_timings: String,

    cache_key: AtomicU64,
}

impl<'g> MemScan<'g> {
    pub fn new(game: &'g GameProcess, use_snapshot: bool) -> MemScan<'g> {
        let mut m = MemScan {
            game,
            proc: AtomicIsize::new(game.handle()),
            snap: 0,
            va_clone: 0,
            snapshotted: false,
            scan_regions: Vec::new(),
            ga_base: 0,
            ga_end: 0,
            gp_base: 0,
            gp_end: 0,
            gp_path: None,
            lo_mod: 0,
            hi_mod: 0,
            gp: None,
            ga: None,
            image_note: None,
            snapshot_error: None,
            open_timings: String::new(),
            cache_key: AtomicU64::new(NEXT_KEY.fetch_add(1, Ordering::Relaxed)),
        };
        let clock = Instant::now();
        if use_snapshot {
            m.try_snapshot(); // points proc at the clone; regions and reads then come from it
        }
        let snapshot = clock.elapsed().as_millis() as i64;
        // The region list and the module images do not depend on each other: build them side by side.
        let proc = m.proc.load(Ordering::Relaxed);
        let (regions, regions_ms, modules_ms, images_ms) = std::thread::scope(|s| {
            let region_task = s.spawn(|| {
                let r = platform::regions(proc);
                (r, clock.elapsed().as_millis() as i64 - snapshot)
            });
            let mods = platform::find_modules(game.handle()); // module addresses are the same in the clone
            m.ga_base = mods.ga_base;
            m.ga_end = mods.ga_end;
            m.gp_base = mods.gp_base;
            m.gp_end = mods.gp_end;
            m.gp_path = mods.gp_path;
            m.set_module_bounds();
            let modules = clock.elapsed().as_millis() as i64;
            let (gp_base, gp_end, ga_base, ga_end) = (m.gp_base, m.gp_end, m.ga_base, m.ga_end);
            let gp_task = s.spawn(move || cache_image(proc, gp_base, gp_end, "game_plugin.dll"));
            let (ga, ga_note) = cache_image(proc, ga_base, ga_end, "GameAssembly.dll");
            let (gp, gp_note) = gp_task.join().unwrap_or((None, None));
            m.ga = ga;
            m.gp = gp;
            // As before: the last note written wins (game_plugin's finishes last more often).
            m.image_note = gp_note.or(ga_note);
            let images = clock.elapsed().as_millis() as i64;
            let (regions, regions_ms) = region_task.join().unwrap_or((Vec::new(), 0));
            (regions, regions_ms, modules - snapshot, images - modules)
        });
        m.scan_regions = regions;
        let mb = (m.gp.as_ref().map_or(0, |v| v.len()) + m.ga.as_ref().map_or(0, |v| v.len())) / (1024 * 1024);
        m.open_timings = format!(
            "snapshot {snapshot} ms, then side by side: regions {regions_ms} ms ({}); modules {modules_ms} ms, images {images_ms} ms ({} MB)",
            n0(m.scan_regions.len() as i64),
            n0(mb as i64)
        );
        m
    }

    fn try_snapshot(&mut self) {
        match platform::capture_snapshot(self.game) {
            Ok((snap, clone)) => {
                self.snap = snap;
                self.va_clone = clone;
                self.proc.store(clone, Ordering::Relaxed);
                self.drop_page_cache();
                self.snapshotted = true;
            }
            Err(e) => self.snapshot_error = Some(e), // fall back to reading live
        }
    }

    /// Release the clone as soon as the scan is done: while it lives, every page FM changes costs a
    /// copy. Reads fall back to the live process afterwards.
    pub fn release_snapshot(&mut self) {
        if !self.snapshotted {
            return;
        }
        self.snapshotted = false;
        self.proc.store(self.game.handle(), Ordering::Relaxed);
        self.drop_page_cache();
        platform::free_snapshot(self.snap, self.va_clone);
        self.va_clone = 0;
        self.snap = 0;
    }

    /// Forget every cached page (the reads now come from another process handle).
    fn drop_page_cache(&self) {
        self.cache_key.store(NEXT_KEY.fetch_add(1, Ordering::Relaxed), Ordering::Relaxed);
    }

    fn set_module_bounds(&mut self) {
        let (mut lo, mut hi) = (u64::MAX, 0u64);
        if self.gp_base != 0 {
            lo = lo.min(self.gp_base);
            hi = hi.max(self.gp_end);
        }
        if self.ga_base != 0 {
            lo = lo.min(self.ga_base);
            hi = hi.max(self.ga_end);
        }
        self.lo_mod = if lo == u64::MAX { 0 } else { lo };
        self.hi_mod = hi;
    }

    #[inline]
    pub fn in_ga(&self, addr: u64) -> bool {
        addr >= self.ga_base && addr < self.ga_end
    }
    #[inline]
    pub fn in_gp(&self, addr: u64) -> bool {
        self.gp_base != 0 && addr >= self.gp_base && addr < self.gp_end
    }
    pub fn mod_lo(&self) -> u64 {
        self.lo_mod
    }
    pub fn mod_hi(&self) -> u64 {
        self.hi_mod
    }

    #[inline]
    fn read_raw(&self, addr: u64, dst: &mut [u8]) -> bool {
        unsafe { platform::read_raw(self.proc.load(Ordering::Relaxed), addr, dst.as_mut_ptr(), dst.len()) }
    }

    /// Read a whole block. False for an invalid address (never crashes).
    pub fn read_block(&self, addr: u64, buf: &mut [u8]) -> bool {
        self.read_raw(addr, buf)
    }

    /// A small read through the page cache; one that spans two pages is read directly.
    fn read_small(&self, addr: u64, dst: &mut [u8]) -> bool {
        if addr == 0 {
            return false;
        }
        let len = dst.len();
        let off = (addr & (PAGE_SIZE as u64 - 1)) as usize;
        if off + len > PAGE_SIZE || BYPASS.with(|b| b.get()) {
            return self.read_raw(addr, dst);
        }
        let page = addr / PAGE_SIZE as u64;
        PAGES.with(|c| {
            let mut c = c.borrow_mut();
            let key = self.cache_key.load(Ordering::Relaxed);
            if c.key != key {
                c.tags.fill(0);
                c.key = key;
            }
            if c.data.is_empty() {
                c.data = vec![0u8; CACHE_PAGES * PAGE_SIZE];
            }
            let slot = (page % CACHE_PAGES as u64) as usize;
            let at = slot * PAGE_SIZE;
            if c.tags[slot] != page + 1 {
                let ok = self.read_raw(page * PAGE_SIZE as u64, &mut c.data[at..at + PAGE_SIZE]);
                if !ok {
                    // Not readable as a whole page: read the bytes themselves, as before the cache.
                    c.tags[slot] = 0;
                    return self.read_raw(addr, dst);
                }
                c.tags[slot] = page + 1;
            }
            dst.copy_from_slice(&c.data[at + off..at + off + len]);
            true
        })
    }

    #[inline]
    pub fn ptr(&self, a: u64) -> u64 {
        let mut b = [0u8; 8];
        if self.read_small(a, &mut b) { u64::from_le_bytes(b) } else { 0 }
    }
    #[inline]
    pub fn u32(&self, a: u64) -> u32 {
        let mut b = [0u8; 4];
        if self.read_small(a, &mut b) { u32::from_le_bytes(b) } else { 0 }
    }
    #[inline]
    pub fn i32(&self, a: u64) -> i32 {
        self.u32(a) as i32
    }
    #[inline]
    pub fn u16(&self, a: u64) -> u16 {
        let mut b = [0u8; 2];
        if self.read_small(a, &mut b) { u16::from_le_bytes(b) } else { 0 }
    }
    #[inline]
    pub fn u8(&self, a: u64) -> u8 {
        let mut b = [0u8; 1];
        if self.read_small(a, &mut b) { b[0] } else { 0 }
    }

    /// Nested FM string: [addr] -> outer, [outer] -> inner, UTF-8 string at inner+4.
    pub fn nested_string(&self, addr: u64) -> Option<String> {
        let outer = self.ptr(addr);
        if outer == 0 {
            return None;
        }
        let inner = self.ptr(outer);
        if inner == 0 {
            return None;
        }
        self.c_str(inner.wrapping_add(4), 128)
    }

    /// Indirect FM string: [addr] -> ptr, UTF-8 string at ptr+4.
    pub fn indirect_string(&self, addr: u64) -> Option<String> {
        let p = self.ptr(addr);
        if p == 0 {
            return None;
        }
        self.c_str(p.wrapping_add(4), 128)
    }

    pub fn c_str(&self, addr: u64, max_len: usize) -> Option<String> {
        let mut max_len = max_len.clamp(32, 256);
        let mut buf = [0u8; 256];
        if !self.read_small(addr, &mut buf[..max_len]) {
            // Fallback: read less (the string can sit right before the end of a region).
            max_len = 32;
            if !self.read_small(addr, &mut buf[..max_len]) {
                return None;
            }
        }
        let n = buf[..max_len].iter().position(|&b| b == 0).unwrap_or(max_len);
        if n == 0 {
            return None;
        }
        let s = String::from_utf8_lossy(&buf[..n]);
        let t = s.trim();
        if t.is_empty() { None } else { Some(t.to_string()) }
    }

    // Fast image reads (out of range: single read). Bounds are checked as (addr - base) so a corrupt
    // pointer near u64::MAX cannot wrap around into a bad index (upstream issue #16).
    fn img_slice(&self, addr: u64, n: u64) -> Option<&[u8]> {
        if let Some(gp) = &self.gp
            && addr >= self.gp_base
            && (addr - self.gp_base).checked_add(n).is_some_and(|e| e <= gp.len() as u64)
        {
            let i = (addr - self.gp_base) as usize;
            return Some(&gp[i..i + n as usize]);
        }
        if let Some(ga) = &self.ga
            && addr >= self.ga_base
            && (addr - self.ga_base).checked_add(n).is_some_and(|e| e <= ga.len() as u64)
        {
            let i = (addr - self.ga_base) as usize;
            return Some(&ga[i..i + n as usize]);
        }
        None
    }

    fn img_ptr(&self, addr: u64) -> u64 {
        match self.img_slice(addr, 8) {
            Some(s) => u64::from_le_bytes(s.try_into().unwrap()),
            None => self.ptr(addr),
        }
    }

    fn img_i32(&self, addr: u64) -> i32 {
        match self.img_slice(addr, 4) {
            Some(s) => i32::from_le_bytes(s.try_into().unwrap()),
            None => self.i32(addr),
        }
    }

    /// The MSVC meta-offset trick: meta = [vtable - 8]; the int32 at meta + 4 is the distance from
    /// this (person) part to the object start, fixed per class. Read from the cached module images,
    /// so no syscall.
    #[inline]
    pub fn dynamic_offset_from_vtable(&self, vtable: u64) -> i32 {
        let meta = self.img_ptr(vtable.wrapping_sub(8));
        if meta == 0 {
            return 0;
        }
        self.img_i32(meta.wrapping_add(4))
    }

    /// The class of the object with this vtable. None = not a database object. Kind None with a hist
    /// = another database object (possibly a club, recognised by shape).
    #[inline]
    pub fn classify(&self, vt: u64, f: &Fields) -> Option<ObjClass> {
        let off = self.dynamic_offset_from_vtable(vt);
        if off == 0 {
            return None;
        }
        Some(class_of(off, f))
    }

    /// Vtables of a game_plugin class by RTTI name; empty without the image cache.
    pub fn game_plugin_vtables(&self, decorated_name: &str) -> Vec<u64> {
        vtables_of_type(self.gp.as_deref(), self.gp_base, decorated_name)
    }

    /// Version of game_plugin.dll (for example 27.0.x): (version string, major, minor).
    pub fn game_version_info(&self) -> Result<(Option<String>, i32, i32), String> {
        let Some(path) = self.gp_path.as_deref().filter(|p| !p.is_empty()) else { return Ok((None, 0, 0)) };
        Ok(platform::file_version(path)?.unwrap_or((None, 0, 0)))
    }
}

impl Drop for MemScan<'_> {
    fn drop(&mut self) {
        self.release_snapshot();
    }
}

/// The class for a class offset (no cache needed: it only depends on the offset).
pub fn class_of(off: i32, f: &Fields) -> ObjClass {
    let kind = if off == f.player_offset || off == f.player_staff_offset {
        ObjKind::Player
    } else if off == f.staff_offset {
        ObjKind::Staff
    } else if off == f.human_manager_offset {
        ObjKind::HumanManager
    } else {
        ObjKind::None
    };
    ObjClass { kind, block_off: -(off as i64), hist: if off > 0 && off < 0x2000 { off } else { 0 } }
}

/// Copy a module image in 8 MB pieces (an unreadable piece stays zero). Skipped (None, with a note)
/// when there is little free physical memory: lookups then fall back to single reads, slower but
/// the scan still works and the allocation does not add to the memory pressure.
fn cache_image(proc: isize, start: u64, end: u64, name: &str) -> (Option<Vec<u8>>, Option<String>) {
    if start == 0 || end <= start {
        return (None, None);
    }
    let len64 = end - start;
    if len64 > i32::MAX as u64 {
        return (None, None);
    }
    let len = len64 as usize;
    let (avail_phys, _, _) = platform::memory_status();
    if avail_phys != 0 && (len as u64) * 2 > avail_phys {
        let note = format!(
            "image cache for {name} ({} MB) skipped: only {} MB free, using single reads (slower)",
            len / (1024 * 1024),
            avail_phys / (1024 * 1024)
        );
        return (None, Some(note));
    }
    let mut image: Vec<u8> = Vec::new();
    if image.try_reserve_exact(len).is_err() {
        let note = format!("image cache for {name} ({} MB) not allocated (out of memory), using single reads (slower)", len / (1024 * 1024));
        return (None, Some(note));
    }
    image.resize(len, 0);
    const CHUNK: usize = 8 * 1024 * 1024;
    let mut done = 0;
    while done < len {
        let want = CHUNK.min(len - done);
        let piece = &mut image[done..done + want];
        if !unsafe { platform::read_raw(proc, start + done as u64, piece.as_mut_ptr(), want) } {
            piece.fill(0);
        }
        done += want;
    }
    (Some(image), None)
}

/// The indexes of the `W`-byte little-endian words equal to `want` among words `first..=last` of
/// `hay` (word k = bytes k*W..k*W+W). Blocks without a match are skipped with a branch-free compare
/// that vectorises, so a 300 MB image is searched at memory speed.
fn find_words<const W: usize>(hay: &[u8], first: usize, last: usize, want: u64) -> Vec<usize> {
    let mut out = Vec::new();
    if last < first || (last + 1) * W > hay.len() {
        return out;
    }
    let value = |c: &[u8; W]| -> u64 {
        let mut b = [0u8; 8];
        b[..W].copy_from_slice(c);
        u64::from_le_bytes(b)
    };
    const BLOCK: usize = 512;
    let bytes = &hay[first * W..(last + 1) * W];
    for (bi, block) in bytes.chunks(BLOCK * W).enumerate() {
        let any = block.as_chunks::<W>().0.iter().fold(false, |acc, c| acc | (value(c) == want));
        if any {
            for (k, c) in block.as_chunks::<W>().0.iter().enumerate() {
                if value(c) == want {
                    out.push(first + bi * BLOCK + k);
                }
            }
        }
    }
    out
}

#[inline]
fn u32_at(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes(b[i..i + 4].try_into().unwrap())
}

/// The vtables of a class in a module image, by its MSVC RTTI name (".?AVNAME@@"): the name is in
/// the class's type descriptor, a complete object locator refers to that descriptor, and the slot
/// just before a vtable points at the locator. Only the primary vtable (offset 0) counts. `image` is
/// the module as mapped in memory, so an index into it is an RVA.
pub fn vtables_of_type(image: Option<&[u8]>, image_base: u64, decorated_name: &str) -> Vec<u64> {
    let mut result = Vec::new();
    let Some(image) = image else { return result };
    let mut name = decorated_name.as_bytes().to_vec();
    name.push(0);
    for pos in memchr::memmem::find_iter(image, &name) {
        if pos < 16 || image.len() < 24 {
            continue;
        }
        let descriptor = (pos - 16) as u64; // the name follows two pointers
        // Locator at i (i % 4 == 0, i + 24 <= len): signature 1, offset, cdOffset, type descriptor
        // RVA (at i + 12, the word searched for), class RVA, own RVA.
        for w in find_words::<4>(image, 3, (image.len() - 24) / 4 + 3, descriptor) {
            let i = (w - 3) * 4;
            if u32_at(image, i) != 1 || u32_at(image, i + 20) != i as u32 || u32_at(image, i + 4) != 0 {
                continue;
            }
            let locator = image_base + i as u64;
            // Vtable slots (j % 8 == 0, j + 16 <= len) pointing at the locator.
            if image.len() >= 16 {
                for j in find_words::<8>(image, 0, (image.len() - 16) / 8, locator) {
                    result.push(image_base + (j * 8) as u64 + 8);
                }
            }
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fields::SEARCH_SESSION_TYPE;

    /// A module image with one class: its name, a locator for it and a vtable.
    fn image(name: &str, locator_offset: u32) -> (Vec<u8>, u64) {
        let image_base: u64 = 0x7FFE_0000_0000;
        let mut image = vec![0u8; 0x400];
        // Type descriptor at 0x100: two pointers, then the name.
        let n = name.as_bytes();
        image[0x110..0x110 + n.len()].copy_from_slice(n);
        // Complete object locator at 0x200.
        image[0x200..0x204].copy_from_slice(&1u32.to_le_bytes());
        image[0x204..0x208].copy_from_slice(&locator_offset.to_le_bytes());
        image[0x20C..0x210].copy_from_slice(&0x100u32.to_le_bytes());
        image[0x214..0x218].copy_from_slice(&0x200u32.to_le_bytes());
        // The slot before the vtable (at 0x308) points at the locator.
        image[0x300..0x308].copy_from_slice(&(image_base + 0x200).to_le_bytes());
        (image, image_base)
    }

    #[test]
    fn finds_a_class_vtable_by_its_rtti_name() {
        let (img, base) = image(SEARCH_SESSION_TYPE, 0);
        assert_eq!(vtables_of_type(Some(&img), base, SEARCH_SESSION_TYPE), vec![base + 0x308]);
    }

    #[test]
    fn ignores_other_classes_secondary_vtables_and_a_missing_image() {
        let (img, base) = image(".?AVPERSON_SEARCH_EDIT_SESSION_HELPER@@", 0);
        assert!(vtables_of_type(Some(&img), base, SEARCH_SESSION_TYPE).is_empty());
        let (secondary, secondary_base) = image(SEARCH_SESSION_TYPE, 16);
        assert!(vtables_of_type(Some(&secondary), secondary_base, SEARCH_SESSION_TYPE).is_empty());
        assert!(vtables_of_type(None, 0, SEARCH_SESSION_TYPE).is_empty());
    }
}
