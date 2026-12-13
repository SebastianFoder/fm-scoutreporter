//! Which people a desktop scan kept from the save (`ScanScope` in scan/schema.ts). Defined here so
//! stored records can name it; the scan module re-exports it.

use serde::{Deserialize, Serialize};

/// "search": only the people in FM's search result, plus your own club. "club": the managed club
/// only. "full": the whole database.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ScanScope {
    Search,
    Full,
    Club,
}

impl ScanScope {
    pub const fn as_str(self) -> &'static str {
        match self {
            ScanScope::Search => "search",
            ScanScope::Full => "full",
            ScanScope::Club => "club",
        }
    }
}
