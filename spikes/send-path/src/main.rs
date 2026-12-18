//! Send-path latency spike: one SQLite writer thread (WAL), message insert
//! plus FTS5 update per send, then fan-out to the member queues of a channel.
//!
//!   sendpath seed  <db> <messages>
//!   sendpath probe <dir> <count> [interval-ms]
//!   sendpath run   <db> <off|normal|full> <batch> <rate|flood> <count> <label>
//!
//! `run` prints one JSON line. Latency is measured from the moment the send is
//! handed to the writer until the last of the 200 members has taken the event
//! off its queue. No network is involved.
//!
//! SP_CHECKPOINT=thread turns off SQLite's automatic checkpoint on the writer
//! and runs a passive checkpoint once a second from a second connection.
#![forbid(unsafe_code)]

use std::fs::OpenOptions;
use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use rusqlite::{Connection, params};
use tokio::sync::{Semaphore, mpsc};

const USERS: i64 = 200;
const CHANNELS: i64 = 500;
const MEMBERS: usize = 200;
const MEMBER_QUEUE: usize = 256;
const FLOOD_IN_FLIGHT: usize = 64;
const WARMUP: usize = 200;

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

/// A chat-like message: 3 to 40 words, skewed short (`seed` prints the mean).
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

fn seed(path: &str, count: i64) -> rusqlite::Result<()> {
    let start = Instant::now();
    let conn = Connection::open(path)?;
    conn.execute_batch(
        "PRAGMA journal_mode=OFF; PRAGMA synchronous=OFF; PRAGMA cache_size=-262144;",
    )?;
    conn.execute_batch(SCHEMA)?;
    let vocab = vocabulary();
    let mut rng = Rng(42);
    let mut seqs = vec![0i64; CHANNELS as usize];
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
                let ch = rng.skewed(CHANNELS as usize);
                seqs[ch] += 1;
                let text = body(&mut rng, &vocab);
                body_bytes += text.len();
                ins.execute(params![
                    ch as i64 + 1,
                    seqs[ch],
                    (rng.next() % USERS as u64) as i64 + 1,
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
    eprintln!(
        "seeded {count} messages, mean body {} bytes, in {:.1} s",
        body_bytes / count.max(1) as usize,
        start.elapsed().as_secs_f64()
    );
    Ok(())
}

fn pct(sorted: &[u64], p: f64) -> u64 {
    if sorted.is_empty() {
        return 0;
    }
    let i = ((sorted.len() as f64 * p).ceil() as usize).clamp(1, sorted.len()) - 1;
    sorted[i]
}

fn summary(name: &str, mut v: Vec<u64>) -> String {
    v.sort_unstable();
    format!(
        "\"{name}_p50_us\":{},\"{name}_p90_us\":{},\"{name}_p99_us\":{},\"{name}_p999_us\":{},\"{name}_max_us\":{}",
        pct(&v, 0.50),
        pct(&v, 0.90),
        pct(&v, 0.99),
        pct(&v, 0.999),
        v.last().copied().unwrap_or(0)
    )
}

/// Raw cost of making 4 KiB durable on this filesystem: append + fdatasync.
fn probe(dir: &str, count: usize, interval_ms: u64) -> std::io::Result<()> {
    let path = format!("{dir}/fsync-probe.tmp");
    let mut f = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(&path)?;
    let block = [0x5Au8; 4096];
    let mut v = Vec::with_capacity(count);
    for _ in 0..count {
        std::thread::sleep(Duration::from_millis(interval_ms));
        let t = Instant::now();
        f.write_all(&block)?;
        f.sync_data()?;
        v.push(t.elapsed().as_micros() as u64);
    }
    drop(f);
    std::fs::remove_file(&path)?;
    println!(
        "{{\"probe\":\"write 4 KiB + fdatasync\",\"count\":{count},\"interval_ms\":{interval_ms},{}}}",
        summary("fdatasync", v)
    );
    Ok(())
}

struct Event {
    index: usize,
    sent: Instant,
    remaining: AtomicU32,
    /// Microseconds from `sent`: taken off the writer queue, commit returned.
    dequeued_us: OnceLock<u64>,
    committed_us: OnceLock<u64>,
    _body: OnceLock<Arc<str>>,
}

struct Send {
    channel: i64,
    user: i64,
    body: String,
    event: Arc<Event>,
}

struct Sample {
    index: usize,
    wait_us: u64,
    commit_us: u64,
    total_us: u64,
}

#[derive(Default)]
struct WriterStats {
    batches: AtomicU64,
    dropped: AtomicU64,
}

fn finish(event: &Arc<Event>, done: &mpsc::UnboundedSender<Sample>) {
    if event.remaining.fetch_sub(1, Ordering::AcqRel) == 1 {
        let dequeued = *event.dequeued_us.get().unwrap_or(&0);
        let committed = *event.committed_us.get().unwrap_or(&0);
        let _ = done.send(Sample {
            index: event.index,
            wait_us: dequeued,
            commit_us: committed - dequeued,
            total_us: event.sent.elapsed().as_micros() as u64,
        });
    }
}

fn writer(
    conn: Connection,
    mut rx: mpsc::UnboundedReceiver<Send>,
    members: Vec<mpsc::Sender<Arc<Event>>>,
    done: mpsc::UnboundedSender<Sample>,
    max_batch: usize,
    stats: Arc<WriterStats>,
) -> rusqlite::Result<()> {
    let mut batch: Vec<Send> = Vec::with_capacity(max_batch);
    while let Some(first) = rx.blocking_recv() {
        batch.push(first);
        while batch.len() < max_batch {
            match rx.try_recv() {
                Ok(s) => batch.push(s),
                Err(_) => break,
            }
        }
        for s in &batch {
            let _ = s
                .event
                .dequeued_us
                .set(s.event.sent.elapsed().as_micros() as u64);
        }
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
            for s in &batch {
                let next: i64 = seq.query_row(params![s.channel], |r| r.get(0))?;
                ins.execute(params![s.channel, next, s.user, 1_800_000_000i64, s.body])?;
                fts.execute(params![conn.last_insert_rowid(), s.body])?;
            }
        }
        conn.execute_batch("COMMIT")?;
        stats.batches.fetch_add(1, Ordering::Relaxed);
        // Acknowledged only now: fan out after the commit has returned.
        for s in batch.drain(..) {
            let _ = s
                .event
                .committed_us
                .set(s.event.sent.elapsed().as_micros() as u64);
            let _ = s.event._body.set(Arc::from(s.body));
            for m in &members {
                if m.try_send(s.event.clone()).is_err() {
                    stats.dropped.fetch_add(1, Ordering::Relaxed);
                    finish(&s.event, &done);
                }
            }
        }
    }
    Ok(())
}

async fn run(
    path: String,
    sync: String,
    max_batch: usize,
    load: String,
    count: usize,
    label: String,
) {
    let conn = Connection::open(&path).expect("open");
    conn.execute_batch(&format!(
        "PRAGMA journal_mode=WAL; PRAGMA synchronous={sync}; PRAGMA cache_size=-16384;"
    ))
    .expect("pragmas");
    let checkpoint = std::env::var("SP_CHECKPOINT").unwrap_or_else(|_| "auto".into());
    assert!(
        matches!(checkpoint.as_str(), "auto" | "thread"),
        "SP_CHECKPOINT must be auto or thread"
    );
    let stop = Arc::new(AtomicBool::new(false));
    let checkpointer = (checkpoint == "thread").then(|| {
        conn.execute_batch("PRAGMA wal_autocheckpoint=0;")
            .expect("autocheckpoint off");
        let (path, sync, stop) = (path.clone(), sync.clone(), stop.clone());
        std::thread::spawn(move || {
            let c = Connection::open(&path).expect("open checkpointer");
            c.execute_batch(&format!("PRAGMA synchronous={sync};"))
                .expect("pragmas");
            let mut longest = 0;
            while !stop.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_secs(1));
                let t = Instant::now();
                c.execute_batch("PRAGMA wal_checkpoint(PASSIVE);")
                    .expect("checkpoint");
                longest = longest.max(t.elapsed().as_micros() as u64);
            }
            longest
        })
    });
    let wal_before = wal_bytes(&path);

    let (done_tx, mut done_rx) = mpsc::unbounded_channel::<Sample>();
    let mut members = Vec::with_capacity(MEMBERS);
    for _ in 0..MEMBERS {
        let (tx, mut rx) = mpsc::channel::<Arc<Event>>(MEMBER_QUEUE);
        members.push(tx);
        let done = done_tx.clone();
        tokio::spawn(async move {
            while let Some(ev) = rx.recv().await {
                finish(&ev, &done);
            }
        });
    }
    let (send_tx, send_rx) = mpsc::unbounded_channel::<Send>();
    let stats = Arc::new(WriterStats::default());
    let wstats = stats.clone();
    let writer_thread =
        std::thread::spawn(move || writer(conn, send_rx, members, done_tx, max_batch, wstats));

    let total = count + WARMUP;
    let permits = Arc::new(Semaphore::new(FLOOD_IN_FLIGHT));
    let collector_permits = permits.clone();
    let flood = load == "flood";
    let collector = tokio::spawn(async move {
        let mut samples = Vec::with_capacity(total);
        while samples.len() < total {
            let Some(s) = done_rx.recv().await else { break };
            if flood {
                collector_permits.add_permits(1);
            }
            samples.push(s);
        }
        samples
    });

    let vocab = vocabulary();
    let mut rng =
        Rng(Instant::now().elapsed().as_nanos() as u64 ^ std::process::id() as u64 ^ 0xDEAD_BEEF);
    let rate: f64 = if flood {
        0.0
    } else {
        load.parse().expect("rate")
    };
    let mut measured_start = Instant::now();
    let pace_start = tokio::time::Instant::now();
    for i in 0..total {
        if i == WARMUP {
            measured_start = Instant::now();
        }
        if flood {
            permits.acquire().await.expect("semaphore").forget();
        } else {
            tokio::time::sleep_until(pace_start + Duration::from_secs_f64(i as f64 / rate)).await;
        }
        let event = Arc::new(Event {
            index: i,
            sent: Instant::now(),
            remaining: AtomicU32::new(MEMBERS as u32),
            dequeued_us: OnceLock::new(),
            committed_us: OnceLock::new(),
            _body: OnceLock::new(),
        });
        let msg = Send {
            channel: rng.skewed(CHANNELS as usize) as i64 + 1,
            user: (rng.next() % USERS as u64) as i64 + 1,
            body: body(&mut rng, &vocab),
            event,
        };
        send_tx.send(msg).expect("writer gone");
    }
    let samples = collector.await.expect("collector");
    let elapsed = measured_start.elapsed().as_secs_f64();
    drop(send_tx);
    let wal_after = wal_bytes(&path);
    stop.store(true, Ordering::Relaxed);
    let checkpoint_max_us = checkpointer.map_or(0, |t| t.join().expect("checkpointer panicked"));
    writer_thread
        .join()
        .expect("writer panicked")
        .expect("writer failed");

    let measured: Vec<&Sample> = samples.iter().filter(|s| s.index >= WARMUP).collect();
    let batches = stats.batches.load(Ordering::Relaxed);
    println!(
        "{{\"label\":\"{label}\",\"sync\":\"{sync}\",\"batch\":{max_batch},\"load\":\"{load}\",\"count\":{},\"msgs_per_s\":{:.1},\"mean_batch\":{:.2},\"dropped\":{},\"checkpoint\":\"{checkpoint}\",\"checkpoint_max_us\":{checkpoint_max_us},\"wal_before\":{wal_before},\"wal_after\":{wal_after},{},{},{}}}",
        measured.len(),
        measured.len() as f64 / elapsed,
        total as f64 / batches.max(1) as f64,
        stats.dropped.load(Ordering::Relaxed),
        summary("total", measured.iter().map(|s| s.total_us).collect()),
        summary("commit", measured.iter().map(|s| s.commit_us).collect()),
        summary("wait", measured.iter().map(|s| s.wait_us).collect()),
    );
}

fn wal_bytes(db: &str) -> u64 {
    std::fs::metadata(format!("{db}-wal"))
        .map(|m| m.len())
        .unwrap_or(0)
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let arg = |i: usize| a.get(i).cloned().unwrap_or_else(|| usage());
    match a.first().map(String::as_str) {
        Some("seed") => seed(&arg(1), arg(2).parse().expect("messages")).expect("seed"),
        Some("probe") => {
            let interval = a.get(3).map_or(0, |s| s.parse().expect("interval-ms"));
            probe(&arg(1), arg(2).parse().expect("count"), interval).expect("probe")
        }
        Some("run") => {
            let sync = arg(2);
            assert!(
                matches!(sync.as_str(), "off" | "normal" | "full"),
                "sync must be off, normal or full"
            );
            let rt = tokio::runtime::Builder::new_multi_thread()
                .enable_time()
                .build()
                .expect("runtime");
            rt.block_on(run(
                arg(1),
                sync,
                arg(3).parse().expect("batch"),
                arg(4),
                arg(5).parse().expect("count"),
                arg(6),
            ));
        }
        _ => usage(),
    }
}

fn usage() -> ! {
    eprintln!(
        "usage: sendpath seed <db> <messages> | probe <dir> <count> [interval-ms] | run <db> <off|normal|full> <batch> <rate|flood> <count> <label>"
    );
    std::process::exit(2)
}
