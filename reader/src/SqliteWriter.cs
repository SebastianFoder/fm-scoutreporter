using System.Globalization;
using System.Runtime.InteropServices;
using System.Text;

namespace ScoutReporter.Reader;

/// <summary>Takes the people of a scan while they are read, in order, a batch at a time.</summary>
internal interface IPersonSink
{
    /// <summary>Called on the reading threads for each person, before the batch is handed over.</summary>
    void Prepare(Person p);
    void Players(IReadOnlyList<Person> batch);
    void Staff(IReadOnlyList<Person> batch);
}

/// <summary>
/// Writes a scan straight into the app's scan database (`--sqlite`), instead of the lines file the
/// app would then parse and import: a whole save is about 700 MB of JSON, and writing, reading and
/// parsing it took longer than reading FM. The app creates the empty database (the tables are
/// defined once, in packages/core/scan/db/schema.ts) and adds the indexes afterwards; this fills it
/// with exactly the rows the app's own import (ScanDbWriter in packages/core/scan/db/write.ts) makes
/// from the lines file, column by column, found by name.
///
/// SQLite is Windows' own (winsqlite3.dll, part of Windows 10 and 11), so the reader ships nothing
/// extra for it.
/// </summary>
internal sealed unsafe class SqliteWriter : IPersonSink, IDisposable
{
    private readonly IntPtr _db;
    private readonly Dictionary<(string name, string division), long> _clubs = new();
    private readonly Dictionary<string, long> _clubsByName = new();
    private readonly HashSet<long> _clubsWithoutReputation = new();
    private readonly Dictionary<string, long> _nations = new();
    private readonly Stmt _insertClub, _setClubReputation, _insertNation, _insertPlayer, _insertStaff;
    private readonly Column[] _playerCols, _staffCols;

    /// <summary>Open the empty database the app made at `path`.</summary>
    public SqliteWriter(string path)
    {
        // No mutex: one thread uses the connection at a time (the writing thread, then the caller), and
        // a mutex on every bind is a large part of 65 million binds.
        int rc = Native.sqlite3_open_v2(Utf8(path), out _db, Native.OPEN_READWRITE | Native.OPEN_NOMUTEX, IntPtr.Zero);
        if (rc != Native.OK) throw new IOException($"Could not open the scan database ({ErrorText()}).");
        // A one-off bulk load into a new file, which the app throws away if anything fails.
        Exec("PRAGMA journal_mode = OFF; PRAGMA synchronous = OFF; PRAGMA temp_store = MEMORY; PRAGMA cache_size = -262144;");
        _insertClub = Prepare("INSERT INTO club (id, name, division, reputation) VALUES (?, ?, ?, ?)");
        _setClubReputation = Prepare("UPDATE club SET reputation = ? WHERE id = ?");
        _insertNation = Prepare("INSERT INTO nation (id, name) VALUES (?, ?)");
        _playerCols = Columns("player", isPlayer: true);
        _staffCols = Columns("staff", isPlayer: false);
        _insertPlayer = InsertFor("player", _playerCols);
        _insertStaff = InsertFor("staff", _staffCols);
    }

    private System.Collections.Concurrent.BlockingCollection<(bool staff, IReadOnlyList<Person> batch)> _queue;
    private Task _writing;
    private bool _committed;

    /// <summary>
    /// Start the transaction and the writing thread: from now on the people handed over (Players,
    /// Staff, players first) are written while the scan reads the next ones.
    /// </summary>
    public void Begin()
    {
        Exec("BEGIN");
        _queue = new(boundedCapacity: 16);
        _writing = Task.Factory.StartNew(() =>
        {
            foreach (var (staff, batch) in _queue.GetConsumingEnumerable())
                foreach (var p in batch)
                    if (staff) Staff(p); else Player(p);
        }, TaskCreationOptions.LongRunning);
    }

    public void Players(IReadOnlyList<Person> batch) => _queue.Add((false, batch));
    public void Staff(IReadOnlyList<Person> batch) => _queue.Add((true, batch));

    /// <summary>Wait for the people still queued, add the meta rows and commit.</summary>
    public void Finish(ScanResult r, string readerVersion, DatabaseChoice db, DateTime scannedAt)
    {
        _queue.CompleteAdding();
        _writing.GetAwaiter().GetResult();
        using (var meta = Prepare("INSERT OR REPLACE INTO meta (key, value) VALUES (?, ?)"))
        {
            foreach (var (key, value) in new[] {
                ("schema", DumpWriter.Schema),
                ("schemaVersion", DumpWriter.SchemaVersion.ToString(CultureInfo.InvariantCulture)),
                ("meta", DumpWriter.MetaJson(r, readerVersion, db, scannedAt)) })
            {
                meta.Text(1, key);
                meta.Text(2, value);
                meta.Run();
            }
        }
        Exec("COMMIT");
        _committed = true;
    }

    /// <summary>Write a whole scan at once (search and club scans, read before they are written).</summary>
    public void Write(ScanResult r, string readerVersion, DatabaseChoice db, DateTime scannedAt)
    {
        Begin();
        Players(r.Players);
        Staff(r.Staff);
        Finish(r, readerVersion, db, scannedAt);
    }

    // ---------- rows (the same values ScanDbWriter stores from the lines file) ----------

    private void Player(Person p)
    {
        // A loan: the owner club comes with a name only; reuse a club of that name when there is one.
        // Resolved before the person's own club, as the app's import does, so the clubs get the same ids.
        long? owner = p.OwnerClub != null && p.OwnerClub != p.Club
            ? _clubsByName.TryGetValue(p.OwnerClub, out long id) ? id : ClubId(p.OwnerClub, null, null)
            : null;
        Row(_insertPlayer, _playerCols, p, owner);
    }

    private void Staff(Person s) => Row(_insertStaff, _staffCols, s, null);

    /// <summary>
    /// A person's values, worked out ahead (Prepare, on the reading threads) so the one writing
    /// thread only binds them. Clubs and nations get their ids while writing, in order.
    /// </summary>
    private sealed class Encoded
    {
        public readonly long[] Ints;
        public readonly byte[][] Texts;
        public Encoded(int n) { Ints = new long[n]; Texts = new byte[n][]; }
    }

    /// <summary>A missing number in Encoded.Ints (no stored value comes near it).</summary>
    private const long Null = long.MinValue;

    public void Prepare(Person p) => p.Encoded = Encode(p.IsPlayer ? _playerCols : _staffCols, p);

    private static Encoded Encode(Column[] cols, Person p)
    {
        var e = new Encoded(cols.Length);
        static long Pos(long v) => v > 0 ? v : Null;
        static byte[] Utf8Text(string s) => s == null ? null : Encoding.UTF8.GetBytes(s);
        for (int i = 0; i < cols.Length; i++)
        {
            var c = cols[i];
            long v = Null;
            switch (c.Kind)
            {
                case Col.Uid: v = p.Uid; break;
                case Col.Name: e.Texts[i] = Utf8Text(p.Name ?? "?"); break;
                case Col.BirthDate:
                    e.Texts[i] = p.BirthYear > 0
                        ? Utf8Text(new DateTime(p.BirthYear, 1, 1).AddDays(p.BirthDoy - 1).ToString("yyyy-MM-dd", CultureInfo.InvariantCulture))
                        : null;
                    break;
                case Col.Age: v = Pos(p.Age); break;
                case Col.FmNationId: v = Pos(p.NationId); break;
                case Col.Female: v = p.Gender == 1 ? 1 : 0; break;
                case Col.Ca: v = p.Ca; break;
                case Col.Pa: v = p.Pa; break;
                case Col.Wage: v = Pos(p.Wage); break;
                case Col.ContractExpires: e.Texts[i] = Utf8Text(p.ContractExpires); break;
                case Col.RepCurrent: v = p.CurRep; break;
                case Col.RepWorld: v = p.WorldRep; break;
                case Col.InSearch: v = p.InSearch ? 1 : 0; break;
                case Col.Personality: v = Pos(Personality(p, c.Key)); break;
                case Col.TeamType: v = p.TeamType >= 0 ? p.TeamType : Null; break;
                case Col.FootLeft: v = p.FootLeft; break;
                case Col.FootRight: v = p.FootRight; break;
                case Col.Height: v = Pos(p.Height); break;
                case Col.Value: v = Pos(p.Value); break;
                case Col.AskingPrice: v = Pos(p.AskingPrice); break;
                case Col.TransferFlags:
                    v = (p.Listed ? 1 : 0) | (p.LoanListed ? 2 : 0) | (p.NotForSale ? 4 : 0) | (p.SetForRelease ? 8 : 0);
                    break;
                case Col.Position: v = p.Positions.TryGetValue(c.Key, out int pos) ? pos : Null; break;
                case Col.Attribute: v = (p.IsPlayer ? p.Attributes : p.StaffAttributes).TryGetValue(c.Key, out int a) ? a : Null; break;
                case Col.Hidden: v = p.Hidden.TryGetValue(c.Key, out int h) ? h : Null; break;
                case Col.Job: e.Texts[i] = Utf8Text(p.Job); break;
                case Col.JobId: v = Pos(p.JobId); break;
                case Col.PreferredJobs: e.Texts[i] = Utf8Text(string.Join(",", p.PreferredJobs)); break;
                case Col.JobPreferences: e.Texts[i] = Utf8Text(p.JobPreferences == null ? null : string.Join(",", p.JobPreferences)); break;
                // NationId, ClubId, OwnerClubId: given while writing.
            }
            e.Ints[i] = v;
        }
        return e;
    }

    private void Row(Stmt st, Column[] cols, Person p, long? owner)
    {
        var e = p.Encoded as Encoded ?? Encode(cols, p);
        p.Encoded = null;
        for (int i = 0; i < cols.Length; i++)
        {
            int at = i + 1;
            switch (cols[i].Kind)
            {
                case Col.NationId: st.Int(at, NationId(p.Nationality)); break;
                case Col.ClubId: st.Int(at, ClubId(p.Club, p.Division, p.ClubRep > 0 ? p.ClubRep : null)); break;
                case Col.OwnerClubId: st.Int(at, owner); break;
                case Col.Name or Col.BirthDate or Col.ContractExpires or Col.Job or Col.PreferredJobs or Col.JobPreferences:
                    st.Bytes(at, e.Texts[i]);
                    break;
                default: st.Int(at, e.Ints[i] == Null ? null : e.Ints[i]); break;
            }
        }
        st.Run();
    }

    private static int Personality(Person p, string key) => key switch
    {
        "ambition" => p.Ambition,
        "loyalty" => p.Loyalty,
        "professionalism" => p.Professionalism,
        "adaptability" => p.Adaptability,
        "pressure" => p.Pressure,
        "sportsmanship" => p.Sportsmanship,
        "temperament" => p.Temperament,
        "controversy" => p.Controversy,
        _ => 0,
    };

    private long? ClubId(string name, string division, int? reputation)
    {
        if (string.IsNullOrEmpty(name)) return null;
        // As the app's import: no division and an empty one are the same club.
        var key = (name, division ?? "");
        if (!_clubs.TryGetValue(key, out long id))
        {
            id = _clubs.Count + 1;
            _clubs[key] = id;
            _insertClub.Int(1, id);
            _insertClub.Text(2, name);
            _insertClub.Text(3, division);
            _insertClub.Int(4, reputation);
            _insertClub.Run();
            _clubsByName.TryAdd(name, id);
            if (reputation == null) _clubsWithoutReputation.Add(id);
        }
        else if (reputation != null && _clubsWithoutReputation.Remove(id))
        {
            _setClubReputation.Int(1, reputation);
            _setClubReputation.Int(2, id);
            _setClubReputation.Run();
        }
        return id;
    }

    private long? NationId(string name)
    {
        if (string.IsNullOrEmpty(name)) return null;
        if (!_nations.TryGetValue(name, out long id))
        {
            id = _nations.Count + 1;
            _nations[name] = id;
            _insertNation.Int(1, id);
            _insertNation.Text(2, name);
            _insertNation.Run();
        }
        return id;
    }

    // ---------- columns ----------

    private enum Col
    {
        Uid, Name, BirthDate, Age, NationId, FmNationId, Female, ClubId, Ca, Pa, Wage, ContractExpires,
        RepCurrent, RepWorld, InSearch, Personality, OwnerClubId, TeamType, FootLeft, FootRight, Height, Value,
        AskingPrice, TransferFlags, Position, Attribute, Hidden, Job, JobId, PreferredJobs, JobPreferences,
    }

    private readonly record struct Column(string Name, Col Kind, string Key);

    /// <summary>The table's columns in order, each with the value it holds. An unknown column is an error.</summary>
    private Column[] Columns(string table, bool isPlayer)
    {
        var cols = new List<Column>();
        using var st = Prepare($"PRAGMA table_info({table})");
        while (st.Step())
        {
            string name = st.ColumnText(1);
            cols.Add(ColumnFor(name, isPlayer) ?? throw new InvalidDataException(
                $"The scan database has a column the reader does not know ({table}.{name}): update the reader with the app."));
        }
        if (cols.Count == 0) throw new InvalidDataException($"The scan database has no {table} table.");
        return cols.ToArray();
    }

    private static Column? ColumnFor(string name, bool isPlayer)
    {
        Col? kind = name switch
        {
            "uid" => Col.Uid,
            "name" => Col.Name,
            "birth_date" => Col.BirthDate,
            "age" => Col.Age,
            "nation_id" => Col.NationId,
            "fm_nation_id" => Col.FmNationId,
            "female" => Col.Female,
            "club_id" => Col.ClubId,
            "ca" => Col.Ca,
            "pa" => Col.Pa,
            "wage" => Col.Wage,
            "contract_expires" => Col.ContractExpires,
            "rep_current" => Col.RepCurrent,
            "rep_world" => Col.RepWorld,
            "in_search" => Col.InSearch,
            "owner_club_id" when isPlayer => Col.OwnerClubId,
            "team_type" when isPlayer => Col.TeamType,
            "foot_left" when isPlayer => Col.FootLeft,
            "foot_right" when isPlayer => Col.FootRight,
            "height" when isPlayer => Col.Height,
            "value" when isPlayer => Col.Value,
            "asking_price" when isPlayer => Col.AskingPrice,
            "transfer_flags" when isPlayer => Col.TransferFlags,
            "job" when !isPlayer => Col.Job,
            "job_id" when !isPlayer => Col.JobId,
            "preferred_jobs" when !isPlayer => Col.PreferredJobs,
            "job_preferences" when !isPlayer => Col.JobPreferences,
            _ => null,
        };
        if (kind is Col k) return new Column(name, k, null);
        if (name.StartsWith("per_")) return new Column(name, Col.Personality, name[4..]);
        if (name.StartsWith("pos_") && isPlayer) return new Column(name, Col.Position, name[4..]);
        if (name.StartsWith("a_")) return new Column(name, Col.Attribute, name[2..]);
        if (name.StartsWith("h_") && isPlayer) return new Column(name, Col.Hidden, name[2..]);
        return null;
    }

    private Stmt InsertFor(string table, Column[] cols) =>
        Prepare($"INSERT OR REPLACE INTO {table} ({string.Join(", ", cols.Select(c => c.Name))}) VALUES ({string.Join(", ", cols.Select(_ => "?"))})");

    // ---------- SQLite ----------

    private void Exec(string sql)
    {
        IntPtr err;
        int rc = Native.sqlite3_exec(_db, Utf8(sql), IntPtr.Zero, IntPtr.Zero, out err);
        if (rc != Native.OK)
        {
            string msg = err == IntPtr.Zero ? ErrorText() : Marshal.PtrToStringUTF8(err);
            if (err != IntPtr.Zero) Native.sqlite3_free(err);
            throw new IOException($"Writing the scan database failed: {msg}");
        }
    }

    private Stmt Prepare(string sql)
    {
        int rc = Native.sqlite3_prepare_v2(_db, Utf8(sql), -1, out IntPtr stmt, IntPtr.Zero);
        if (rc != Native.OK) throw new IOException($"Writing the scan database failed: {ErrorText()} ({sql[..Math.Min(sql.Length, 60)]})");
        return new Stmt(this, stmt);
    }

    private string ErrorText() => _db == IntPtr.Zero ? "no database" : Marshal.PtrToStringUTF8(Native.sqlite3_errmsg(_db));

    private static byte[] Utf8(string s) => Encoding.UTF8.GetBytes(s + "\0");

    private bool _disposed;

    public void Dispose()
    {
        if (_disposed) return;
        _disposed = true;
        // Not committed (the scan failed, or was refused): stop the writing thread and keep nothing.
        if (_queue != null && !_committed)
        {
            _queue.CompleteAdding();
            try { _writing.Wait(); } catch { }
            try { Exec("ROLLBACK"); } catch { }
        }
        foreach (var st in new[] { _insertClub, _setClubReputation, _insertNation, _insertPlayer, _insertStaff }) st?.Dispose();
        if (_db != IntPtr.Zero) Native.sqlite3_close(_db);
    }

    private sealed class Stmt : IDisposable
    {
        private readonly SqliteWriter _owner;
        private IntPtr _h;
        private byte[] _buf = new byte[256];

        public Stmt(SqliteWriter owner, IntPtr h) { _owner = owner; _h = h; }

        public void Int(int at, long? v)
        {
            if (v is long n) Native.sqlite3_bind_int64(_h, at, n);
            else Native.sqlite3_bind_null(_h, at);
        }

        /// <summary>A number, or null when it is zero or negative (unknown), as the lines file writes it.</summary>
        public void Positive(int at, long v) => Int(at, v > 0 ? v : null);

        public void Text(int at, string s)
        {
            if (s == null) { Native.sqlite3_bind_null(_h, at); return; }
            int max = Encoding.UTF8.GetMaxByteCount(s.Length);
            if (max > _buf.Length) _buf = new byte[Math.Max(max, _buf.Length * 2)];
            int len = Encoding.UTF8.GetBytes(s, 0, s.Length, _buf, 0);
            fixed (byte* b = _buf) Native.sqlite3_bind_text(_h, at, b, len, Native.TRANSIENT);
        }

        /// <summary>UTF-8 text already encoded, or null.</summary>
        public void Bytes(int at, byte[] utf8)
        {
            if (utf8 == null) { Native.sqlite3_bind_null(_h, at); return; }
            fixed (byte* b = utf8) Native.sqlite3_bind_text(_h, at, b, utf8.Length, Native.TRANSIENT);
        }

        public void Run()
        {
            int rc = Native.sqlite3_step(_h);
            Native.sqlite3_reset(_h);
            if (rc != Native.DONE) throw new IOException($"Writing the scan database failed: {_owner.ErrorText()}");
        }

        public bool Step()
        {
            int rc = Native.sqlite3_step(_h);
            if (rc == Native.ROW) return true;
            if (rc != Native.DONE) throw new IOException($"Reading the scan database failed: {_owner.ErrorText()}");
            return false;
        }

        public string ColumnText(int col) => Marshal.PtrToStringUTF8(Native.sqlite3_column_text(_h, col));

        public void Dispose()
        {
            if (_h != IntPtr.Zero) Native.sqlite3_finalize(_h);
            _h = IntPtr.Zero;
        }
    }

    private static class Native
    {
        // Binding a value and resetting a statement are quick calls that never call back into .NET:
        // without the GC transition, the 65 million binds of a whole save cost a fraction.
        private const string Lib = "winsqlite3.dll";
        public const int OK = 0, ROW = 100, DONE = 101, OPEN_READWRITE = 0x2, OPEN_NOMUTEX = 0x8000;
        public static readonly IntPtr TRANSIENT = new(-1);

        [DllImport(Lib)] public static extern int sqlite3_open_v2(byte[] filename, out IntPtr db, int flags, IntPtr vfs);
        [DllImport(Lib)] public static extern int sqlite3_close(IntPtr db);
        [DllImport(Lib)] public static extern int sqlite3_exec(IntPtr db, byte[] sql, IntPtr callback, IntPtr arg, out IntPtr errmsg);
        [DllImport(Lib)] public static extern void sqlite3_free(IntPtr p);
        [DllImport(Lib)] public static extern IntPtr sqlite3_errmsg(IntPtr db);
        [DllImport(Lib)] public static extern int sqlite3_prepare_v2(IntPtr db, byte[] sql, int bytes, out IntPtr stmt, IntPtr tail);
        [DllImport(Lib), SuppressGCTransition] public static extern int sqlite3_bind_int64(IntPtr stmt, int index, long value);
        [DllImport(Lib), SuppressGCTransition] public static extern int sqlite3_bind_null(IntPtr stmt, int index);
        [DllImport(Lib), SuppressGCTransition] public static extern int sqlite3_bind_text(IntPtr stmt, int index, byte* text, int bytes, IntPtr destructor);
        [DllImport(Lib)] public static extern int sqlite3_step(IntPtr stmt);
        [DllImport(Lib), SuppressGCTransition] public static extern int sqlite3_reset(IntPtr stmt);
        [DllImport(Lib)] public static extern int sqlite3_finalize(IntPtr stmt);
        [DllImport(Lib)] public static extern IntPtr sqlite3_column_text(IntPtr stmt, int col);
    }
}
