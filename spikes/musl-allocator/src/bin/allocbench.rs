//! Allocation microbenchmark for the allocator spike
//! (docs/spikes/musl-allocator.md).
//!
//! THREADS producer threads each build a small chat event, serialise it to a
//! String and hand it to the next thread in a ring, which frees it: every
//! allocation is freed on another thread, the pattern that hurts allocators
//! with a global lock. Reports events per second over DURATION seconds.
#![forbid(unsafe_code)]

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use serde::Serialize;

#[derive(Serialize)]
struct Event {
    #[serde(rename = "type")]
    kind: &'static str,
    id: u64,
    channel: u64,
    author: String,
    body: String,
    mentions: Vec<u64>,
}

fn env(key: &str, default: u64) -> u64 {
    std::env::var(key).ok().and_then(|v| v.parse().ok()).unwrap_or(default)
}

fn main() {
    let threads = env("THREADS", 1) as usize;
    let duration = Duration::from_secs(env("DURATION", 5));
    let stop = Arc::new(AtomicBool::new(false));
    let total = Arc::new(AtomicU64::new(0));
    let mut txs = Vec::new();
    let mut rxs = Vec::new();
    for _ in 0..threads {
        let (tx, rx) = std::sync::mpsc::sync_channel::<String>(1024);
        txs.push(tx);
        rxs.push(rx);
    }
    let start = Instant::now();
    let mut handles = Vec::new();
    for (i, rx) in rxs.into_iter().enumerate() {
        let tx = txs[(i + 1) % threads].clone();
        let stop = stop.clone();
        let total = total.clone();
        handles.push(std::thread::spawn(move || {
            let mut n = 0u64;
            while !stop.load(Ordering::Relaxed) {
                let len = 12 + (n as usize * 37) % 170;
                let ev = Event {
                    kind: "message",
                    id: n,
                    channel: n % 500,
                    author: format!("user{}", n % 200),
                    body: "x".repeat(len),
                    mentions: (0..(n % 4)).collect(),
                };
                let s = serde_json::to_string(&ev).expect("serialise");
                if tx.send(s).is_err() {
                    break;
                }
                // Free what the previous thread sent.
                while let Ok(s) = rx.try_recv() {
                    drop(s);
                }
                n += 1;
            }
            total.fetch_add(n, Ordering::Relaxed);
            drop(tx);
            while rx.recv_timeout(Duration::from_millis(50)).is_ok() {}
        }));
    }
    drop(txs);
    std::thread::sleep(duration);
    stop.store(true, Ordering::Relaxed);
    for h in handles {
        let _ = h.join();
    }
    let secs = start.elapsed().as_secs_f64();
    let n = total.load(Ordering::Relaxed);
    let stats = musl_allocator_spike::proc_stats();
    println!(
        "{}",
        serde_json::json!({
            "cmd": "allocbench", "allocator": musl_allocator_spike::allocator(),
            "label": std::env::var("LABEL").unwrap_or_default(),
            "threads": threads, "events": n, "events_per_s": n as f64 / secs,
            "cpu_s": stats["utime"].as_f64().unwrap_or(0.0) + stats["stime"].as_f64().unwrap_or(0.0),
            "hwm_kib": stats["hwm_kib"],
        })
    );
}
