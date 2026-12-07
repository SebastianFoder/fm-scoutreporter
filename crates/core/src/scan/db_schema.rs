//! The scan database's tables (port of scan/db/schema.ts). Only the SQL text and column lists: no
//! I/O, so the reader (which fills the tables) and the desktop app (which creates, indexes and reads
//! them) share one definition.
//!
//! A full FM27 database is about 400,000 players. Scans are stored as SQLite with one column per
//! value; clubs and nations are stored once and referenced by id. See packages/core/scan/README.md.

/// Bumped when the tables change; stored as SQLite's user_version.
pub const SCAN_DB_VERSION: i32 = 2;

pub const POSITION_KEYS: [&str; 15] =
    ["GK", "SW", "DL", "DC", "DR", "DM", "ML", "MC", "MR", "AML", "AMC", "AMR", "ST", "WBL", "WBR"];

pub const PERSONALITY_KEYS: [&str; 8] =
    ["ambition", "loyalty", "professionalism", "adaptability", "pressure", "sportsmanship", "temperament", "controversy"];

/// Visible player attributes, as the reader names them (the app's PlayerAttributes keys), in
/// column order.
pub const PLAYER_ATTRIBUTE_KEYS: [&str; 47] = [
    "crossing", "dribbling", "finishing", "heading", "longShots", "marking", "offTheBall", "passing", "penaltyTaking",
    "tackling", "vision", "handling", "aerialReach", "commandOfArea", "communication", "kicking", "throwing",
    "anticipation", "decisions", "oneOnOnes", "positioning", "reflexes", "firstTouch", "technique", "flair", "corners",
    "teamWork", "workRate", "longThrows", "eccentricity", "rushingOutTendency", "punching", "acceleration",
    "freeKickTaking", "strength", "stamina", "pace", "jumpingReach", "leadership", "balance", "bravery", "aggression",
    "agility", "naturalFitness", "determination", "composure", "concentration",
];

pub const HIDDEN_KEYS: [&str; 5] = ["dirtiness", "consistency", "importantMatches", "injuryProneness", "versatility"];

pub const STAFF_ATTRIBUTE_KEYS: [&str; 22] = [
    "attacking", "defending", "fitness", "possession", "technical", "tacticalCoaching", "setPieces", "determination",
    "manManagement", "motivating", "judgingCurrentAbility", "judgingPotentialAbility", "judgingStaffAbility",
    "negotiating", "tacticalKnowledge", "physiotherapy", "sportsScience", "analysingData", "workingWithYoungsters",
    "authority", "goalkeeping", "adaptability",
];

pub fn pos_col(k: &str) -> String {
    format!("pos_{k}")
}
pub fn per_col(k: &str) -> String {
    format!("per_{k}")
}
pub fn attr_col(k: &str) -> String {
    format!("a_{k}")
}
pub fn hid_col(k: &str) -> String {
    format!("h_{k}")
}

/// Columns both tables share, in insert order.
fn person_columns() -> Vec<String> {
    let mut v: Vec<String> = [
        "uid INTEGER PRIMARY KEY",
        "name TEXT NOT NULL",
        "birth_date TEXT",
        "age INTEGER",
        "nation_id INTEGER",
        "fm_nation_id INTEGER",
        "female INTEGER NOT NULL DEFAULT 0",
        "club_id INTEGER",
        "ca INTEGER NOT NULL",
        "pa INTEGER NOT NULL",
        "wage INTEGER",
        "contract_expires TEXT",
        "rep_current INTEGER",
        "rep_world INTEGER",
        // 1 when the person was in FM's search result at scan time.
        "in_search INTEGER NOT NULL DEFAULT 0",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    v.extend(PERSONALITY_KEYS.iter().map(|k| format!("{} INTEGER", per_col(k))));
    v
}

/// Player table column definitions, in insert order.
pub fn player_columns() -> Vec<String> {
    let mut v = person_columns();
    v.extend(
        [
            "owner_club_id INTEGER",
            "team_type INTEGER",
            "foot_left INTEGER",
            "foot_right INTEGER",
            "height INTEGER",
            "value INTEGER",
            "asking_price INTEGER",
            // Bit flags: 1 listed, 2 loan listed, 4 not for sale, 8 set for release.
            "transfer_flags INTEGER NOT NULL DEFAULT 0",
        ]
        .iter()
        .map(|s| s.to_string()),
    );
    v.extend(POSITION_KEYS.iter().map(|k| format!("{} INTEGER", pos_col(k))));
    v.extend(PLAYER_ATTRIBUTE_KEYS.iter().map(|k| format!("{} INTEGER", attr_col(k))));
    v.extend(HIDDEN_KEYS.iter().map(|k| format!("{} INTEGER", hid_col(k))));
    v
}

/// Staff table column definitions, in insert order.
pub fn staff_columns() -> Vec<String> {
    let mut v = person_columns();
    v.extend(
        [
            "job TEXT",
            "job_id INTEGER",
            // Comma-separated job group indexes.
            "preferred_jobs TEXT NOT NULL DEFAULT ''",
            // Comma-separated 15 preference scores, null when unreadable.
            "job_preferences TEXT",
        ]
        .iter()
        .map(|s| s.to_string()),
    );
    v.extend(STAFF_ATTRIBUTE_KEYS.iter().map(|k| format!("{} INTEGER", attr_col(k))));
    v
}

/// "uid INTEGER PRIMARY KEY" -> "uid".
pub fn column_name(definition: &str) -> &str {
    definition.split(' ').next().unwrap_or(definition)
}

/// Create the tables. Indexes come after the bulk insert (see [`INDEXES`]), which is much faster.
pub fn create_tables() -> String {
    format!(
        "CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);\n\
         CREATE TABLE club (id INTEGER PRIMARY KEY, name TEXT NOT NULL, division TEXT, reputation INTEGER, UNIQUE (name, division));\n\
         CREATE TABLE nation (id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE);\n\
         CREATE TABLE player ({}) WITHOUT ROWID;\n\
         CREATE TABLE staff ({}) WITHOUT ROWID;\n",
        player_columns().join(", "),
        staff_columns().join(", ")
    )
}

pub const INDEXES: &str = "
CREATE INDEX player_club ON player (club_id);
CREATE INDEX player_ca ON player (ca);
CREATE INDEX player_age_pa ON player (age, pa);
CREATE INDEX staff_club ON staff (club_id);
CREATE INDEX staff_ca ON staff (ca);
";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn column_counts() {
        assert_eq!(player_columns().len(), 15 + 8 + 8 + 15 + 47 + 5);
        assert_eq!(staff_columns().len(), 15 + 8 + 4 + 22);
        assert_eq!(column_name("uid INTEGER PRIMARY KEY"), "uid");
        assert!(create_tables().contains("CREATE TABLE player (uid INTEGER PRIMARY KEY, name TEXT NOT NULL"));
    }
}
