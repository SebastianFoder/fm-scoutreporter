//! The operating-system part: opening fm.exe, its memory regions and modules, raw reads, the
//! snapshot retry, file versions, the clock and the single-scan mutex.

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use self::windows::*;

#[cfg(not(windows))]
mod other;
#[cfg(not(windows))]
pub use self::other::*;
