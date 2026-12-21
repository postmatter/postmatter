//! Chat-shaped server for the allocator spike (docs/spikes/musl-allocator.md).
//!
//! Receivers open `/ws?ch=N` and get every message posted to channel N.
//! Senders open `/send` and post `{"c":channel,"t":ns,"n":nonce,"body":..}`.
//! Each post is parsed, written by one SQLite writer thread (group commit, on
//! tmpfs with sync off, so the disk stays out of the measurement), serialised
//! once as an event and queued to every receiver of the channel, then acked.
//! `/stats` reports CPU time and memory from /proc/self.
#![forbid(unsafe_code)]

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use axum::{
    Json, Router,
    extract::{
        Query, State,
        ws::{Message, Utf8Bytes, WebSocket, WebSocketUpgrade},
    },
    response::Response,
    routing::get,
};
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use tokio::sync::{mpsc, oneshot};

#[derive(Deserialize)]
struct Post {
    c: usize,
    t: u64,
    n: u64,
    body: String,
}

#[derive(Serialize)]
struct Event<'a> {
    #[serde(rename = "type")]
    kind: &'static str,
    id: i64,
    channel: usize,
    t: u64,
    n: u64,
    body: &'a str,
}

type Job = (Post, oneshot::Sender<(Post, i64)>);

struct Hub {
    channels: Vec<Mutex<Vec<mpsc::Sender<Utf8Bytes>>>>,
    writer: std::sync::mpsc::SyncSender<Job>,
    dropped: AtomicU64,
    posts: AtomicU64,
}

#[derive(Deserialize)]
struct Ch {
    ch: usize,
}

fn env(key: &str, default: usize) -> usize {
    std::env::var(key).ok().and_then(|v| v.parse().ok()).unwrap_or(default)
}

fn writer(path: String, rx: std::sync::mpsc::Receiver<Job>) {
    let mut db = rusqlite::Connection::open(path).expect("open db");
    db.execute_batch(
        "PRAGMA journal_mode=WAL; PRAGMA synchronous=OFF;
         CREATE TABLE IF NOT EXISTS m(id INTEGER PRIMARY KEY, channel INT, nonce INT, body TEXT);",
    )
    .expect("schema");
    while let Ok(first) = rx.recv() {
        let mut batch = vec![first];
        while let Ok(more) = rx.try_recv() {
            batch.push(more);
        }
        let tx = db.transaction().expect("tx");
        let mut done = Vec::with_capacity(batch.len());
        {
            let mut st = tx
                .prepare_cached("INSERT INTO m(channel, nonce, body) VALUES (?1, ?2, ?3)")
                .expect("prepare");
            for (post, reply) in batch {
                st.execute((post.c as i64, post.n as i64, &post.body)).expect("insert");
                done.push((post, reply, tx.last_insert_rowid()));
            }
        }
        tx.commit().expect("commit");
        for (post, reply, id) in done {
            let _ = reply.send((post, id));
        }
    }
}

async fn receiver(State(hub): State<Arc<Hub>>, Query(q): Query<Ch>, up: WebSocketUpgrade) -> Response {
    up.read_buffer_size(4096).on_upgrade(move |socket: WebSocket| async move {
        let (tx, mut rx) = mpsc::channel::<Utf8Bytes>(env("QUEUE", 1024));
        let ch = q.ch % hub.channels.len();
        hub.channels[ch].lock().expect("lock").push(tx);
        let (mut sink, mut stream) = socket.split();
        let reader = tokio::spawn(async move { while let Some(Ok(_)) = stream.next().await {} });
        while let Some(text) = rx.recv().await {
            if sink.send(Message::Text(text)).await.is_err() {
                break;
            }
        }
        reader.abort();
    })
}

async fn sender(State(hub): State<Arc<Hub>>, up: WebSocketUpgrade) -> Response {
    up.read_buffer_size(4096).on_upgrade(move |mut socket: WebSocket| async move {
        while let Some(Ok(msg)) = socket.recv().await {
            let Message::Text(text) = msg else { continue };
            let Ok(post) = serde_json::from_str::<Post>(text.as_str()) else { continue };
            let (reply, done) = oneshot::channel();
            if hub.writer.send((post, reply)).is_err() {
                break;
            }
            let Ok((post, id)) = done.await else { break };
            let ch = post.c % hub.channels.len();
            let event = serde_json::to_string(&Event {
                kind: "message",
                id,
                channel: ch,
                t: post.t,
                n: post.n,
                body: &post.body,
            })
            .expect("serialise");
            let event = Utf8Bytes::from(event);
            {
                let subs = hub.channels[ch].lock().expect("lock");
                for s in subs.iter() {
                    if s.try_send(event.clone()).is_err() {
                        hub.dropped.fetch_add(1, Ordering::Relaxed);
                    }
                }
            }
            hub.posts.fetch_add(1, Ordering::Relaxed);
            let ack = format!("{{\"ack\":{},\"id\":{}}}", post.n, id);
            if socket.send(Message::Text(ack.into())).await.is_err() {
                break;
            }
        }
    })
}

async fn stats(State(hub): State<Arc<Hub>>) -> Json<serde_json::Value> {
    let mut v = musl_allocator_spike::proc_stats();
    v["allocator"] = musl_allocator_spike::allocator().into();
    v["dropped"] = hub.dropped.load(Ordering::Relaxed).into();
    v["posts"] = hub.posts.load(Ordering::Relaxed).into();
    v["receivers"] = hub.channels.iter().map(|c| c.lock().expect("lock").len()).sum::<usize>().into();
    Json(v)
}

fn main() {
    let workers = env("WORKERS", 1);
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(workers)
        .enable_all()
        .build()
        .expect("runtime");
    let (wtx, wrx) = std::sync::mpsc::sync_channel(4096);
    let path = std::env::var("DB").unwrap_or_else(|_| "/tmp/spike.db".into());
    std::thread::spawn(move || writer(path, wrx));
    let hub = Arc::new(Hub {
        channels: (0..env("CHANNELS", 8)).map(|_| Mutex::new(Vec::new())).collect(),
        writer: wtx,
        dropped: AtomicU64::new(0),
        posts: AtomicU64::new(0),
    });
    rt.block_on(async move {
        let app = Router::new()
            .route("/ws", get(receiver))
            .route("/send", get(sender))
            .route("/stats", get(stats))
            .with_state(hub);
        let addr = format!("0.0.0.0:{}", env("PORT", 9000));
        let listener = tokio::net::TcpListener::bind(&addr).await.expect("bind");
        eprintln!("ready {addr} allocator={} workers={workers}", musl_allocator_spike::allocator());
        axum::serve(listener, app).await.expect("serve");
    });
}
