//! Writes a scan straight into the app's scan database (`--sqlite`), instead of the lines file the
//! app would then parse and import: a whole save is about 700 MB of JSON, and writing, reading and
//! parsing it took longer than reading FM. The caller creates the empty database (the tables are
//! defined once, in scoutreporter-core's `scan::db_schema`) and adds the indexes afterwards; this
//! fills it with exactly the rows the app's own import makes from the lines file, column by column,
//! found by name.
//!
//! SQLite is bundled (rusqlite's `bundled` feature). The hot statements are driven through SQLite's
//! C API directly: one writing thread, a connection without a mutex, binds without checks.

use std::ffi::{CStr, CString, c_char, c_int};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::thread::JoinHandle;

use rusqlite::{Connection, OpenFlags, ffi};
use rustc_hash::FxHashMap;

use crate::dump_writer;
use crate::fields::{PLAYER_ATTRS, PLAYER_HIDDEN_ATTRS, POSITIONS, STAFF_ATTR_KEYS};
use crate::person::{Name, Person};

/// Takes the people of a scan while they are read, in order, a batch at a time.
pub trait PersonSink: Sync {
    /// Called on the reading threads for each person, before the batch is handed over: works out
    /// the row so the one writing thread only binds it.
    fn prepare(&self, p: &Person) -> Encoded;
    fn players(&self, batch: Vec<Encoded>);
    fn staff(&self, batch: Vec<Encoded>);
}

/// A missing number in Encoded::ints (no stored value comes near it).
const NULL: i64 = i64::MIN;

/// A person's row, worked out ahead. Clubs and nations get their ids while writing, in order.
pub struct Encoded {
    ints: Box<[i64]>,
    texts: Box<[Option<String>]>,
    nationality: Option<Name>,
    club: Option<Name>,
    division: Option<Name>,
    club_rep: i32,
    /// The owner club of a loaned player (only when it differs from `club`).
    owner: Option<Name>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Col {
    Uid,
    Name,
    BirthDate,
    Age,
    NationId,
    FmNationId,
    Female,
    ClubId,
    Ca,
    Pa,
    Wage,
    ContractExpires,
    RepCurrent,
    RepWorld,
    InSearch,
    Personality,
    OwnerClubId,
    TeamType,
    FootLeft,
    FootRight,
    Height,
    Value,
    AskingPrice,
    TransferFlags,
    Position,
    Attribute,
    Hidden,
    Job,
    JobId,
    PreferredJobs,
    JobPreferences,
}

impl Col {
    fn is_text(self) -> bool {
        matches!(self, Col::Name | Col::BirthDate | Col::ContractExpires | Col::Job | Col::PreferredJobs | Col::JobPreferences)
    }
}

#[derive(Clone, Debug)]
struct Column {
    name: String,
    kind: Col,
    /// Personality key, or the index into the person's keyed set (attribute, position, hidden);
    /// None for a key the reader does not have (always null).
    key: Option<String>,
    index: Option<usize>,
    /// Slot in Encoded::texts for text columns.
    text_slot: usize,
}

/// The column for a table column name; None = a column the reader does not know.
fn column_for(name: &str, is_player: bool) -> Option<Column> {
    let kind = match name {
        "uid" => Some(Col::Uid),
        "name" => Some(Col::Name),
        "birth_date" => Some(Col::BirthDate),
        "age" => Some(Col::Age),
        "nation_id" => Some(Col::NationId),
        "fm_nation_id" => Some(Col::FmNationId),
        "female" => Some(Col::Female),
        "club_id" => Some(Col::ClubId),
        "ca" => Some(Col::Ca),
        "pa" => Some(Col::Pa),
        "wage" => Some(Col::Wage),
        "contract_expires" => Some(Col::ContractExpires),
        "rep_current" => Some(Col::RepCurrent),
        "rep_world" => Some(Col::RepWorld),
        "in_search" => Some(Col::InSearch),
        "owner_club_id" if is_player => Some(Col::OwnerClubId),
        "team_type" if is_player => Some(Col::TeamType),
        "foot_left" if is_player => Some(Col::FootLeft),
        "foot_right" if is_player => Some(Col::FootRight),
        "height" if is_player => Some(Col::Height),
        "value" if is_player => Some(Col::Value),
        "asking_price" if is_player => Some(Col::AskingPrice),
        "transfer_flags" if is_player => Some(Col::TransferFlags),
        "job" if !is_player => Some(Col::Job),
        "job_id" if !is_player => Some(Col::JobId),
        "preferred_jobs" if !is_player => Some(Col::PreferredJobs),
        "job_preferences" if !is_player => Some(Col::JobPreferences),
        _ => None,
    };
    let col = |kind, key: Option<&str>, index| Column { name: name.to_string(), kind, key: key.map(str::to_string), index, text_slot: 0 };
    if let Some(k) = kind {
        return Some(col(k, None, None));
    }
    if let Some(key) = name.strip_prefix("per_") {
        return Some(col(Col::Personality, Some(key), None));
    }
    if let Some(key) = name.strip_prefix("pos_")
        && is_player
    {
        return Some(col(Col::Position, Some(key), POSITIONS.iter().position(|p| p.0 == key)));
    }
    if let Some(key) = name.strip_prefix("a_") {
        let index = if is_player { PLAYER_ATTRS.iter().position(|a| a.0 == key) } else { STAFF_ATTR_KEYS.iter().position(|a| *a == key) };
        return Some(col(Col::Attribute, Some(key), index));
    }
    if let Some(key) = name.strip_prefix("h_")
        && is_player
    {
        return Some(col(Col::Hidden, Some(key), PLAYER_HIDDEN_ATTRS.iter().position(|a| a.0 == key)));
    }
    None
}

struct Columns {
    cols: Vec<Column>,
    texts: usize,
}

fn encode(columns: &Columns, p: &Person) -> Encoded {
    let cols = &columns.cols;
    let mut ints = vec![NULL; cols.len()].into_boxed_slice();
    let mut texts: Box<[Option<String>]> = (0..columns.texts).map(|_| None).collect();
    let pos = |v: i64| if v > 0 { v } else { NULL };
    let keyed = |set: &[i8], index: Option<usize>| match index.map(|i| set[i]) {
        Some(v) if v >= 0 => v as i64,
        _ => NULL,
    };
    for (i, c) in cols.iter().enumerate() {
        let v = match c.kind {
            Col::Uid => p.uid as i64,
            Col::Name => {
                texts[c.text_slot] = Some(p.name.clone().unwrap_or_else(|| "?".to_string()));
                NULL
            }
            Col::BirthDate => {
                texts[c.text_slot] = p.birth_date();
                NULL
            }
            Col::Age => pos(p.age as i64),
            Col::FmNationId => pos(p.nation_id as i64),
            Col::Female => i64::from(p.gender == 1),
            Col::Ca => p.ca as i64,
            Col::Pa => p.pa as i64,
            Col::Wage => pos(p.wage),
            Col::ContractExpires => {
                texts[c.text_slot] = p.contract_expires.clone();
                NULL
            }
            Col::RepCurrent => p.cur_rep as i64,
            Col::RepWorld => p.world_rep as i64,
            Col::InSearch => i64::from(p.in_search),
            Col::Personality => pos(p.personality(c.key.as_deref().unwrap_or("")) as i64),
            Col::TeamType => {
                if p.team_type >= 0 {
                    p.team_type as i64
                } else {
                    NULL
                }
            }
            Col::FootLeft => p.foot_left as i64,
            Col::FootRight => p.foot_right as i64,
            Col::Height => pos(p.height as i64),
            Col::Value => pos(p.value),
            Col::AskingPrice => pos(p.asking_price),
            Col::TransferFlags => {
                (i64::from(p.listed)) | (i64::from(p.loan_listed) << 1) | (i64::from(p.not_for_sale) << 2) | (i64::from(p.set_for_release) << 3)
            }
            Col::Position => keyed(&p.positions, c.index),
            Col::Attribute => keyed(if p.is_player { &p.attributes } else { &p.staff_attributes }, c.index),
            Col::Hidden => keyed(&p.hidden, c.index),
            Col::Job => {
                texts[c.text_slot] = p.job.map(str::to_string);
                NULL
            }
            Col::JobId => pos(p.job_id as i64),
            Col::PreferredJobs => {
                texts[c.text_slot] = Some(p.preferred_jobs.iter().map(|g| g.to_string()).collect::<Vec<_>>().join(","));
                NULL
            }
            Col::JobPreferences => {
                texts[c.text_slot] = p.job_preferences.map(|t| t.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(","));
                NULL
            }
            // NationId, ClubId, OwnerClubId: given while writing.
            Col::NationId | Col::ClubId | Col::OwnerClubId => NULL,
        };
        ints[i] = v;
    }
    let loaned = p.is_player && p.owner_club.is_some() && p.owner_club != p.club;
    Encoded {
        ints,
        texts,
        nationality: p.nationality.clone(),
        club: p.club.clone(),
        division: p.division.clone(),
        club_rep: p.club_rep,
        owner: if loaned { p.owner_club.clone() } else { None },
    }
}

// ---------- SQLite statements (C API) ----------

struct Stmt {
    h: *mut ffi::sqlite3_stmt,
    db: *mut ffi::sqlite3,
}

// A statement is used by one thread at a time (the writing thread).
unsafe impl Send for Stmt {}

fn errmsg(db: *mut ffi::sqlite3) -> String {
    if db.is_null() {
        return "no database".to_string();
    }
    unsafe { CStr::from_ptr(ffi::sqlite3_errmsg(db)).to_string_lossy().into_owned() }
}

impl Stmt {
    fn prepare(db: *mut ffi::sqlite3, sql: &str) -> Result<Stmt, String> {
        let c = CString::new(sql).map_err(|e| e.to_string())?;
        let mut h = std::ptr::null_mut();
        let rc = unsafe { ffi::sqlite3_prepare_v2(db, c.as_ptr(), -1, &mut h, std::ptr::null_mut()) };
        if rc != ffi::SQLITE_OK {
            let short: String = sql.chars().take(60).collect();
            return Err(format!("Writing the scan database failed: {} ({short})", errmsg(db)));
        }
        Ok(Stmt { h, db })
    }

    #[inline]
    fn int(&self, at: c_int, v: Option<i64>) {
        unsafe {
            match v {
                Some(n) => ffi::sqlite3_bind_int64(self.h, at, n),
                None => ffi::sqlite3_bind_null(self.h, at),
            };
        }
    }

    #[inline]
    fn text(&self, at: c_int, s: Option<&str>) {
        unsafe {
            match s {
                Some(s) => ffi::sqlite3_bind_text(self.h, at, s.as_ptr() as *const c_char, s.len() as c_int, ffi::SQLITE_TRANSIENT()),
                None => ffi::sqlite3_bind_null(self.h, at),
            };
        }
    }

    fn run(&self) -> Result<(), String> {
        let rc = unsafe { ffi::sqlite3_step(self.h) };
        unsafe { ffi::sqlite3_reset(self.h) };
        if rc != ffi::SQLITE_DONE {
            return Err(format!("Writing the scan database failed: {}", errmsg(self.db)));
        }
        Ok(())
    }
}

impl Drop for Stmt {
    fn drop(&mut self) {
        unsafe { ffi::sqlite3_finalize(self.h) };
    }
}

/// The connection and what the writing thread keeps: club and nation ids, prepared statements.
struct Inner {
    // Statements first: they are finalized before the connection closes.
    insert_club: Stmt,
    set_club_reputation: Stmt,
    insert_nation: Stmt,
    insert_player: Stmt,
    insert_staff: Stmt,
    clubs: FxHashMap<(Name, Option<Name>), i64>,
    clubs_by_name: FxHashMap<Name, i64>,
    clubs_without_reputation: rustc_hash::FxHashSet<i64>,
    nations: FxHashMap<Name, i64>,
    player_cols: Arc<Columns>,
    staff_cols: Arc<Columns>,
    conn: Connection,
}

enum Msg {
    Players(Vec<Encoded>),
    Staff(Vec<Encoded>),
    Finish(String),
}

/// See the module documentation.
pub struct SqliteWriter {
    /// The connection until `begin` hands it to the writing thread.
    inner: std::sync::Mutex<Option<Inner>>,
    player_cols: Arc<Columns>,
    staff_cols: Arc<Columns>,
    tx: Option<SyncSender<Msg>>,
    writing: Option<JoinHandle<Result<(), String>>>,
}

fn sqlite_error_text(e: &rusqlite::Error) -> String {
    match e {
        rusqlite::Error::SqliteFailure(_, Some(m)) => m.clone(),
        rusqlite::Error::SqliteFailure(err, None) => err.to_string(),
        other => other.to_string(),
    }
}

impl SqliteWriter {
    /// Open the empty database the caller made at `path`.
    pub fn open(path: &str) -> Result<SqliteWriter, String> {
        // No mutex: one thread uses the connection at a time (the writing thread), and a mutex on
        // every bind is a large part of 65 million binds.
        let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX)
            .map_err(|e| format!("Could not open the scan database ({}).", sqlite_error_text(&e)))?;
        // A one-off bulk load into a new file, which the app throws away if anything fails.
        exec(&conn, "PRAGMA journal_mode = OFF; PRAGMA synchronous = OFF; PRAGMA temp_store = MEMORY; PRAGMA cache_size = -262144;")?;
        let db = unsafe { conn.handle() };
        let insert_club = Stmt::prepare(db, "INSERT INTO club (id, name, division, reputation) VALUES (?, ?, ?, ?)")?;
        let set_club_reputation = Stmt::prepare(db, "UPDATE club SET reputation = ? WHERE id = ?")?;
        let insert_nation = Stmt::prepare(db, "INSERT INTO nation (id, name) VALUES (?, ?)")?;
        let player_cols = Arc::new(columns(&conn, "player", true)?);
        let staff_cols = Arc::new(columns(&conn, "staff", false)?);
        let insert_player = Stmt::prepare(db, &insert_for("player", &player_cols))?;
        let insert_staff = Stmt::prepare(db, &insert_for("staff", &staff_cols))?;
        Ok(SqliteWriter {
            inner: std::sync::Mutex::new(Some(Inner {
                insert_club,
                set_club_reputation,
                insert_nation,
                insert_player,
                insert_staff,
                clubs: FxHashMap::default(),
                clubs_by_name: FxHashMap::default(),
                clubs_without_reputation: Default::default(),
                nations: FxHashMap::default(),
                player_cols: player_cols.clone(),
                staff_cols: staff_cols.clone(),
                conn,
            })),
            player_cols,
            staff_cols,
            tx: None,
            writing: None,
        })
    }

    /// Start the transaction and the writing thread: from now on the people handed over (players,
    /// then staff) are written while the scan reads the next ones.
    pub fn begin(&mut self) -> Result<(), String> {
        let Some(inner) = self.inner.get_mut().unwrap_or_else(|e| e.into_inner()).take() else { return Ok(()) };
        exec(&inner.conn, "BEGIN")?;
        let (tx, rx) = sync_channel::<Msg>(16);
        self.tx = Some(tx);
        self.writing = Some(
            std::thread::Builder::new()
                .name("scoutreporter-reader-sqlite".to_string())
                .spawn(move || write_loop(inner, rx))
                .map_err(|e| e.to_string())?,
        );
        Ok(())
    }

    /// Wait for the people still queued, add the meta rows and commit. The database is closed when
    /// this returns.
    pub fn finish(&mut self, meta_json: String) -> Result<(), String> {
        if let Some(tx) = self.tx.take() {
            let _ = tx.send(Msg::Finish(meta_json));
        }
        match self.writing.take() {
            Some(h) => h.join().unwrap_or_else(|_| Err("the writing thread failed".to_string())),
            None => Ok(()),
        }
    }

    /// Write a whole scan at once (search and club scans, read before they are written).
    pub fn write(&mut self, players: &[Person], staff: &[Person], meta_json: String) -> Result<(), String> {
        self.begin()?;
        for chunk in players.chunks(8192) {
            self.players(chunk.iter().map(|p| encode(&self.player_cols, p)).collect());
        }
        for chunk in staff.chunks(8192) {
            self.staff(chunk.iter().map(|p| encode(&self.staff_cols, p)).collect());
        }
        self.finish(meta_json)
    }
}

impl PersonSink for SqliteWriter {
    fn prepare(&self, p: &Person) -> Encoded {
        encode(if p.is_player { &self.player_cols } else { &self.staff_cols }, p)
    }
    fn players(&self, batch: Vec<Encoded>) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(Msg::Players(batch)); // a failed writer reports in finish()
        }
    }
    fn staff(&self, batch: Vec<Encoded>) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(Msg::Staff(batch));
        }
    }
}

impl Drop for SqliteWriter {
    /// Not committed (the scan failed, or was refused): stop the writing thread and keep nothing.
    fn drop(&mut self) {
        self.tx = None;
        if let Some(h) = self.writing.take() {
            let _ = h.join();
        }
    }
}

fn write_loop(mut inner: Inner, rx: Receiver<Msg>) -> Result<(), String> {
    let mut committed = false;
    let outcome = (|| {
        for msg in rx.iter() {
            match msg {
                Msg::Players(batch) => {
                    for e in batch {
                        inner.player(e)?;
                    }
                }
                Msg::Staff(batch) => {
                    for e in batch {
                        inner.staff(e)?;
                    }
                }
                Msg::Finish(meta) => {
                    let st = Stmt::prepare(unsafe { inner.conn.handle() }, "INSERT OR REPLACE INTO meta (key, value) VALUES (?, ?)")?;
                    for (key, value) in [
                        ("schema", dump_writer::SCHEMA.to_string()),
                        ("schemaVersion", dump_writer::SCHEMA_VERSION.to_string()),
                        ("meta", meta),
                    ] {
                        st.text(1, Some(key));
                        st.text(2, Some(&value));
                        st.run()?;
                    }
                    drop(st);
                    exec(&inner.conn, "COMMIT")?;
                    committed = true;
                    return Ok(());
                }
            }
        }
        Ok(())
    })();
    if !committed {
        let _ = exec(&inner.conn, "ROLLBACK");
    }
    // Drained so a reading thread blocked on a full queue goes on (its people are dropped).
    drop(rx);
    outcome
}

impl Inner {
    fn player(&mut self, e: Encoded) -> Result<(), String> {
        // A loan: the owner club comes with a name only; reuse a club of that name when there is one.
        // Resolved before the person's own club, as the app's import does, so the clubs get the same ids.
        let owner = match &e.owner {
            Some(o) => match self.clubs_by_name.get(o) {
                Some(&id) => Some(id),
                None => self.club_id(Some(o.clone()), None, None)?,
            },
            None => None,
        };
        let cols = self.player_cols.clone();
        self.row(true, &cols, e, owner)
    }

    fn staff(&mut self, e: Encoded) -> Result<(), String> {
        let cols = self.staff_cols.clone();
        self.row(false, &cols, e, None)
    }

    fn row(&mut self, player: bool, cols: &Columns, e: Encoded, owner: Option<i64>) -> Result<(), String> {
        for (i, c) in cols.cols.iter().enumerate() {
            let at = (i + 1) as c_int;
            match c.kind {
                Col::NationId => {
                    let id = self.nation_id(e.nationality.clone())?;
                    self.stmt(player).int(at, id);
                }
                Col::ClubId => {
                    let id = self.club_id(e.club.clone(), e.division.clone(), (e.club_rep > 0).then_some(e.club_rep as i64))?;
                    self.stmt(player).int(at, id);
                }
                Col::OwnerClubId => self.stmt(player).int(at, owner),
                k if k.is_text() => self.stmt(player).text(at, e.texts[c.text_slot].as_deref()),
                _ => self.stmt(player).int(at, (e.ints[i] != NULL).then_some(e.ints[i])),
            }
        }
        self.stmt(player).run()
    }

    #[inline]
    fn stmt(&self, player: bool) -> &Stmt {
        if player { &self.insert_player } else { &self.insert_staff }
    }

    fn club_id(&mut self, name: Option<Name>, division: Option<Name>, reputation: Option<i64>) -> Result<Option<i64>, String> {
        let Some(name) = name.filter(|n| !n.is_empty()) else { return Ok(None) };
        // As the app's import: no division and an empty one are the same club.
        let key = (name.clone(), division.clone().filter(|d| !d.is_empty()));
        match self.clubs.get(&key) {
            None => {
                let id = self.clubs.len() as i64 + 1;
                self.clubs.insert(key, id);
                self.insert_club.int(1, Some(id));
                self.insert_club.text(2, Some(&name));
                self.insert_club.text(3, division.as_deref());
                self.insert_club.int(4, reputation);
                self.insert_club.run()?;
                self.clubs_by_name.entry(name).or_insert(id);
                if reputation.is_none() {
                    self.clubs_without_reputation.insert(id);
                }
                Ok(Some(id))
            }
            Some(&id) => {
                if reputation.is_some() && self.clubs_without_reputation.remove(&id) {
                    self.set_club_reputation.int(1, reputation);
                    self.set_club_reputation.int(2, Some(id));
                    self.set_club_reputation.run()?;
                }
                Ok(Some(id))
            }
        }
    }

    fn nation_id(&mut self, name: Option<Name>) -> Result<Option<i64>, String> {
        let Some(name) = name.filter(|n| !n.is_empty()) else { return Ok(None) };
        if let Some(&id) = self.nations.get(&name) {
            return Ok(Some(id));
        }
        let id = self.nations.len() as i64 + 1;
        self.insert_nation.int(1, Some(id));
        self.insert_nation.text(2, Some(&name));
        self.insert_nation.run()?;
        self.nations.insert(name, id);
        Ok(Some(id))
    }
}

fn exec(conn: &Connection, sql: &str) -> Result<(), String> {
    conn.execute_batch(sql).map_err(|e| format!("Writing the scan database failed: {}", sqlite_error_text(&e)))
}

/// The table's columns in order, each with the value it holds. An unknown column is an error.
fn columns(conn: &Connection, table: &str, is_player: bool) -> Result<Columns, String> {
    let read = || -> rusqlite::Result<Vec<String>> {
        let mut st = conn.prepare(&format!("PRAGMA table_info({table})"))?;
        let names = st.query_map([], |r| r.get::<_, String>(1))?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(names)
    };
    let names = read().map_err(|e| format!("Reading the scan database failed: {}", sqlite_error_text(&e)))?;
    let mut cols = Vec::with_capacity(names.len());
    let mut texts = 0;
    for name in names {
        let Some(mut c) = column_for(&name, is_player) else {
            return Err(format!("The scan database has a column the reader does not know ({table}.{name}): update the reader with the app."));
        };
        if c.kind.is_text() {
            c.text_slot = texts;
            texts += 1;
        }
        cols.push(c);
    }
    if cols.is_empty() {
        return Err(format!("The scan database has no {table} table."));
    }
    Ok(Columns { cols, texts })
}

fn insert_for(table: &str, cols: &Columns) -> String {
    format!(
        "INSERT OR REPLACE INTO {table} ({}) VALUES ({})",
        cols.cols.iter().map(|c| c.name.as_str()).collect::<Vec<_>>().join(", "),
        cols.cols.iter().map(|_| "?").collect::<Vec<_>>().join(", ")
    )
}

/// Create an empty scan database (the tables of scoutreporter-core's `scan::db_schema`), as the
/// desktop app does before a `--sqlite` scan. Replaces `path`. For tests and benchmarks.
pub fn create_scan_db(path: &str) -> Result<(), String> {
    use scoutreporter_core::scan::db_schema;
    if std::path::Path::new(path).exists() {
        std::fs::remove_file(path).map_err(|e| format!("Could not replace {path}: {e}"))?;
    }
    let conn = Connection::open(path).map_err(|e| format!("Could not create {path}: {}", sqlite_error_text(&e)))?;
    conn.execute_batch(&format!("PRAGMA user_version = {};\n{}", db_schema::SCAN_DB_VERSION, db_schema::create_tables()))
        .map_err(|e| format!("Could not create the tables in {path}: {}", sqlite_error_text(&e)))
}
