//! Writing a scan database (port of scan/db/write.ts): from the reader's lines file (one JSON
//! object per line, streamed, so a 700 MB scan never has to be in memory at once) or from an
//! in-memory [`ScanFile`] (the sample scan).

use crate::error::{Error, Result};
use rusqlite::{Connection, Statement};
use scoutreporter_core::attributes::AttributeKey;
use scoutreporter_core::scan::db_schema::{
    INDEXES, PLAYER_ATTRIBUTE_KEYS, SCAN_DB_VERSION, column_name, create_tables, player_columns, staff_columns,
};
use scoutreporter_core::scan::schema::{
    SCAN_SCHEMA, SCAN_SCHEMA_VERSION, ScanFile, ScanMeta, ScanPersonality, ScanPlayer, ScanReputation, ScanStaff,
    unsupported_version_message,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::io::BufRead;
use std::sync::LazyLock;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScanDbCounts {
    pub players: u64,
    pub staff: u64,
}

/// The [`AttributeKey`] index of each `a_*` player column, in column order.
pub(crate) static PLAYER_ATTR_SLOTS: LazyLock<[usize; 47]> = LazyLock::new(|| {
    PLAYER_ATTRIBUTE_KEYS.map(|k| AttributeKey::parse(k).unwrap_or_else(|| panic!("unknown attribute column {k}")).index())
});

/// An insert for every column of a table, in column order.
fn insert_for<'a>(db: &'a Connection, table: &str, columns: &[String]) -> Result<Statement<'a>> {
    let names: Vec<&str> = columns.iter().map(|c| column_name(c)).collect();
    let marks = vec!["?"; names.len()].join(", ");
    Ok(db.prepare(&format!("INSERT OR REPLACE INTO {table} ({}) VALUES ({marks})", names.join(", ")))?)
}

/// Fills an empty database. Call `meta` first, then `player` / `staff` for every record, then
/// `finish` (indexes, counts). Wrap the calls in transactions for speed: [`import_scan_lines`] and
/// [`write_scan_file`] do.
pub struct ScanDbWriter<'a> {
    db: &'a Connection,
    clubs: HashMap<(String, String), i64>,
    clubs_by_name: HashMap<String, i64>,
    /// Clubs stored without a reputation so far (the first person seen there had none).
    clubs_without_reputation: HashSet<i64>,
    nations: HashMap<String, i64>,
    insert_club: Statement<'a>,
    set_club_reputation: Statement<'a>,
    insert_nation: Statement<'a>,
    insert_player: Statement<'a>,
    insert_staff: Statement<'a>,
}

/// The person fields both record kinds share, borrowed.
struct Person<'p> {
    uid: i64,
    name: &'p str,
    birth_date: Option<&'p str>,
    age: Option<u16>,
    nationality: Option<&'p str>,
    nation_id: Option<i64>,
    female: bool,
    club: Option<&'p str>,
    division: Option<&'p str>,
    club_reputation: Option<i32>,
    in_search: bool,
    ca: i16,
    pa: i16,
    wage: Option<i64>,
    contract_expires: Option<&'p str>,
    personality: &'p ScanPersonality,
    reputation: &'p ScanReputation,
}

macro_rules! person {
    ($p:expr) => {
        Person {
            uid: $p.uid,
            name: &$p.name,
            birth_date: $p.birth_date.as_deref(),
            age: $p.age,
            nationality: $p.nationality.as_deref(),
            nation_id: $p.nation_id,
            female: $p.female,
            club: $p.club.as_deref(),
            division: $p.division.as_deref(),
            club_reputation: $p.club_reputation,
            in_search: $p.in_search,
            ca: $p.ca,
            pa: $p.pa,
            wage: $p.wage,
            contract_expires: $p.contract_expires.as_deref(),
            personality: &$p.personality,
            reputation: &$p.reputation,
        }
    };
}

impl<'a> ScanDbWriter<'a> {
    /// Creates the tables and prepares the inserts.
    pub fn new(db: &'a Connection) -> Result<Self> {
        create_scan_tables(db)?;
        Ok(ScanDbWriter {
            db,
            clubs: HashMap::new(),
            clubs_by_name: HashMap::new(),
            clubs_without_reputation: HashSet::new(),
            nations: HashMap::new(),
            insert_club: db.prepare("INSERT INTO club (id, name, division, reputation) VALUES (?, ?, ?, ?)")?,
            set_club_reputation: db.prepare("UPDATE club SET reputation = ? WHERE id = ?")?,
            insert_nation: db.prepare("INSERT INTO nation (id, name) VALUES (?, ?)")?,
            insert_player: insert_for(db, "player", &player_columns())?,
            insert_staff: insert_for(db, "staff", &staff_columns())?,
        })
    }

    pub fn meta(&mut self, meta: &ScanMeta) -> Result<()> {
        let mut insert = self.db.prepare_cached("INSERT OR REPLACE INTO meta (key, value) VALUES (?, ?)")?;
        insert.execute(("schema", SCAN_SCHEMA))?;
        insert.execute(("schemaVersion", SCAN_SCHEMA_VERSION.to_string()))?;
        insert.execute(("meta", serde_json::to_string(meta)?))?;
        Ok(())
    }

    fn club_id(&mut self, name: Option<&str>, division: Option<&str>, reputation: Option<i32>) -> Result<Option<i64>> {
        let Some(name) = name.filter(|n| !n.is_empty()) else { return Ok(None) };
        let key = (name.to_string(), division.unwrap_or("").to_string());
        match self.clubs.get(&key) {
            None => {
                let id = self.clubs.len() as i64 + 1;
                self.clubs.insert(key, id);
                self.insert_club.execute((id, name, division, reputation))?;
                self.clubs_by_name.entry(name.to_string()).or_insert(id);
                if reputation.is_none() {
                    self.clubs_without_reputation.insert(id);
                }
                Ok(Some(id))
            }
            Some(&id) => {
                if let Some(r) = reputation
                    && self.clubs_without_reputation.remove(&id)
                {
                    self.set_club_reputation.execute((r, id))?;
                }
                Ok(Some(id))
            }
        }
    }

    fn nation_id(&mut self, name: Option<&str>) -> Result<Option<i64>> {
        let Some(name) = name.filter(|n| !n.is_empty()) else { return Ok(None) };
        if let Some(&id) = self.nations.get(name) {
            return Ok(Some(id));
        }
        let id = self.nations.len() as i64 + 1;
        self.nations.insert(name.to_string(), id);
        self.insert_nation.execute((id, name))?;
        Ok(Some(id))
    }

    /// Binds the shared person columns (1-based parameters 1..=23); returns the next index.
    fn bind_person(&mut self, staff: bool, p: &Person) -> Result<usize> {
        let nation = self.nation_id(p.nationality)?;
        let club = self.club_id(p.club, p.division, p.club_reputation)?;
        let st = if staff { &mut self.insert_staff } else { &mut self.insert_player };
        st.raw_bind_parameter(1, p.uid)?;
        st.raw_bind_parameter(2, p.name)?;
        st.raw_bind_parameter(3, p.birth_date)?;
        st.raw_bind_parameter(4, p.age)?;
        st.raw_bind_parameter(5, nation)?;
        st.raw_bind_parameter(6, p.nation_id)?;
        st.raw_bind_parameter(7, p.female as i64)?;
        st.raw_bind_parameter(8, club)?;
        st.raw_bind_parameter(9, p.ca)?;
        st.raw_bind_parameter(10, p.pa)?;
        st.raw_bind_parameter(11, p.wage)?;
        st.raw_bind_parameter(12, p.contract_expires)?;
        st.raw_bind_parameter(13, p.reputation.current)?;
        st.raw_bind_parameter(14, p.reputation.world)?;
        st.raw_bind_parameter(15, p.in_search as i64)?;
        let mut i = 16;
        for v in p.personality.values() {
            st.raw_bind_parameter(i, v)?;
            i += 1;
        }
        Ok(i)
    }

    pub fn player(&mut self, p: &ScanPlayer) -> Result<()> {
        // A loan: the owner club comes with a name only; reuse a club of that name when there is one.
        let owner = match p.owner_club.as_deref().filter(|o| !o.is_empty()) {
            Some(o) => match self.clubs_by_name.get(o) {
                Some(&id) => Some(id),
                None => self.club_id(Some(o), None, None)?,
            },
            None => None,
        };
        let mut i = self.bind_person(false, &person!(p))?;
        let st = &mut self.insert_player;
        let mut bind = |v: Option<i64>| -> Result<()> {
            st.raw_bind_parameter(i, v)?;
            i += 1;
            Ok(())
        };
        bind(owner)?;
        bind(p.team_type.map(i64::from))?;
        bind(Some(p.foot.left as i64))?;
        bind(Some(p.foot.right as i64))?;
        bind(p.height.map(i64::from))?;
        bind(p.value)?;
        bind(p.asking_price)?;
        bind(Some(p.transfer_status.flags()))?;
        for v in p.positions.0 {
            bind(v.map(i64::from))?;
        }
        for &slot in PLAYER_ATTR_SLOTS.iter() {
            bind(p.attributes.0[slot].map(i64::from))?;
        }
        for v in p.hidden.0 {
            bind(v.map(i64::from))?;
        }
        self.insert_player.raw_execute()?;
        Ok(())
    }

    pub fn staff(&mut self, s: &ScanStaff) -> Result<()> {
        let mut i = self.bind_person(true, &person!(s))?;
        let join = |v: &[u8]| v.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(",");
        let st = &mut self.insert_staff;
        st.raw_bind_parameter(i, s.job.as_deref())?;
        st.raw_bind_parameter(i + 1, s.job_id)?;
        st.raw_bind_parameter(i + 2, join(&s.preferred_jobs))?;
        st.raw_bind_parameter(i + 3, s.job_preferences.as_deref().map(join))?;
        i += 4;
        for v in s.attributes.0 {
            st.raw_bind_parameter(i, v.map(i64::from))?;
            i += 1;
        }
        st.raw_execute()?;
        Ok(())
    }

    /// Add the indexes and refresh SQLite's statistics.
    pub fn finish(self) -> Result<ScanDbCounts> {
        let db = self.db;
        drop(self);
        finish_scan_db(db)
    }
}

/// The empty tables of a scan database. The reader fills a database made like this itself
/// (`--sqlite`, reader/src/SqliteWriter.cs), finding the columns by name.
pub fn create_scan_tables(db: &Connection) -> Result<()> {
    db.execute_batch(&format!("PRAGMA user_version = {SCAN_DB_VERSION};"))?;
    db.execute_batch(&create_tables())?;
    Ok(())
}

pub(crate) fn count(db: &Connection, table: &str) -> Result<u64> {
    Ok(db.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get::<_, i64>(0))? as u64)
}

/// After the rows are in: add the indexes, refresh SQLite's statistics, and count the people.
pub fn finish_scan_db(db: &Connection) -> Result<ScanDbCounts> {
    // Reading the tables through a memory map is about a fifth faster than through read calls.
    db.execute_batch(MMAP_PRAGMA)?;
    db.execute_batch(INDEXES)?;
    db.execute_batch("ANALYZE;")?;
    // The bundled SQLite also writes sqlite_stat4 (SQLITE_ENABLE_STAT4); the files the app always
    // made have sqlite_stat1 only, so they stay that way.
    db.execute_batch("DROP TABLE IF EXISTS sqlite_stat4;")?;
    // Counted from the tables: a uid seen twice is stored once.
    Ok(ScanDbCounts { players: count(db, "player")?, staff: count(db, "staff")? })
}

/// Settings for a fast one-off bulk load into a new file (it is thrown away if the import fails).
/// The person tables are keyed by uid, which arrives in no order, so a page cache big enough for
/// the tables (256 MB) saves re-reading pages: about 1 s of a 400,000-player import.
pub const BULK_LOAD_PRAGMAS: &str =
    "PRAGMA journal_mode = OFF; PRAGMA synchronous = OFF; PRAGMA temp_store = MEMORY; PRAGMA cache_size = -262144;";

/// Map up to 1 GB of the file into memory for reads (a whole-save scan is about 145 MB). Not
/// stored in the file.
pub(crate) const MMAP_PRAGMA: &str = "PRAGMA mmap_size = 1073741824;";

/// Run `f` in one transaction; rolled back when it fails.
fn in_transaction<T>(db: &Connection, f: impl FnOnce() -> Result<T>) -> Result<T> {
    db.execute_batch("BEGIN")?;
    match f() {
        Ok(v) => {
            db.execute_batch("COMMIT")?;
            Ok(v)
        }
        Err(e) => {
            let _ = db.execute_batch("ROLLBACK");
            Err(e)
        }
    }
}

/// Write an in-memory scan (the sample scan, tests) into an empty database.
pub fn write_scan_file(db: &Connection, scan: &ScanFile) -> Result<ScanDbCounts> {
    let mut writer = ScanDbWriter::new(db)?;
    in_transaction(db, || {
        writer.meta(&scan.meta)?;
        for p in &scan.players {
            writer.player(p)?;
        }
        for s in &scan.staff {
            writer.staff(s)?;
        }
        Ok(())
    })?;
    writer.finish()
}

/// Errs unless `value` is the header line of a scan this app can read (`assertScanHeader`);
/// returns its meta.
pub fn assert_scan_header(value: Value) -> Result<ScanMeta> {
    let Value::Object(mut v) = value else { return Err(Error::invalid("Not a Scout Reporter scan file.")) };
    if v.get("schema").and_then(Value::as_str) != Some(SCAN_SCHEMA) {
        return Err(Error::invalid("Not a Scout Reporter scan file."));
    }
    match v.get("schemaVersion") {
        Some(n) if n.as_u64() == Some(SCAN_SCHEMA_VERSION as u64) => {}
        Some(n) => return Err(Error::invalid(unsupported_version_message(n))),
        None => return Err(Error::invalid(unsupported_version_message(&Value::String("undefined".into())))),
    }
    match v.remove("meta") {
        Some(meta @ Value::Object(_)) => {
            serde_json::from_value(meta).map_err(|e| Error::invalid(format!("The scan file's meta line is not valid: {e}.")))
        }
        _ => Err(Error::invalid("The scan file has no meta line.")),
    }
}

/// Rows per transaction while streaming: big enough to be fast, small enough to report progress.
const BATCH: usize = 5_000;

enum Record {
    Player(ScanPlayer),
    Staff(ScanStaff),
    Other,
}

/// One record line. The reader writes `kind` first, so that is checked without parsing twice.
fn parse_record(line: &str) -> serde_json::Result<Record> {
    if line.starts_with(r#"{"kind":"player""#) {
        return serde_json::from_str(line).map(Record::Player);
    }
    if line.starts_with(r#"{"kind":"staff""#) {
        return serde_json::from_str(line).map(Record::Staff);
    }
    let value: Value = serde_json::from_str(line)?;
    match value.get("kind").and_then(Value::as_str) {
        Some("player") => serde_json::from_value(value).map(Record::Player),
        Some("staff") => serde_json::from_value(value).map(Record::Staff),
        _ => Ok(Record::Other),
    }
}

/// Import the reader's lines file into an empty database: line 1 is the header (schema, version,
/// meta), then one player or staff object per line. `on_batch` is called after every committed
/// batch with the bytes read so far.
pub fn import_scan_lines<R: BufRead>(
    db: &Connection,
    mut lines: R,
    mut on_batch: impl FnMut(u64),
) -> Result<(ScanMeta, ScanDbCounts)> {
    let mut writer = ScanDbWriter::new(db)?;
    let mut meta: Option<ScanMeta> = None;
    let mut in_batch = 0;
    let mut line_no = 0;
    let mut bytes = 0u64;
    let mut buf = String::new();
    in_transaction(db, || {
        loop {
            buf.clear();
            let n = lines.read_line(&mut buf)?;
            if n == 0 {
                break;
            }
            bytes += n as u64;
            line_no += 1;
            let line = buf.trim();
            if line.is_empty() {
                continue;
            }
            let not_json = |has_meta: bool| {
                Error::invalid(format!(
                    "Line {line_no} of the scan file is not valid JSON{}.",
                    if has_meta { "" } else { " (is this a scan file?)" }
                ))
            };
            if meta.is_none() {
                let value: Value = serde_json::from_str(line).map_err(|_| not_json(false))?;
                let m = assert_scan_header(value)?;
                writer.meta(&m)?;
                meta = Some(m);
                continue;
            }
            match parse_record(line) {
                Ok(Record::Player(p)) => writer.player(&p)?,
                Ok(Record::Staff(s)) => writer.staff(&s)?,
                Ok(Record::Other) => {}
                Err(e) if e.is_data() => {
                    return Err(Error::invalid(format!("Line {line_no} of the scan file is not a valid scan record: {e}.")));
                }
                Err(_) => return Err(not_json(true)),
            }
            in_batch += 1;
            if in_batch >= BATCH {
                db.execute_batch("COMMIT")?;
                on_batch(bytes);
                db.execute_batch("BEGIN")?;
                in_batch = 0;
            }
        }
        Ok(())
    })?;
    let Some(meta) = meta else { return Err(Error::invalid("The scan file is empty.")) };
    Ok((meta, writer.finish()?))
}

/// `{"kind":"<kind>",...record}`.
fn with_kind(kind: &str, record: &impl Serialize) -> String {
    let json = serde_json::to_string(record).expect("scan records serialise");
    format!(r#"{{"kind":"{kind}"{}{}"#, if json.len() > 2 { "," } else { "" }, &json[1..])
}

/// The lines file for an in-memory scan (tests, and to turn a JSON scan into the reader's format).
pub fn scan_to_lines(scan: &ScanFile) -> impl Iterator<Item = String> + '_ {
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Header<'a> {
        schema: &'a str,
        schema_version: u32,
        meta: &'a ScanMeta,
    }
    let header = serde_json::to_string(&Header { schema: SCAN_SCHEMA, schema_version: SCAN_SCHEMA_VERSION, meta: &scan.meta })
        .expect("scan meta serialises");
    std::iter::once(header)
        .chain(scan.players.iter().map(|p| with_kind("player", p)))
        .chain(scan.staff.iter().map(|s| with_kind("staff", s)))
}
