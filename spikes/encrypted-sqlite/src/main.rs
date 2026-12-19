//! Encrypted-SQLite spike: SQLite3 Multiple Ciphers linked through rusqlite.
//! Measures what page encryption costs on the write, history, search and
//! start-up paths, and checks how backups, rekeying and the files on disk
//! behave.
//!
//!   encsqlite seed    <db> <cipher> <messages>
//!   encsqlite write   <db> <cipher> <normal|full> <rate|flood> <count> <label>
//!   encsqlite history <db> <cipher> <uniform|recent> <count> <label>
//!   encsqlite search  <db> <cipher> <count> <label>
//!   encsqlite open    <db> <cipher> <label>
//!   encsqlite kdf     <dir> <cipher> <count>
//!   encsqlite backup  <db> <cipher> <dst> <label>
//!   encsqlite vacuum  <db> <cipher> <dst> <label>
//!   encsqlite rekey   <db> <from-cipher> <to-cipher> <label>
//!   encsqlite verify  <db> <cipher> <label>
//!   encsqlite props   <dir> <cipher>
//!
//! <cipher> is none, chacha20 or aegis. Every command prints JSON lines.
//! Everything runs on one thread; "cpu" figures are that thread's on-CPU time
//! from /proc/thread-self/schedstat, so they exclude time spent waiting for
//! the disk.
//!
//! The keys below are fixed test values. Nothing here ships.
#![forbid(unsafe_code)]

use std::fmt::Write as _;
use std::fs;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use rusqlite::backup::Backup;
use rusqlite::{Connection, OpenFlags, params};

const USERS: u64 = 200;
const CHANNELS: usize = 500;
const WARMUP: usize = 200;
const CACHE: &str = "PRAGMA cache_size=-16384;";
const KEY_A: &str = "raw:000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";
const KEY_B: &str = "raw:f0f1f2f3f4f5f6f7f8f9fafbfcfdfeff0f1e2d3c4b5a69788796a5b4c3d2e1f0";
const PASSPHRASE: &str = "correct horse battery staple, spike only";
const MARKER: &str = "PLAINTEXTMARKERQ7ZX";

type Res<T> = rusqlite::Result<T>;

/// xorshift64*; good enough for synthetic text.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
    /// Skewed pick in 0..n: low indexes are much more common.
    fn skewed(&mut self, n: usize) -> usize {
        let u = self.unit();
        ((u * u * u) * n as f64) as usize
    }
    fn range(&mut self, lo: usize, hi: usize) -> usize {
        lo + (self.next() % (hi - lo) as u64) as usize
    }
}

fn vocabulary() -> Vec<String> {
    const SYL: [&str; 24] = [
        "ka", "lo", "mi", "ne", "ru", "sa", "to", "vi", "an", "el", "is", "or", "un", "ber", "dal",
        "fen", "gor", "hin", "jus", "kem", "lor", "mun", "pas", "tir",
    ];
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    (0..20_000)
        .map(|_| {
            let n = 1 + (rng.next() % 4) as usize;
            (0..n).map(|_| SYL[(rng.next() % 24) as usize]).collect()
        })
        .collect()
}

/// A chat-like message: 3 to 40 words, skewed short (same as the send-path spike).
fn body(rng: &mut Rng, vocab: &[String]) -> String {
    let words = 3 + rng.skewed(38);
    let mut s = String::new();
    for i in 0..words {
        if i > 0 {
            s.push(' ');
        }
        s.push_str(&vocab[rng.skewed(vocab.len())]);
    }
    s
}

const SCHEMA: &str = "
CREATE TABLE channels (id INTEGER PRIMARY KEY, last_seq INTEGER NOT NULL);
CREATE TABLE messages (
  id INTEGER PRIMARY KEY,
  channel_id INTEGER NOT NULL,
  seq INTEGER NOT NULL,
  user_id INTEGER NOT NULL,
  created_at INTEGER NOT NULL,
  body TEXT NOT NULL
);
CREATE UNIQUE INDEX messages_channel_seq ON messages (channel_id, seq);
CREATE VIRTUAL TABLE messages_fts USING fts5 (body, content='messages', content_rowid='id');
";

fn cpu_ns() -> u64 {
    fs::read_to_string("/proc/thread-self/schedstat")
        .ok()
        .and_then(|s| s.split_whitespace().next()?.parse().ok())
        .unwrap_or(0)
}

fn peak_rss_kib() -> u64 {
    fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            let line = s.lines().find(|l| l.starts_with("VmHWM:"))?;
            line.split_whitespace().nth(1)?.parse().ok()
        })
        .unwrap_or(0)
}

fn size(path: &str) -> u64 {
    fs::metadata(path).map(|m| m.len()).unwrap_or(0)
}

fn esc(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out
}

/// The statements that select a cipher and give the key, or nothing for a
/// plain database.
fn key_sql(cipher: &str, key: &str) -> String {
    match cipher {
        "none" => String::new(),
        "chacha20" | "aegis" => format!("PRAGMA cipher='{cipher}'; PRAGMA key='{key}';"),
        other => panic!("unknown cipher {other}"),
    }
}

/// Which library is linked: "stock" SQLite or SQLite3 Multiple Ciphers.
/// Asked of an in-memory database, because nothing can be prepared on an
/// encrypted one before it has its key.
fn library() -> &'static str {
    static LIB: OnceLock<String> = OnceLock::new();
    LIB.get_or_init(|| {
        let conn = Connection::open_in_memory().expect("in-memory database");
        let sqlite = rusqlite::version();
        match conn.query_row("SELECT sqlite3mc_version()", [], |r| r.get::<_, String>(0)) {
            Ok(mc) => format!("{mc} (SQLite {sqlite})"),
            Err(_) => format!("stock SQLite {sqlite}"),
        }
    })
}

fn open_keyed(path: &str, cipher: &str, key: &str) -> Res<Connection> {
    let conn = Connection::open(path)?;
    if cipher != "none" {
        // Stock SQLite ignores unknown pragmas, which would silently give a
        // plain database. Refuse instead.
        assert!(
            library().starts_with("SQLite3 Multiple Ciphers"),
            "cipher {cipher} asked for, but this binary links stock SQLite"
        );
        conn.execute_batch(&key_sql(cipher, key))?;
    }
    Ok(conn)
}

fn open(path: &str, cipher: &str) -> Connection {
    open_keyed(path, cipher, KEY_A).expect("open")
}

fn pct(sorted: &[u64], p: f64) -> u64 {
    if sorted.is_empty() {
        return 0;
    }
    let i = ((sorted.len() as f64 * p).ceil() as usize).clamp(1, sorted.len()) - 1;
    sorted[i]
}

fn summary(mut v: Vec<u64>) -> String {
    v.sort_unstable();
    let mean = v.iter().sum::<u64>() / v.len().max(1) as u64;
    format!(
        "\"n\":{},\"mean_us\":{mean},\"p50_us\":{},\"p90_us\":{},\"p95_us\":{},\"p99_us\":{},\"p999_us\":{},\"max_us\":{}",
        v.len(),
        pct(&v, 0.50),
        pct(&v, 0.90),
        pct(&v, 0.95),
        pct(&v, 0.99),
        pct(&v, 0.999),
        v.last().copied().unwrap_or(0)
    )
}

fn head(cmd: &str, cipher: &str, label: &str) -> String {
    format!(
        "\"cmd\":\"{cmd}\",\"lib\":\"{}\",\"cipher\":\"{cipher}\",\"label\":\"{}\"",
        esc(library()),
        esc(label)
    )
}

fn seed(path: &str, cipher: &str, count: i64) -> Res<()> {
    let start = Instant::now();
    let cpu = cpu_ns();
    let conn = open(path, cipher);
    conn.execute_batch(
        "PRAGMA journal_mode=OFF; PRAGMA synchronous=OFF; PRAGMA cache_size=-262144;",
    )?;
    conn.execute_batch(SCHEMA)?;
    let vocab = vocabulary();
    let mut rng = Rng(42);
    let mut seqs = vec![0i64; CHANNELS];
    let mut done = 0;
    let mut body_bytes = 0;
    while done < count {
        conn.execute_batch("BEGIN")?;
        {
            let mut ins = conn.prepare_cached(
                "INSERT INTO messages (channel_id, seq, user_id, created_at, body) VALUES (?1, ?2, ?3, ?4, ?5)",
            )?;
            let mut fts =
                conn.prepare_cached("INSERT INTO messages_fts (rowid, body) VALUES (?1, ?2)")?;
            for _ in 0..10_000.min(count - done) {
                let ch = rng.skewed(CHANNELS);
                seqs[ch] += 1;
                let text = body(&mut rng, &vocab);
                body_bytes += text.len();
                ins.execute(params![
                    ch as i64 + 1,
                    seqs[ch],
                    (rng.next() % USERS) as i64 + 1,
                    1_700_000_000 + done,
                    text
                ])?;
                fts.execute(params![conn.last_insert_rowid(), text])?;
                done += 1;
            }
        }
        conn.execute_batch("COMMIT")?;
    }
    conn.execute_batch("BEGIN")?;
    for (i, s) in seqs.iter().enumerate() {
        conn.execute(
            "INSERT INTO channels (id, last_seq) VALUES (?1, ?2)",
            params![i as i64 + 1, s],
        )?;
    }
    conn.execute_batch("COMMIT; PRAGMA journal_mode=WAL;")?;
    let pages: i64 = conn.query_row("PRAGMA page_count", [], |r| r.get(0))?;
    let page_size: i64 = conn.query_row("PRAGMA page_size", [], |r| r.get(0))?;
    println!(
        "{{{},\"messages\":{count},\"mean_body_bytes\":{},\"wall_s\":{:.1},\"cpu_s\":{:.1},\"db_bytes\":{},\"pages\":{pages},\"page_size\":{page_size}}}",
        head("seed", cipher, ""),
        body_bytes / count.max(1) as usize,
        start.elapsed().as_secs_f64(),
        (cpu_ns() - cpu) as f64 / 1e9,
        size(path),
    );
    Ok(())
}

/// One send, as in the send-path spike: bump the channel counter, insert the
/// row, index its text, commit.
fn send(conn: &Connection, rng: &mut Rng, vocab: &[String]) -> Res<()> {
    let channel = rng.skewed(CHANNELS) as i64 + 1;
    let user = (rng.next() % USERS) as i64 + 1;
    let text = body(rng, vocab);
    conn.execute_batch("BEGIN IMMEDIATE")?;
    {
        let mut seq = conn.prepare_cached(
            "UPDATE channels SET last_seq = last_seq + 1 WHERE id = ?1 RETURNING last_seq",
        )?;
        let mut ins = conn.prepare_cached(
            "INSERT INTO messages (channel_id, seq, user_id, created_at, body) VALUES (?1, ?2, ?3, ?4, ?5)",
        )?;
        let mut fts =
            conn.prepare_cached("INSERT INTO messages_fts (rowid, body) VALUES (?1, ?2)")?;
        let next: i64 = seq.query_row(params![channel], |r| r.get(0))?;
        ins.execute(params![channel, next, user, 1_800_000_000i64, text])?;
        fts.execute(params![conn.last_insert_rowid(), text])?;
    }
    conn.execute_batch("COMMIT")
}

fn write(path: &str, cipher: &str, sync: &str, load: &str, count: usize, label: &str) -> Res<()> {
    let conn = open(path, cipher);
    conn.execute_batch(&format!(
        "PRAGMA journal_mode=WAL; PRAGMA synchronous={sync}; {CACHE}"
    ))?;
    let vocab = vocabulary();
    let mut rng = Rng(0xC0FFEE ^ size(path));
    let interval = match load {
        "flood" => None,
        rate => Some(Duration::from_secs_f64(
            1.0 / rate.parse::<f64>().expect("rate"),
        )),
    };
    for _ in 0..WARMUP {
        send(&conn, &mut rng, &vocab)?;
    }
    let mut lat = Vec::with_capacity(count);
    let start = Instant::now();
    let cpu = cpu_ns();
    for i in 0..count {
        if let Some(iv) = interval {
            let due = start + iv * i as u32;
            let now = Instant::now();
            if due > now {
                std::thread::sleep(due - now);
            }
        }
        let t = Instant::now();
        send(&conn, &mut rng, &vocab)?;
        lat.push(t.elapsed().as_micros() as u64);
    }
    let cpu_us = (cpu_ns() - cpu) / 1000 / count.max(1) as u64;
    let rate = count as f64 / start.elapsed().as_secs_f64();
    println!(
        "{{{},\"sync\":\"{sync}\",\"load\":\"{load}\",\"per_s\":{rate:.0},\"cpu_us\":{cpu_us},\"wal_bytes\":{},{}}}",
        head("write", cipher, label),
        size(&format!("{path}-wal")),
        summary(lat)
    );
    Ok(())
}

fn channels(conn: &Connection) -> Res<Vec<(i64, i64)>> {
    let mut stmt = conn.prepare("SELECT id, last_seq FROM channels ORDER BY id")?;
    stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect()
}

const PAGE_SQL: &str = "SELECT id, user_id, created_at, body FROM messages \
     WHERE channel_id = ?1 AND seq <= ?2 ORDER BY seq DESC LIMIT 50";

/// One page of 50 messages; returns the number of rows.
fn page(conn: &Connection, channel: i64, before: i64) -> Res<usize> {
    let mut stmt = conn.prepare_cached(PAGE_SQL)?;
    let mut rows = stmt.query(params![channel, before])?;
    let mut n = 0;
    while let Some(r) = rows.next()? {
        let _: (i64, i64, i64, String) = (r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?);
        n += 1;
    }
    Ok(n)
}

/// History pages. "uniform" asks for a page anywhere in any channel, so
/// nearly every query misses SQLite's page cache; "recent" asks for the
/// newest page of a channel, busy channels more often.
fn history(path: &str, cipher: &str, mode: &str, count: usize, label: &str) -> Res<()> {
    let conn = open(path, cipher);
    conn.execute_batch(&format!("PRAGMA query_only=ON; {CACHE}"))?;
    let chans: Vec<(i64, i64)> = channels(&conn)?
        .into_iter()
        .filter(|c| c.1 >= 50)
        .collect();
    let mut rng = Rng(7);
    let mut lat = Vec::with_capacity(count);
    let mut rows = 0;
    let start = Instant::now();
    let cpu = cpu_ns();
    for _ in 0..count {
        let (channel, before) = match mode {
            "uniform" => {
                let c = chans[rng.range(0, chans.len())];
                (c.0, rng.range(50, c.1 as usize + 1) as i64)
            }
            "recent" => chans[rng.skewed(chans.len())],
            other => panic!("unknown mode {other}"),
        };
        let t = Instant::now();
        rows += page(&conn, channel, before)?;
        lat.push(t.elapsed().as_micros() as u64);
    }
    let cpu_us = (cpu_ns() - cpu) / 1000 / count.max(1) as u64;
    println!(
        "{{{},\"mode\":\"{mode}\",\"rows\":{rows},\"wall_s\":{:.2},\"cpu_us\":{cpu_us},{}}}",
        head("history", cipher, label),
        start.elapsed().as_secs_f64(),
        summary(lat)
    );
    Ok(())
}

const NEWEST_SQL: &str = "SELECT id, body FROM messages WHERE id IN \
     (SELECT rowid FROM messages_fts WHERE messages_fts MATCH ?1 ORDER BY rowid DESC LIMIT 20)";
const RANKED_SQL: &str = "SELECT id, body FROM messages WHERE id IN \
     (SELECT rowid FROM messages_fts WHERE messages_fts MATCH ?1 ORDER BY rank LIMIT 20)";

/// Full-text queries. Words are picked by their position in the vocabulary:
/// low positions are the most frequent words.
fn search(path: &str, cipher: &str, count: usize, label: &str) -> Res<()> {
    let conn = open(path, cipher);
    conn.execute_batch(&format!("PRAGMA query_only=ON; {CACHE}"))?;
    let vocab = vocabulary();
    let kinds: [(&str, &str, (usize, usize), bool); 6] = [
        ("common word, newest 20", NEWEST_SQL, (0, 20), false),
        ("mid word, newest 20", NEWEST_SQL, (200, 2_000), false),
        ("rare word, newest 20", NEWEST_SQL, (10_000, 20_000), false),
        ("two mid words, newest 20", NEWEST_SQL, (200, 2_000), true),
        ("mid word, best 20 by rank", RANKED_SQL, (200, 2_000), false),
        ("common word, best 20 by rank", RANKED_SQL, (0, 20), false),
    ];
    for (name, sql, (lo, hi), two) in kinds {
        let mut rng = Rng(11);
        let mut stmt = conn.prepare(sql)?;
        let mut lat = Vec::with_capacity(count);
        let mut rows = 0;
        let cpu = cpu_ns();
        for _ in 0..count {
            let mut q = format!("\"{}\"", vocab[rng.range(lo, hi)]);
            if two {
                let _ = write!(q, " AND \"{}\"", vocab[rng.range(lo, hi)]);
            }
            let t = Instant::now();
            let mut r = stmt.query(params![q])?;
            while let Some(row) = r.next()? {
                let _: (i64, String) = (row.get(0)?, row.get(1)?);
                rows += 1;
            }
            lat.push(t.elapsed().as_micros() as u64);
        }
        let cpu_us = (cpu_ns() - cpu) / 1000 / count.max(1) as u64;
        println!(
            "{{{},\"kind\":\"{name}\",\"rows\":{rows},\"cpu_us\":{cpu_us},{}}}",
            head("search", cipher, label),
            summary(lat)
        );
    }
    Ok(())
}

/// Start-up: open, give the 32-byte key, read the channel list, read one
/// page. One sample per process, timed from the start of `main`.
fn open_cmd(t0: Instant, path: &str, cipher: &str, label: &str) -> Res<()> {
    let cpu = cpu_ns();
    let conn = open(path, cipher);
    conn.execute_batch(CACHE)?;
    let chans = channels(&conn)?;
    let ready = t0.elapsed().as_micros();
    let busiest = chans[0];
    let rows = page(&conn, busiest.0, busiest.1)?;
    let first_page = t0.elapsed().as_micros();
    println!(
        "{{{},\"ready_us\":{ready},\"first_page_us\":{first_page},\"cpu_us\":{},\"rows\":{rows},\"peak_rss_kib\":{}}}",
        head("open", cipher, label),
        (cpu_ns() - cpu) / 1000,
        peak_rss_kib()
    );
    Ok(())
}

/// Cost of deriving the key from a passphrase with the cipher's default
/// key-derivation function, against handing over the raw key: open a small
/// database and read one row, `count` times each.
fn kdf(dir: &str, cipher: &str, count: usize) -> Res<()> {
    for (keymode, key) in [("raw key", KEY_A), ("passphrase", PASSPHRASE)] {
        let path = format!("{dir}/kdf-{cipher}.db");
        let _ = fs::remove_file(&path);
        let conn = open_keyed(&path, cipher, key)?;
        conn.execute_batch("CREATE TABLE t (x); INSERT INTO t VALUES (1);")?;
        drop(conn);
        let rss_before = peak_rss_kib();
        let mut lat = Vec::with_capacity(count);
        for _ in 0..count {
            let t = Instant::now();
            let conn = open_keyed(&path, cipher, key)?;
            let _: i64 = conn.query_row("SELECT x FROM t", [], |r| r.get(0))?;
            lat.push(t.elapsed().as_micros() as u64);
        }
        println!(
            "{{\"cmd\":\"kdf\",\"lib\":\"{}\",\"cipher\":\"{cipher}\",\"keymode\":\"{keymode}\",\"peak_rss_kib_before\":{rss_before},\"peak_rss_kib\":{},{}}}",
            esc(library()),
            peak_rss_kib(),
            summary(lat)
        );
    }
    Ok(())
}

/// Online backup API into a new file that is given the same cipher and key.
fn backup(path: &str, cipher: &str, dst_path: &str, label: &str) -> Res<()> {
    let src = open(path, cipher);
    src.execute_batch(CACHE)?;
    let mut dst = open(dst_path, cipher);
    let t = Instant::now();
    let cpu = cpu_ns();
    Backup::new(&src, &mut dst)?.run_to_completion(4096, Duration::ZERO, None)?;
    println!(
        "{{{},\"wall_s\":{:.1},\"cpu_s\":{:.1},\"src_bytes\":{},\"dst_bytes\":{},\"peak_rss_kib\":{}}}",
        head("backup", cipher, label),
        t.elapsed().as_secs_f64(),
        (cpu_ns() - cpu) as f64 / 1e9,
        size(path),
        size(dst_path),
        peak_rss_kib()
    );
    Ok(())
}

fn vacuum(path: &str, cipher: &str, dst_path: &str, label: &str) -> Res<()> {
    let src = open(path, cipher);
    src.execute_batch(CACHE)?;
    let t = Instant::now();
    let cpu = cpu_ns();
    src.execute("VACUUM INTO ?1", params![dst_path])?;
    println!(
        "{{{},\"wall_s\":{:.1},\"cpu_s\":{:.1},\"src_bytes\":{},\"dst_bytes\":{},\"peak_rss_kib\":{}}}",
        head("vacuum", cipher, label),
        t.elapsed().as_secs_f64(),
        (cpu_ns() - cpu) as f64 / 1e9,
        size(path),
        size(dst_path),
        peak_rss_kib()
    );
    Ok(())
}

/// Changes the key in place: none -> cipher encrypts, cipher -> same cipher
/// rotates the key (A to B), cipher -> none decrypts.
fn rekey_sql(from: &str, to: &str) -> String {
    match (from, to) {
        (_, "none") => "PRAGMA rekey='';".into(),
        (f, t) if f == t => format!("PRAGMA rekey='{KEY_B}';"),
        (_, t) => format!("PRAGMA cipher='{t}'; PRAGMA rekey='{KEY_B}';"),
    }
}

fn rekey(path: &str, from: &str, to: &str, label: &str) -> Res<()> {
    let conn = open(path, from);
    conn.execute_batch(CACHE)?;
    let mode: String = conn.query_row("PRAGMA journal_mode", [], |r| r.get(0))?;
    let sql = rekey_sql(from, to);
    let t = Instant::now();
    let cpu = cpu_ns();
    let in_wal = conn.execute_batch(&sql).map_err(|e| e.to_string());
    let mut outcome = format!("\"journal_mode\":\"{mode}\",\"first_try\":\"{}\"", match &in_wal {
        Ok(()) => "ok".into(),
        Err(e) => esc(e),
    });
    if in_wal.is_err() {
        let retry = conn
            .execute_batch(&format!("PRAGMA journal_mode=DELETE; {sql} PRAGMA journal_mode=WAL;"))
            .map_err(|e| e.to_string());
        let _ = write!(outcome, ",\"after_leaving_wal\":\"{}\"", match &retry {
            Ok(()) => "ok".into(),
            Err(e) => esc(e),
        });
    }
    println!(
        "{{{},\"to\":\"{to}\",{outcome},\"wall_s\":{:.1},\"cpu_s\":{:.1},\"db_bytes\":{},\"peak_rss_kib\":{}}}",
        head("rekey", from, label),
        t.elapsed().as_secs_f64(),
        (cpu_ns() - cpu) as f64 / 1e9,
        size(path),
        peak_rss_kib()
    );
    Ok(())
}

/// Opens with the given key and reads enough to trust the file: quick_check,
/// row count, newest row, one full-text query. Returns a short description.
fn check(path: &str, cipher: &str, key: &str) -> Result<String, String> {
    let run = || -> Res<String> {
        let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
        conn.execute_batch(&key_sql(cipher, key))?;
        let quick: String = conn.query_row("PRAGMA quick_check", [], |r| r.get(0))?;
        let (n, newest): (i64, i64) =
            conn.query_row("SELECT count(*), max(id) FROM messages", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })?;
        let hits: i64 = conn.query_row(
            "SELECT count(*) FROM messages_fts WHERE messages_fts MATCH '\"ka\"'",
            [],
            |r| r.get(0),
        )?;
        Ok(format!("quick_check {quick}, {n} messages, newest id {newest}, {hits} hits"))
    };
    run().map_err(|e| e.to_string())
}

fn verify(path: &str, cipher: &str, label: &str) -> Res<()> {
    let t = Instant::now();
    let with_key = check(path, cipher, KEY_A);
    let wall = t.elapsed().as_secs_f64();
    let show = |r: Result<String, String>| match r {
        Ok(s) => format!("ok: {}", esc(&s)),
        Err(e) => format!("error: {}", esc(&e)),
    };
    println!(
        "{{\"cmd\":\"verify\",\"cipher\":\"{cipher}\",\"label\":\"{}\",\"with_key\":\"{}\",\"with_key_b\":\"{}\",\"without_key\":\"{}\",\"wall_s\":{wall:.1}}}",
        esc(label),
        show(with_key),
        show(if cipher == "none" { Err("not applicable".into()) } else { check(path, cipher, KEY_B) }),
        show(check(path, "none", "")),
    );
    Ok(())
}

fn contains(path: &str, needle: &[u8]) -> Option<bool> {
    let data = fs::read(path).ok()?;
    Some(data.windows(needle.len()).any(|w| w == needle))
}

fn prop(cipher: &str, name: &str, value: impl std::fmt::Display) {
    println!(
        "{{\"cmd\":\"prop\",\"cipher\":\"{cipher}\",\"prop\":\"{}\",\"value\":\"{}\"}}",
        esc(name),
        esc(&value.to_string())
    );
}

fn show(r: Result<String, String>) -> String {
    match r {
        Ok(s) => format!("ok: {s}"),
        Err(e) => format!("error: {e}"),
    }
}

fn found(v: Option<bool>) -> &'static str {
    match v {
        Some(true) => "found",
        Some(false) => "not found",
        None => "no such file",
    }
}

fn small_db(path: &str, cipher: &str, journal: &str) -> Res<Connection> {
    for suffix in ["", "-wal", "-shm", "-journal"] {
        let _ = fs::remove_file(format!("{path}{suffix}"));
    }
    let conn = open(path, cipher);
    conn.execute_batch(&format!("PRAGMA journal_mode={journal}; {SCHEMA}"))?;
    conn.execute_batch("BEGIN")?;
    for i in 0..2_000 {
        let text = format!("{MARKER} ka message number {i}");
        conn.execute(
            "INSERT INTO messages (channel_id, seq, user_id, created_at, body) VALUES (1, ?1, 1, 0, ?2)",
            params![i, text],
        )?;
        conn.execute(
            "INSERT INTO messages_fts (rowid, body) VALUES (?1, ?2)",
            params![conn.last_insert_rowid(), text],
        )?;
    }
    conn.execute_batch("COMMIT")?;
    Ok(conn)
}

/// Facts about the files on disk and about backup, rekey and tampering, on a
/// small database. Each fact is one JSON line.
fn props(dir: &str, cipher: &str) -> Res<()> {
    let db = format!("{dir}/props-{cipher}.db");
    let p = |name: &str, value: String| prop(cipher, name, value);

    // 1. What is readable in the files while the database is open (WAL mode).
    let conn = small_db(&db, cipher, "WAL")?;
    p("library", library().into());
    let opts: Vec<String> = conn
        .prepare("PRAGMA compile_options")?
        .query_map([], |r| r.get(0))?
        .collect::<Res<_>>()?;
    p(
        "compile option TEMP_STORE",
        opts.iter().find(|o| o.starts_with("TEMP_STORE")).cloned().unwrap_or("unset (1)".into()),
    );
    p("message text in database file", found(contains(&db, MARKER.as_bytes())).into());
    p("message text in WAL file", found(contains(&format!("{db}-wal"), MARKER.as_bytes())).into());
    p("schema text in database or WAL", {
        let a = contains(&db, b"CREATE TABLE").unwrap_or(false);
        let b = contains(&format!("{db}-wal"), b"CREATE TABLE").unwrap_or(false);
        found(Some(a || b)).into()
    });
    conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")?;
    p("message text in database file after checkpoint", found(contains(&db, MARKER.as_bytes())).into());
    let header = fs::read(&db).map(|d| d[..24].to_vec()).unwrap_or_default();
    p("file starts with 'SQLite format 3'", header.starts_with(b"SQLite format 3").to_string());
    p(
        "header bytes 16-23 (page size, reserved bytes) in clear",
        format!("{}, reserved bytes per page {}", header[16..18] == [0x10, 0x00], header[20]),
    );
    drop(conn);

    // 2. Rollback journal, mid-transaction.
    let jdb = format!("{dir}/props-{cipher}-journal.db");
    let conn = small_db(&jdb, cipher, "DELETE")?;
    conn.execute_batch("BEGIN; UPDATE messages SET user_id = 2;")?;
    conn.execute_batch("PRAGMA cache_spill=ON; PRAGMA cache_size=10; UPDATE messages SET user_id = 3;")?;
    p("message text in rollback journal", found(contains(&format!("{jdb}-journal"), MARKER.as_bytes())).into());
    conn.execute_batch("ROLLBACK")?;
    drop(conn);

    // 3. Keys.
    p("open with the right key", show(check(&db, cipher, KEY_A)));
    if cipher != "none" {
        p("open with a wrong key", show(check(&db, cipher, KEY_B)));
        p("open without a key", show(check(&db, "none", "")));
    }

    // 4. Backup API into destinations keyed differently.
    for (name, dst_cipher, dst_key) in [
        ("same key", cipher, KEY_A),
        ("other key", cipher, KEY_B),
        ("no key", "none", ""),
    ] {
        if cipher == "none" && name != "no key" {
            continue;
        }
        let dst_path = format!("{dir}/props-{cipher}-backup.db");
        let _ = fs::remove_file(&dst_path);
        let src = open(&db, cipher);
        let mut dst = open_keyed(&dst_path, dst_cipher, dst_key)?;
        let result = Backup::new(&src, &mut dst)
            .and_then(|b| b.run_to_completion(64, Duration::ZERO, None))
            .map_err(|e| e.to_string());
        drop(dst);
        p(&format!("backup API, destination given {name}"), show(result.map(|()| "copied".into())));
        p(&format!("  result opens with source key ({name})"), show(check(&dst_path, cipher, KEY_A)));
        if cipher != "none" {
            p(&format!("  result opens with other key ({name})"), show(check(&dst_path, cipher, KEY_B)));
            p(&format!("  result opens without key ({name})"), show(check(&dst_path, "none", "")));
        }
        p(&format!("  message text in result ({name})"), found(contains(&dst_path, MARKER.as_bytes())).into());
    }

    // 5. VACUUM INTO.
    let vac = format!("{dir}/props-{cipher}-vacuum.db");
    let _ = fs::remove_file(&vac);
    let src = open(&db, cipher);
    let result = src.execute("VACUUM INTO ?1", params![vac]).map_err(|e| e.to_string());
    p("VACUUM INTO", show(result.map(|_| "written".into())));
    p("  result opens with source key", show(check(&vac, cipher, KEY_A)));
    if cipher != "none" {
        p("  result opens without key", show(check(&vac, "none", "")));
    }
    p("  message text in result", found(contains(&vac, MARKER.as_bytes())).into());
    drop(src);

    // 6. Rekey in WAL mode on a copy.
    if cipher != "none" {
        let copy = format!("{dir}/props-{cipher}-rekey.db");
        fs::copy(&db, &copy).expect("copy");
        let conn = open(&copy, cipher);
        let result = conn.execute_batch(&rekey_sql(cipher, cipher)).map_err(|e| e.to_string());
        drop(conn);
        p("rekey to another key in WAL mode", show(result.map(|()| "done".into())));
        p("  opens with old key", show(check(&copy, cipher, KEY_A)));
        p("  opens with new key", show(check(&copy, cipher, KEY_B)));
    }

    // 7. Tampering: flip one bit in the middle of the file, then read it all.
    let copy = format!("{dir}/props-{cipher}-tamper.db");
    let mut data = fs::read(&db).expect("read");
    // In a plain file, aim at message text, which no structural check covers.
    let at = data
        .windows(MARKER.len())
        .rposition(|w| w == MARKER.as_bytes())
        .unwrap_or(data.len() / 2 + 100);
    data[at] ^= 0x01;
    fs::write(&copy, &data).expect("write");
    let read_all = || -> Res<String> {
        let conn = open(&copy, cipher);
        let (n, bytes): (i64, i64) = conn.query_row(
            "SELECT count(*), sum(length(body)) FROM messages",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let hits: i64 = conn.query_row(
            "SELECT count(*) FROM messages_fts WHERE messages_fts MATCH '\"ka\"'",
            [],
            |r| r.get(0),
        )?;
        let quick: String = conn.query_row("PRAGMA quick_check", [], |r| r.get(0))?;
        Ok(format!("{n} rows, {bytes} bytes, {hits} hits, quick_check {quick}"))
    };
    p(
        "one bit flipped inside a page, then everything read",
        show(read_all().map_err(|e| e.to_string())),
    );
    Ok(())
}

fn main() {
    let t0 = Instant::now();
    let args: Vec<String> = std::env::args().collect();
    let a = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
    let n = |i: usize| a(i).parse::<usize>().expect("count");
    let result = match (a(1), args.len()) {
        ("seed", 5) => seed(a(2), a(3), n(4) as i64),
        ("write", 8) => write(a(2), a(3), a(4), a(5), n(6), a(7)),
        ("history", 7) => history(a(2), a(3), a(4), n(5), a(6)),
        ("search", 6) => search(a(2), a(3), n(4), a(5)),
        ("open", 5) => open_cmd(t0, a(2), a(3), a(4)),
        ("kdf", 5) => kdf(a(2), a(3), n(4)),
        ("backup", 6) => backup(a(2), a(3), a(4), a(5)),
        ("vacuum", 6) => vacuum(a(2), a(3), a(4), a(5)),
        ("rekey", 6) => rekey(a(2), a(3), a(4), a(5)),
        ("verify", 5) => verify(a(2), a(3), a(4)),
        ("props", 4) => props(a(2), a(3)),
        _ => {
            eprintln!("usage: see the comment at the top of src/main.rs");
            std::process::exit(2);
        }
    };
    if let Err(e) = result {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}
