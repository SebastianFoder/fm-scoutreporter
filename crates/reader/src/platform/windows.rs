//! Windows part: ReadProcessMemory on fm.exe. ReadProcessMemory reads in kernel mode and returns
//! false for a bad address, so it is completely crash-safe: the approach external FM editors use.
//! Only read rights are ever asked for; nothing is written to the game. Adapted from FMSuperScout
//! (MIT).

use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, FILETIME, HANDLE, HMODULE, SYSTEMTIME};
use windows_sys::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW, VS_FIXEDFILEINFO};
use windows_sys::Win32::System::Diagnostics::Debug::{
    FormatMessageW, ReadProcessMemory, FORMAT_MESSAGE_FROM_SYSTEM, FORMAT_MESSAGE_IGNORE_INSERTS,
};
use windows_sys::Win32::System::Diagnostics::ProcessSnapshotting::{
    PssCaptureSnapshot, PssFreeSnapshot, PssQuerySnapshot, HPSS, PSS_CAPTURE_VA_CLONE, PSS_QUERY_VA_CLONE_INFORMATION,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Memory::{VirtualQueryEx, MEMORY_BASIC_INFORMATION};
use windows_sys::Win32::System::ProcessStatus::{
    EnumProcessModulesEx, GetModuleBaseNameW, GetModuleFileNameExW, GetModuleInformation, LIST_MODULES_ALL, MODULEINFO,
};
use windows_sys::Win32::System::SystemInformation::{GetLocalTime, GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows_sys::Win32::System::Threading::{
    CreateMutexW, GetCurrentProcess, GetProcessTimes, OpenProcess, QueryFullProcessImageNameW, ReleaseMutex,
    WaitForSingleObject, PROCESS_NAME_WIN32,
};

use crate::date::{Date, DateTime};

const PROCESS_VM_READ: u32 = 0x0010;
const PROCESS_QUERY_INFORMATION: u32 = 0x0400;
const PROCESS_DUP_HANDLE: u32 = 0x0040;
const PROCESS_CREATE_PROCESS: u32 = 0x0080; // needed for the VA clone (PssCaptureSnapshot)

const MEM_COMMIT: u32 = 0x1000;
const MEM_PRIVATE: u32 = 0x20000;
const PAGE_READWRITE: u32 = 0x04;
const PAGE_WRITECOPY: u32 = 0x08;
const PAGE_GUARD: u32 = 0x100;
const PAGE_NOACCESS: u32 = 0x01;

const ERROR_ACCESS_DENIED: u32 = 5;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn wide_path(p: &Path) -> Vec<u16> {
    p.as_os_str().encode_wide().chain(std::iter::once(0)).collect()
}

/// The FM process being read: an external fm.exe, opened with read rights only.
pub struct GameProcess {
    handle: isize,
    pub pid: u32,
}

// The handle is only used for reads, which Windows allows from any thread.
unsafe impl Send for GameProcess {}
unsafe impl Sync for GameProcess {}

impl GameProcess {
    /// Open fm.exe with read rights only (least privilege). Err: the Win32 error code.
    pub fn open(pid: u32) -> Result<GameProcess, u32> {
        let h = unsafe { OpenProcess(PROCESS_VM_READ | PROCESS_QUERY_INFORMATION, 0, pid) };
        if h.is_null() {
            return Err(unsafe { GetLastError() });
        }
        Ok(GameProcess { handle: h as isize, pid })
    }

    pub fn handle(&self) -> isize {
        self.handle
    }

    /// A handle with clone rights for PssCaptureSnapshot, requested only for the snapshot retry.
    /// Err: not granted (the Win32 error). The caller closes it once the capture is done.
    fn open_clone_handle(&self) -> Result<HANDLE, u32> {
        let h = unsafe {
            OpenProcess(PROCESS_VM_READ | PROCESS_QUERY_INFORMATION | PROCESS_DUP_HANDLE | PROCESS_CREATE_PROCESS, 0, self.pid)
        };
        if h.is_null() { Err(unsafe { GetLastError() }) } else { Ok(h) }
    }
}

impl Drop for GameProcess {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.handle as HANDLE) };
    }
}

/// Windows' text for an error code (as .NET's Win32Exception.Message).
pub fn error_text(code: u32) -> String {
    let mut buf = [0u16; 512];
    let n = unsafe {
        FormatMessageW(
            FORMAT_MESSAGE_FROM_SYSTEM | FORMAT_MESSAGE_IGNORE_INSERTS,
            std::ptr::null(),
            code,
            0,
            buf.as_mut_ptr(),
            buf.len() as u32,
            std::ptr::null(),
        )
    };
    if n == 0 {
        return format!("Unknown error ({code})");
    }
    String::from_utf16_lossy(&buf[..n as usize]).trim_end().to_string()
}

/// The real Football Manager process: fm.exe with an fm_Data folder next to it (other programs are
/// called "fm" too). With several, the most recently started. `denied`: an fm.exe we may not open
/// (almost always FM running as administrator) and no real one we may.
pub fn find_fm() -> (Option<u32>, bool) {
    let mut denied = false;
    let mut best: Option<(u32, u64)> = None;
    let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snap.is_null() || snap as isize == -1 {
        return (None, false);
    }
    let mut entry: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
    entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
    let mut ok = unsafe { Process32FirstW(snap, &mut entry) } != 0;
    while ok {
        let len = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
        let exe_name = String::from_utf16_lossy(&entry.szExeFile[..len]);
        if exe_name.eq_ignore_ascii_case("fm.exe") {
            let pid = entry.th32ProcessID;
            // As .NET's Process.MainModule: query and read rights.
            let h = unsafe { OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, 0, pid) };
            if h.is_null() {
                if unsafe { GetLastError() } == ERROR_ACCESS_DENIED {
                    denied = true; // elevated, or another account
                }
            } else {
                let mut path = [0u16; 1024];
                let mut size = path.len() as u32;
                let named = unsafe { QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, path.as_mut_ptr(), &mut size) } != 0;
                let mut created = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
                let mut other = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
                let (mut k, mut u) = (other, other);
                let timed = unsafe { GetProcessTimes(h, &mut created, &mut other, &mut k, &mut u) } != 0;
                unsafe { CloseHandle(h) };
                if named {
                    let exe = String::from_utf16_lossy(&path[..size as usize]);
                    let real = Path::new(&exe).parent().map(|d| d.join("fm_Data").is_dir()).unwrap_or(false);
                    let start = if timed { ((created.dwHighDateTime as u64) << 32) | created.dwLowDateTime as u64 } else { 0 };
                    if real && best.is_none_or(|(_, s)| start > s) {
                        best = Some((pid, start));
                    }
                }
            }
        }
        ok = unsafe { Process32NextW(snap, &mut entry) } != 0;
    }
    unsafe { CloseHandle(snap) };
    if best.is_some() {
        denied = false;
    }
    (best.map(|b| b.0), denied)
}

/// Free physical memory, free commit (RAM + page file) and load (%). Drives the worker count.
pub fn memory_status() -> (u64, u64, u32) {
    let mut ms: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    ms.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    if unsafe { GlobalMemoryStatusEx(&mut ms) } != 0 {
        (ms.ullAvailPhys, ms.ullAvailPageFile, ms.dwMemoryLoad)
    } else {
        (0, 0, 0)
    }
}

fn is_scannable(m: &MEMORY_BASIC_INFORMATION) -> bool {
    if m.State != MEM_COMMIT {
        return false;
    }
    if (m.Protect & PAGE_GUARD) != 0 || (m.Protect & PAGE_NOACCESS) != 0 {
        return false;
    }
    // Person objects live in the private read/write heap. Limiting the scan to it skips image,
    // mapped and code regions, which are slow or unsafe to read.
    if m.Type != MEM_PRIVATE {
        return false;
    }
    (m.Protect & (PAGE_READWRITE | PAGE_WRITECOPY)) != 0
}

/// FM's private read/write heap regions (at most 512 MB each): where database objects live.
pub fn regions(proc: isize) -> Vec<(u64, u64)> {
    let mut out = Vec::new();
    let mut addr: u64 = 0x10000;
    let max: u64 = 0x7FFF_FFFF_FFFF;
    let mut guard = 0;
    while addr < max && guard < 2_000_000 {
        guard += 1;
        let mut mbi: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
        let n = unsafe {
            VirtualQueryEx(proc as HANDLE, addr as *const c_void, &mut mbi, std::mem::size_of::<MEMORY_BASIC_INFORMATION>())
        };
        if n == 0 || mbi.RegionSize == 0 {
            break;
        }
        if is_scannable(&mbi) && mbi.RegionSize as u64 <= 512 * 1024 * 1024 {
            out.push((mbi.BaseAddress as u64, mbi.RegionSize as u64));
        }
        addr = mbi.BaseAddress as u64 + mbi.RegionSize as u64;
    }
    out
}

/// Where GameAssembly.dll and game_plugin.dll are, and game_plugin's file.
#[derive(Default, Debug, Clone)]
pub struct Modules {
    pub ga_base: u64,
    pub ga_end: u64,
    pub gp_base: u64,
    pub gp_end: u64,
    pub gp_path: Option<String>,
}

/// Asked of Windows directly, for these two only (listing every detail of all ~200 modules is slow).
/// The live process is asked even when reading a snapshot (module addresses are the same in the clone).
pub fn find_modules(h: isize) -> Modules {
    let mut m = Modules::default();
    let h = h as HANDLE;
    let mut mods: Vec<HMODULE> = vec![std::ptr::null_mut(); 1024];
    let mut needed = 0u32;
    let cb = (mods.len() * std::mem::size_of::<HMODULE>()) as u32;
    if unsafe { EnumProcessModulesEx(h, mods.as_mut_ptr(), cb, &mut needed, LIST_MODULES_ALL) } == 0 {
        return m;
    }
    let count = ((needed as usize) / std::mem::size_of::<HMODULE>()).min(mods.len());
    let mut name = [0u16; 260];
    for &module in &mods[..count] {
        let n = unsafe { GetModuleBaseNameW(h, module, name.as_mut_ptr(), name.len() as u32) };
        if n == 0 {
            continue;
        }
        let s = String::from_utf16_lossy(&name[..n as usize]);
        let ga = s.eq_ignore_ascii_case("GameAssembly.dll");
        let gp = s.eq_ignore_ascii_case("game_plugin.dll");
        if !ga && !gp {
            continue;
        }
        let mut info: MODULEINFO = unsafe { std::mem::zeroed() };
        if unsafe { GetModuleInformation(h, module, &mut info, std::mem::size_of::<MODULEINFO>() as u32) } == 0 {
            continue;
        }
        let b = info.lpBaseOfDll as u64;
        let e = b + info.SizeOfImage as u64;
        if ga {
            m.ga_base = b;
            m.ga_end = e;
        } else {
            m.gp_base = b;
            m.gp_end = e;
            let mut path = [0u16; 1024];
            let pn = unsafe { GetModuleFileNameExW(h, module, path.as_mut_ptr(), path.len() as u32) };
            m.gp_path = (pn != 0).then(|| String::from_utf16_lossy(&path[..pn as usize]));
        }
    }
    m
}

/// Read `len` bytes at `addr` of the process into `dst`. False for an invalid address.
///
/// # Safety
/// `dst` must be valid for `len` bytes.
#[inline]
pub unsafe fn read_raw(proc: isize, addr: u64, dst: *mut u8, len: usize) -> bool {
    if addr == 0 {
        return false;
    }
    let mut read = 0usize;
    unsafe { ReadProcessMemory(proc as HANDLE, addr as *const c_void, dst as *mut c_void, len, &mut read) != 0 && read == len }
}

/// A VA clone of fm.exe: a frozen copy-on-write snapshot of its address space. Ok: (snapshot,
/// clone process handle to read from). Err: why not, for the log.
pub fn capture_snapshot(game: &GameProcess) -> Result<(isize, isize), String> {
    let rights = game.open_clone_handle().map_err(|e| format!("no clone rights on fm.exe (Win32 {e})"))?;
    let mut snap: HPSS = std::ptr::null_mut();
    let rc = unsafe { PssCaptureSnapshot(rights, PSS_CAPTURE_VA_CLONE, 0, &mut snap) };
    unsafe { CloseHandle(rights) }; // the clone lives on without this handle
    if rc != 0 {
        // 8 = not enough memory, 1455 = commitment limit, 5 = access denied.
        return Err(format!("PssCaptureSnapshot failed (Win32 {rc}: {})", error_text(rc)));
    }
    let mut clone: HANDLE = std::ptr::null_mut();
    let qrc = unsafe {
        PssQuerySnapshot(snap, PSS_QUERY_VA_CLONE_INFORMATION, &mut clone as *mut HANDLE as *mut c_void, std::mem::size_of::<HANDLE>() as u32)
    };
    if qrc != 0 || clone.is_null() {
        unsafe { PssFreeSnapshot(GetCurrentProcess(), snap) };
        return Err(format!("PssQuerySnapshot failed (Win32 {qrc})"));
    }
    Ok((snap as isize, clone as isize))
}

/// Release a snapshot. PssFreeSnapshot's first argument is the process that holds the snapshot
/// handle: us, not fm.exe.
pub fn free_snapshot(snap: isize, clone: isize) {
    unsafe {
        if clone != 0 {
            CloseHandle(clone as HANDLE);
        }
        if snap != 0 {
            PssFreeSnapshot(GetCurrentProcess(), snap as HPSS);
        }
    }
}

/// A file's version: the FileVersion string of its version resource, and the major and minor of
/// its fixed version (as .NET's FileVersionInfo). Ok(None): the file has no version resource.
pub fn file_version(path: &str) -> Result<Option<(Option<String>, i32, i32)>, String> {
    let wpath = wide_path(Path::new(path));
    let mut handle = 0u32;
    let size = unsafe { GetFileVersionInfoSizeW(wpath.as_ptr(), &mut handle) };
    if size == 0 {
        return Ok(None);
    }
    let mut data = vec![0u8; size as usize];
    if unsafe { GetFileVersionInfoW(wpath.as_ptr(), 0, size, data.as_mut_ptr() as *mut c_void) } == 0 {
        return Err(format!("could not read the version of {path} (Win32 {})", unsafe { GetLastError() }));
    }
    let query = |sub: &str| -> Option<(*mut c_void, u32)> {
        let w = wide(sub);
        let mut ptr: *mut c_void = std::ptr::null_mut();
        let mut len = 0u32;
        let ok = unsafe { VerQueryValueW(data.as_ptr() as *const c_void, w.as_ptr(), &mut ptr, &mut len) } != 0;
        (ok && !ptr.is_null()).then_some((ptr, len))
    };
    let (mut major, mut minor) = (0, 0);
    if let Some((ptr, len)) = query("\\")
        && len as usize >= std::mem::size_of::<VS_FIXEDFILEINFO>()
    {
        let fixed = unsafe { &*(ptr as *const VS_FIXEDFILEINFO) };
        major = (fixed.dwFileVersionMS >> 16) as i32;
        minor = (fixed.dwFileVersionMS & 0xFFFF) as i32;
    }
    // The string tables to try: the file's own translation first, then English ones (as .NET).
    let mut code_pages: Vec<String> = Vec::new();
    if let Some((ptr, len)) = query("\\VarFileInfo\\Translation")
        && len >= 4
    {
        let t = unsafe { std::slice::from_raw_parts(ptr as *const u16, 2) };
        code_pages.push(format!("{:04X}{:04X}", t[0], t[1]));
    }
    code_pages.extend(["040904B0", "040904E4", "04090000"].iter().map(|s| s.to_string()));
    let mut version = None;
    for cp in code_pages {
        if let Some((ptr, len)) = query(&format!("\\StringFileInfo\\{cp}\\FileVersion"))
            && len > 0
        {
            let s = unsafe { std::slice::from_raw_parts(ptr as *const u16, len as usize) };
            let end = s.iter().position(|&c| c == 0).unwrap_or(s.len());
            version = Some(String::from_utf16_lossy(&s[..end]));
            break;
        }
    }
    Ok(Some((version, major, minor)))
}

pub fn local_now() -> Option<DateTime> {
    let mut st: SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut st) };
    Some(DateTime {
        date: Date::new(st.wYear as i32, st.wMonth as u32, st.wDay as u32),
        hour: st.wHour as u32,
        minute: st.wMinute as u32,
        second: st.wSecond as u32,
    })
}

/// The named mutex that keeps to one scan at a time (across processes: the reader exe and the app).
pub struct ScanMutex {
    handle: isize,
    // A mutex is owned by the thread that took it: released on that thread.
    _not_send: std::marker::PhantomData<*const ()>,
}

const SCAN_MUTEX_NAME: &str = "Local\\ScoutReporter-reader-scan";

impl ScanMutex {
    /// Take the mutex without waiting. Ok(None): another scan holds it. An abandoned mutex (the
    /// previous holder crashed) is taken over.
    pub fn try_acquire() -> Result<Option<ScanMutex>, String> {
        let name = wide(SCAN_MUTEX_NAME);
        let h = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
        if h.is_null() {
            return Err(format!("could not create the scan mutex (Win32 {})", unsafe { GetLastError() }));
        }
        let r = unsafe { WaitForSingleObject(h, 0) };
        // WAIT_OBJECT_0 = 0, WAIT_ABANDONED = 0x80
        if r == 0 || r == 0x80 {
            Ok(Some(ScanMutex { handle: h as isize, _not_send: std::marker::PhantomData }))
        } else {
            unsafe { CloseHandle(h) };
            Ok(None)
        }
    }
}

impl Drop for ScanMutex {
    fn drop(&mut self) {
        unsafe {
            ReleaseMutex(self.handle as HANDLE);
            CloseHandle(self.handle as HANDLE);
        }
    }
}
