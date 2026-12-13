//! Why a scan did not produce a result: a code (also the exit code of the reader binary and the
//! `code` of its `error` line) and the message for the user.

use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ErrorCode {
    /// Anything unexpected (exit code 1, code "failed").
    Failed,
    /// FM is not running (2).
    NotRunning,
    /// Another scan is running (3).
    Busy,
    /// FM runs as administrator, so it may not be read (4).
    NoAccess,
    /// The save (or the game database) is not loaded (5).
    NotLoaded,
    /// The scan found nobody (6).
    NothingFound,
    /// Too much memory was unreadable and an earlier scan exists (7).
    TooMuchUnread,
    /// `--only-search` and FM has no search result (8).
    NoSearch,
    /// `--only-club` and no records for the managed club (9).
    NoClub,
}

impl ErrorCode {
    /// The `code` of the reader's `error` line.
    pub fn as_str(self) -> &'static str {
        match self {
            ErrorCode::NotRunning => "not-running",
            ErrorCode::NoAccess => "no-access",
            ErrorCode::NotLoaded => "not-loaded",
            ErrorCode::NothingFound => "nothing-found",
            ErrorCode::TooMuchUnread => "too-much-unread",
            ErrorCode::NoSearch => "no-search",
            ErrorCode::NoClub => "no-club",
            ErrorCode::Busy => "busy",
            ErrorCode::Failed => "failed",
        }
    }

    /// The reader binary's exit code.
    pub fn exit_code(self) -> i32 {
        match self {
            ErrorCode::Failed => 1,
            ErrorCode::NotRunning => 2,
            ErrorCode::Busy => 3,
            ErrorCode::NoAccess => 4,
            ErrorCode::NotLoaded => 5,
            ErrorCode::NothingFound => 6,
            ErrorCode::TooMuchUnread => 7,
            ErrorCode::NoSearch => 8,
            ErrorCode::NoClub => 9,
        }
    }
}

/// A failed scan. `message` is what the user sees (for `Failed` it starts with "The scan failed: ").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanError {
    pub code: ErrorCode,
    pub message: String,
}

impl ScanError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> ScanError {
        ScanError { code, message: message.into() }
    }

    /// An unexpected failure: "The scan failed: <what>".
    pub fn failed(what: impl fmt::Display) -> ScanError {
        ScanError { code: ErrorCode::Failed, message: format!("The scan failed: {what}") }
    }
}

impl fmt::Display for ScanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ScanError {}
