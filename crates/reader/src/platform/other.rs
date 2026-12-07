//! Other systems: the reader only reads Football Manager on Windows (on macOS one process cannot read
//! another; upstream loads a module inside FM instead, not ported yet). Everything here reports
//! "not running", so the crate still builds and its pure parts can be tested anywhere.

use crate::date::DateTime;

pub struct GameProcess {
    pub pid: u32,
}

impl GameProcess {
    pub fn open(_pid: u32) -> Result<GameProcess, u32> {
        Err(1)
    }
    pub fn handle(&self) -> isize {
        0
    }
}

pub fn error_text(code: u32) -> String {
    format!("error {code}")
}

pub fn find_fm() -> (Option<u32>, bool) {
    (None, false)
}

pub fn memory_status() -> (u64, u64, u32) {
    (0, 0, 0)
}

pub fn regions(_proc: isize) -> Vec<(u64, u64)> {
    Vec::new()
}

#[derive(Default, Debug, Clone)]
pub struct Modules {
    pub ga_base: u64,
    pub ga_end: u64,
    pub gp_base: u64,
    pub gp_end: u64,
    pub gp_path: Option<String>,
}

pub fn find_modules(_h: isize) -> Modules {
    Modules::default()
}

/// # Safety
/// Never touches `dst`.
pub unsafe fn read_raw(_proc: isize, _addr: u64, _dst: *mut u8, _len: usize) -> bool {
    false
}

pub fn capture_snapshot(_game: &GameProcess) -> Result<(isize, isize), String> {
    Err("snapshots need Windows".to_string())
}

pub fn free_snapshot(_snap: isize, _clone: isize) {}

pub fn file_version(_path: &str) -> Result<Option<(Option<String>, i32, i32)>, String> {
    Ok(None)
}

pub fn local_now() -> Option<DateTime> {
    None
}

pub struct ScanMutex {
    _not_send: std::marker::PhantomData<*const ()>,
}

impl ScanMutex {
    pub fn try_acquire() -> Result<Option<ScanMutex>, String> {
        Ok(Some(ScanMutex { _not_send: std::marker::PhantomData }))
    }
}
