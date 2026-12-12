//! FM's memory layout per game version. Adapted from FMSuperScout (MIT, see LICENSE-FMSuperScout):
//! FM26 comes from decompiled Cheat Engine tables (tdg6661, pinned on FM 26.3.x, game_plugin.dll
//! 26.3.0/26.3.2); FM27 is derived from it and was re-verified field by field upstream against a
//! running FM 27.0. The FM27 offsets were pinned on 27.0.1, confirmed working on 27.1 by a user
//! scan on 17-11-2026 and on 27.2 against the C# reader on 10-12-2026. All offsets are relative to an object base; see the comment on each group.
//!
//! A new FM version or a big patch is a new layout with only the fields that moved
//! (`Fields { ..FM26_LAYOUT }`) plus a line in [`Fields::for_version`]. A patch that moves nothing
//! only adds its minor to `verified_minors`. How: crates/reader/REPIN.md.

/// One FM version's offsets.
#[derive(Debug, Clone)]
pub struct Fields {
    // The game this layout is for, and the game_plugin.dll minor versions (of supported_major) its
    // offsets are verified on: pinned on one, confirmed on the others by a scan. If the minor is not
    // in the set, the scan still runs but flags versionOk = false.
    pub game: &'static str,
    pub supported_major: i32,
    pub verified_minors: &'static [i32],

    // --- Object header (every database object) ---
    pub obj_duni: u64, // uint32 unique ID (UID)

    // --- Class offsets (meta+4: distance from the person part to the object start, per class) ---
    pub player_offset: i32,        // pure player
    pub player_staff_offset: i32,  // player who is also staff
    pub staff_offset: i32,         // pure staff (non-player)
    pub human_manager_offset: i32,

    // --- Player block (plao); base = person - class offset ---
    pub plao_ca: u64,           // u16, 1..200
    pub plao_pa: u64,           // u16
    pub plao_cur_rep: u64,      // u16
    pub plao_world_rep: u64,    // u16
    pub plao_height: u64,       // u16 (cm)
    pub plao_positions: u64,    // 15 bytes, position rating 0..20
    pub plao_attrs: u64,        // 55 bytes, stored x5
    pub plao_value: u64,        // u32 GBP: FM's transfer value
    pub plao_asking_price: u64, // u32 GBP: asking price (usually unset)

    // --- Person block (pero); base = person ---
    // Gender: byte at person+0x19, bit 0x10 set = female (upstream pin, 15-07-2026).
    pub pero_gender: u64,
    pub gender_female_bit: u8,
    pub pero_first_name: u64, // nested string
    pub pero_second_name: u64,
    pub pero_common_name: u64,
    pub pero_nation: u64,        // ptr to nation
    pub pero_dob: u64,           // u32 FM date
    pub pero_full_contract: u64, // ptr to contract
    // ptr to 15 bytes (1..20): preference per job group; the highest is FM's "Preferred job".
    // Pinned upstream on FM27 (04-11-2026); not verified on FM26.
    pub pero_job_prefs: u64,

    // Hidden personality, raw bytes 1..20:
    pub pero_adaptability: u64,
    pub pero_ambition: u64,
    pub pero_loyalty: u64,
    pub pero_pressure: u64,
    pub pero_professionalism: u64,
    pub pero_sportsmanship: u64,
    pub pero_temperament: u64,
    pub pero_controversy: u64,

    // --- Contract object (via [person + pero_full_contract]) ---
    pub con_team: u64,         // ptr to team
    pub con_weekly_wage: u64,  // u32 GBP per week
    pub con_job: u64,          // byte: job (personJobTypes)
    pub con_expiry: u64,       // u32 FM date
    pub con_status_flags: u64, // byte bitfield, transfer status
    //   bit0 = listed, bit1 = loan listed (unverified), bit3 = listed by request,
    //   bit4 = not for sale, bit5 = set for release

    // --- Nation ---
    pub nation_short_name: u64, // indirect string
    pub nation_name: u64,

    // --- Team and competition ---
    pub team_type: u64, // byte: 0 = first team, ~3 = reserves, 10+ = youth
    pub team_club: u64, // ptr to club
    pub team_players_begin: u64,
    pub team_players_end: u64,
    pub team_comp: u64,     // ptr to competition
    pub team_comp_alt: u64, // same (both pointed at the league upstream)
    pub team_manager: u64,  // ptr to the team manager's person
    pub team_schedule: u64, // ptr to the fixture schedule
    pub team_rep: u64,      // u16 reputation (~0..10000)
    pub comp_name: u64,       // indirect string, full name
    pub comp_short_name: u64, // indirect string, short name
    // [team+0xA0]+0x94 = a match date near today (on 27.2 the last match), the fallback when the
    // transfer manager's date is not found.
    pub sched_next_match: u64,
    pub sched_next_match_alt: u64,

    // --- Club: team vector [club+0x18, club+0x20) ---
    pub club_teams_begin: u64,
    pub club_teams_end: u64,
    pub club_name: u64,       // indirect string
    pub club_short_name: u64, // indirect string

    // --- Staff block (nplo); base = person - class offset ---
    pub nplo_ca: u64,        // u16
    pub nplo_pa: u64,        // u16
    pub nplo_cur_rep: u64,   // u16
    pub nplo_world_rep: u64, // u16
    pub nplo_attrs: u64,     // staff attributes base

    // FM's person search (see SEARCH_SESSION_TYPE).
    pub search_list: u64,         // vector begin (end at +8)
    pub search_entry_person: u64, // ptr to the person (FM26 and 27.0/27.1 entries)
    pub search_entry_uid: u64,    // u32 UID of the person (27.2 entries)

    // FM's current date (see TRANSFER_MANAGER_TYPE): an FM date, then the same date again.
    pub transfer_today: u64,
}

/// FM's person search (the Player Search and Staff Search screens). The game keeps the whole result
/// of the search on screen, after its filters (also "Player's interest"), in an object of this
/// class: a vector of pointers to entries, one per row FM shows (so exactly "N players found"). Up to
/// 27.1 an entry starts with a pointer to the person (`search_entry_person`); 27.2 starts it with a
/// small vector and holds the person's UID at +0x24 (`search_entry_uid`). The scan tries both and
/// then looks for the person elsewhere in the entry (`scanner::search_entry_link`). The class is
/// found by its RTTI name, so a patch that moves the vtable does not break it. Found on FM 27.0.1
/// (13-11-2026) with `probe-chain`, the 27.2 entry on 10-12-2026 (see crates/reader/REPIN.md); not
/// verified on FM26.
pub const SEARCH_SESSION_TYPE: &str = ".?AVPERSON_SEARCH_EDIT_SESSION@@";

/// FM's transfer manager, one per save. It holds the game's current date at `transfer_today` (an FM
/// date, then the same date again), which moves with every day FM plays on. Found on FM 27.2
/// (12-12-2026, see crates/reader/REPIN.md) with `probe-date`: the copies of the date FM showed that
/// changed with it when the game went on a day. Not verified on FM26 or older 27 versions; a value
/// that is not a date near the save's year (or two copies that differ) falls back to the fixture
/// schedule. Found by its RTTI name, like the search session.
pub const TRANSFER_MANAGER_TYPE: &str = ".?AVTRANSFER_MANAGER@@";

const FM26_LAYOUT: Fields = Fields {
    game: "FM26",
    supported_major: 26,
    verified_minors: &[3],
    obj_duni: 0x0C,
    player_offset: 0x288,
    player_staff_offset: 0x380,
    staff_offset: 0x100,
    human_manager_offset: 0x450,
    plao_ca: 0x264,
    plao_pa: 0x266,
    plao_cur_rep: 0x260,
    plao_world_rep: 0x262,
    plao_height: 0x22E,
    plao_positions: 0x150,
    plao_attrs: 0x15F,
    plao_value: 0x234,
    plao_asking_price: 0x238,
    pero_gender: 0x19,
    gender_female_bit: 0x10,
    pero_first_name: 0x50,
    pero_second_name: 0x58,
    pero_common_name: 0x60,
    pero_nation: 0x68,
    pero_dob: 0x88,
    pero_full_contract: 0xA8,
    pero_job_prefs: 0xD0,
    pero_adaptability: 0x70,
    pero_ambition: 0x71,
    pero_loyalty: 0x72,
    pero_pressure: 0x73,
    pero_professionalism: 0x74,
    pero_sportsmanship: 0x75,
    pero_temperament: 0x76,
    pero_controversy: 0x77,
    con_team: 0x10,
    con_weekly_wage: 0x20,
    con_job: 0x26,
    con_expiry: 0x48,
    con_status_flags: 0x57,
    nation_short_name: 0x20,
    nation_name: 0x30,
    team_type: 0x28,
    team_club: 0x30,
    team_players_begin: 0x38,
    team_players_end: 0x40,
    team_comp: 0x50,
    team_comp_alt: 0x60,
    team_manager: 0x80,
    team_schedule: 0xA0,
    team_rep: 0xA8,
    comp_name: 0x40,
    comp_short_name: 0x48,
    sched_next_match: 0x94,
    sched_next_match_alt: 0x18,
    club_teams_begin: 0x18,
    club_teams_end: 0x20,
    club_name: 0xC0,
    club_short_name: 0xC8,
    nplo_ca: 0xDA,
    nplo_pa: 0xDC,
    nplo_cur_rep: 0xD6,
    nplo_world_rep: 0xD8,
    nplo_attrs: 0x10,
    search_list: 0x10,
    search_entry_person: 0x00,
    search_entry_uid: 0x24,
    transfer_today: 0x7F4,
};

/// FM26, pinned on 26.3.x.
pub static FM26: Fields = FM26_LAYOUT;

/// FM27 (Unity 6000.3, game_plugin.dll 27.x). The database layout is almost unchanged from FM26;
/// verified upstream on 02-11-2026 against a running FM 27.0 save. Pinned on 27.0.1; 27.1 (Update
/// 27.1.0) moved nothing: confirmed working, SEARCH_LIST included, by a user scan on 17-11-2026.
/// 27.2 moved nothing in the database: full, club and `--sqlite` scans identical to the C# reader's
/// and consistent with a 27.1.1 scan of the same save (10-12-2026). Its search entries changed (the
/// UID instead of the person pointer, see SEARCH_SESSION_TYPE): checked the same day against a
/// Player Search of 4 players, exactly those 4 read.
pub static FM27: Fields = Fields {
    game: "FM27",
    supported_major: 27,
    verified_minors: &[0, 1, 2],
    human_manager_offset: 0x440, // FM26: 0x450 (peak pair 0x440/0x468 in the histogram)
    ..FM26_LAYOUT
};

/// All known layouts, newest first (fallback without version info).
pub static ALL: [&Fields; 2] = [&FM27, &FM26];

impl Fields {
    /// The verified versions, oldest first: "26.3", or "27.0, 27.1, 27.2".
    pub fn supported_version(&self) -> String {
        self.verified_minors.iter().map(|m| format!("{}.{}", self.supported_major, m)).collect::<Vec<_>>().join(", ")
    }

    pub fn is_verified(&self, minor: i32) -> bool {
        self.verified_minors.contains(&minor)
    }

    /// Layout for a game_plugin.dll major version; None for an unknown FM version.
    pub fn for_version(major: i32) -> Option<&'static Fields> {
        match major {
            26 => Some(&FM26),
            27 => Some(&FM27),
            _ => None,
        }
    }

    /// Pick the layout for a game version and say whether its offsets are verified on that version.
    /// A minor outside the layout's set (27.3) still uses the layout, flagged as not ok. Unknown
    /// major (FM28...): the newest layout as a best guess, flagged as not ok.
    pub fn resolve(major: i32, minor: i32) -> (&'static Fields, bool) {
        match Self::for_version(major) {
            None => (ALL[0], false),
            Some(layout) => (layout, layout.is_verified(minor)),
        }
    }
}

// Player attributes: our key (matches the app's PlayerAttributes) -> offset from plao_attrs. Stored x5.
pub const PLAYER_ATTRS: [(&str, u64); 47] = [
    ("crossing", 0x00), ("dribbling", 0x01), ("finishing", 0x02), ("heading", 0x03),
    ("longShots", 0x04), ("marking", 0x05), ("offTheBall", 0x06), ("passing", 0x07),
    ("penaltyTaking", 0x08), ("tackling", 0x09), ("vision", 0x0A), ("handling", 0x0B),
    ("aerialReach", 0x0C), ("commandOfArea", 0x0D), ("communication", 0x0E), ("kicking", 0x0F),
    ("throwing", 0x10), ("anticipation", 0x11), ("decisions", 0x12), ("oneOnOnes", 0x13),
    ("positioning", 0x14), ("reflexes", 0x15), ("firstTouch", 0x16), ("technique", 0x17),
    ("flair", 0x1A), ("corners", 0x1B), ("teamWork", 0x1C), ("workRate", 0x1D),
    ("longThrows", 0x1E), ("eccentricity", 0x1F), ("rushingOutTendency", 0x20), ("punching", 0x21),
    ("acceleration", 0x22), ("freeKickTaking", 0x23), ("strength", 0x24), ("stamina", 0x25),
    ("pace", 0x26), ("jumpingReach", 0x27), ("leadership", 0x28), ("balance", 0x2A),
    ("bravery", 0x2B), ("aggression", 0x2D), ("agility", 0x2E), ("naturalFitness", 0x32),
    ("determination", 0x33), ("composure", 0x34), ("concentration", 0x35),
];

// Hidden player attributes (also x5).
pub const PLAYER_HIDDEN_ATTRS: [(&str, u64); 5] = [
    ("dirtiness", 0x29), ("consistency", 0x2C), ("importantMatches", 0x2F),
    ("injuryProneness", 0x30), ("versatility", 0x31),
];

pub const FOOT_LEFT: u64 = 0x18;
pub const FOOT_RIGHT: u64 = 0x19;

// Position rating (byte 0..20) from plao_positions.
pub const POSITIONS: [(&str, u64); 15] = [
    ("GK", 0x00), ("SW", 0x01), ("DL", 0x02), ("DC", 0x03), ("DR", 0x04), ("DM", 0x05),
    ("ML", 0x06), ("MC", 0x07), ("MR", 0x08), ("AML", 0x09), ("AMC", 0x0A), ("AMR", 0x0B),
    ("ST", 0x0C), ("WBL", 0x0D), ("WBR", 0x0E),
];

// Staff attributes: our key (the app's StaffAttributeKey) -> offset from nplo_attrs. Stored x5,
// except the keys in STAFF_ATTRS_RAW. Verified upstream on 02-11-2026 against FM27's staff profile
// and per job over 24k staff: working with youngsters is raw 1-20 (heads of youth development
// average 16 against ~12), goalkeeping at 0x1B (goalkeeping coaches 10.7 against ~2.5), authority
// at 0x2A. The byte at 0x29 is an unidentified mental value (~11 for everyone) and is left out.
pub const STAFF_ATTRS: [(&str, u64); 21] = [
    ("attacking", 0x22), ("defending", 0x23), ("fitness", 0x24), ("possession", 0x25),
    ("technical", 0x26), ("tacticalCoaching", 0x27), ("setPieces", 0x33),
    ("determination", 0x0D), ("manManagement", 0x1E), ("motivating", 0x1F),
    ("judgingCurrentAbility", 0x1C), ("judgingPotentialAbility", 0x1D), ("judgingStaffAbility", 0x32),
    ("negotiating", 0x31), ("tacticalKnowledge", 0x21), ("physiotherapy", 0x20),
    ("sportsScience", 0x2F), ("analysingData", 0x2C), ("workingWithYoungsters", 0x0C),
    ("authority", 0x2A), ("goalkeeping", 0x1B),
];
pub const STAFF_ATTRS_RAW: [&str; 1] = ["workingWithYoungsters"];

/// Staff attribute keys as a person holds them: STAFF_ATTRS, then "adaptability" (FM27 shows staff
/// Adaptability under Mental; it is the personality value).
pub const STAFF_ATTR_KEYS: [&str; 22] = {
    let mut keys = [""; 22];
    let mut i = 0;
    while i < 21 {
        keys[i] = STAFF_ATTRS[i].0;
        i += 1;
    }
    keys[21] = "adaptability";
    keys
};

// Job groups of the preference table (pero_job_prefs), derived upstream from 26k FM27 staff
// (highest group against the contract's job byte): 0 manager, 1 assistant manager, 2 coach,
// 3 physio, 4 scout, 5 goalkeeping coach, 6 fitness coach, 7 unidentified (job 22), 8 board
// (chairman/director/owner), 9 director of football, 10 head of youth development, 11 loan
// manager, 12 analyst (recruitment and performance: FM stores no subtype), 13 sports scientist,
// 14 technical director. The app names them.
pub const JOB_PREF_GROUPS: usize = 15;
