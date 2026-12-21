//! Load generator for the allocator spike (docs/spikes/musl-allocator.md).
//!
//! Opens CONNS receiver connections spread over CHANNELS channels and SENDERS
//! sender connections. With RATE > 0 it posts RATE messages per second in
//! total (open loop) and reports send-to-delivered latency for every delivery
//! in the measured window. With RATE = 0 each sender keeps WINDOW posts in
//! flight (closed loop) and the result is the throughput the server sustains.
//! Server CPU time and memory come from its /stats before and after the
//! window. Prints one JSON line.
#![forbid(unsafe_code)]

use std::time::{Duration, Instant};

use futures_util::{SinkExt, StreamExt};
use musl_allocator_spike::now_ns;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio_tungstenite::{connect_async, tungstenite::Message};

fn env(key: &str, default: u64) -> u64 {
    std::env::var(key).ok().and_then(|v| v.parse().ok()).unwrap_or(default)
}

async fn stats(host: &str) -> Value {
    let mut s = tokio::net::TcpStream::connect(host).await.expect("stats connect");
    s.write_all(b"GET /stats HTTP/1.0\r\nHost: x\r\n\r\n").await.expect("write");
    let mut buf = String::new();
    s.read_to_string(&mut buf).await.expect("read");
    serde_json::from_str(buf.split("\r\n\r\n").nth(1).unwrap_or("{}")).unwrap_or(json!({}))
}

fn pct(sorted: &[u32], p: f64) -> u32 {
    if sorted.is_empty() {
        return 0;
    }
    sorted[((sorted.len() as f64 * p) as usize).min(sorted.len() - 1)]
}

const BODIES: [usize; 8] = [12, 30, 45, 60, 85, 110, 160, 180];

#[tokio::main(flavor = "multi_thread")]
async fn main() {
    let host = std::env::var("SERVER").unwrap_or_else(|_| "127.0.0.1:9000".into());
    let conns = env("CONNS", 400);
    let channels = env("CHANNELS", 8);
    let senders = env("SENDERS", 4);
    let rate = env("RATE", 200);
    let window = env("WINDOW", 16);
    let warmup = Duration::from_secs(env("WARMUP", 3));
    let duration = Duration::from_secs(env("DURATION", 20));
    let label = std::env::var("LABEL").unwrap_or_default();

    // Receivers.
    let idle0 = stats(&host).await;
    let mut ready = Vec::new();
    let (start_tx, start_rx) = tokio::sync::watch::channel((0u64, 0u64, false));
    let mut results = Vec::new();
    for i in 0..conns {
        let url = format!("ws://{host}/ws?ch={}", i % channels);
        let (ws, _) = connect_async(&url).await.expect("receiver connect");
        let mut rx = start_rx.clone();
        let (done_tx, done_rx) = tokio::sync::oneshot::channel::<(Vec<u32>, u64)>();
        results.push(done_rx);
        let (ok_tx, ok_rx) = tokio::sync::oneshot::channel::<()>();
        ready.push(ok_rx);
        tokio::spawn(async move {
            let (_sink, mut stream) = ws.split();
            let _ = ok_tx.send(());
            let mut lat = Vec::new();
            let mut got = 0u64;
            loop {
                let (from, to, stop) = *rx.borrow_and_update();
                if stop {
                    break;
                }
                let msg = tokio::select! {
                    m = stream.next() => m,
                    _ = rx.changed() => continue,
                };
                let Some(Ok(Message::Text(text))) = msg else { break };
                let now = now_ns();
                let s = text.as_str();
                let t = s
                    .find("\"t\":")
                    .and_then(|i| s[i + 4..].split(|c: char| !c.is_ascii_digit()).next())
                    .and_then(|v| v.parse::<u64>().ok())
                    .unwrap_or(0);
                if from > 0 && t >= from && t < to {
                    got += 1;
                    lat.push(((now.saturating_sub(t)) / 1000).min(u32::MAX as u64) as u32);
                }
            }
            let _ = done_tx.send((lat, got));
        });
    }
    for r in ready {
        let _ = r.await;
    }
    tokio::time::sleep(Duration::from_secs(1)).await;
    let idle = stats(&host).await;

    // Senders.
    let t0 = Instant::now();
    let from = now_ns() + warmup.as_nanos() as u64;
    let to = from + duration.as_nanos() as u64;
    start_tx.send((from, to, false)).expect("start");
    let mut handles = Vec::new();
    for s in 0..senders {
        let host = host.clone();
        handles.push(tokio::spawn(async move {
            let (ws, _) = connect_async(format!("ws://{host}/send")).await.expect("sender connect");
            let (mut sink, mut stream) = ws.split();
            let mut sent_in_window = 0u64;
            let mut acked_in_window = 0u64;
            let mut n = s * 1_000_000_000;
            let body: Vec<String> = BODIES.iter().map(|l| "x".repeat(*l)).collect();
            let post = |n: u64| {
                let t = now_ns();
                let c = n % channels;
                let b = &body[(n % BODIES.len() as u64) as usize];
                (t, format!("{{\"c\":{c},\"t\":{t},\"n\":{n},\"body\":\"{b}\"}}"))
            };
            let end = to + 1_000_000_000;
            if rate > 0 {
                let period = Duration::from_secs_f64(senders as f64 / rate as f64);
                tokio::time::sleep(period.mul_f64(s as f64 / senders as f64)).await;
                let mut tick = tokio::time::interval(period);
                tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Burst);
                let drain = tokio::spawn(async move { while let Some(Ok(_)) = stream.next().await {} });
                loop {
                    tick.tick().await;
                    let (t, text) = post(n);
                    n += 1;
                    if t >= to {
                        break;
                    }
                    if t >= from {
                        sent_in_window += 1;
                    }
                    if sink.send(Message::Text(text.into())).await.is_err() {
                        break;
                    }
                }
                tokio::time::sleep(Duration::from_secs(2)).await;
                drain.abort();
            } else {
                for _ in 0..window {
                    let (_, text) = post(n);
                    n += 1;
                    sink.send(Message::Text(text.into())).await.expect("send");
                }
                while let Some(Ok(_ack)) = stream.next().await {
                    let now = now_ns();
                    if now >= from && now < to {
                        acked_in_window += 1;
                    }
                    let (t, text) = post(n);
                    n += 1;
                    if t >= from && t < to {
                        sent_in_window += 1;
                    }
                    if sink.send(Message::Text(text.into())).await.is_err() || now >= end {
                        break;
                    }
                }
            }
            (sent_in_window, acked_in_window)
        }));
    }
    tokio::time::sleep(warmup).await;
    let before = stats(&host).await;
    tokio::time::sleep(duration).await;
    let after = stats(&host).await;
    let (mut sent, mut acked) = (0, 0);
    for h in handles {
        let (s, a) = h.await.expect("sender");
        sent += s;
        acked += a;
    }
    // Let the last deliveries arrive, then stop the receivers.
    tokio::time::sleep(Duration::from_secs(1)).await;
    let _ = start_tx.send((from, to, true));
    let mut lat = Vec::new();
    let mut got = 0;
    for r in results {
        if let Ok(Ok((l, g))) = tokio::time::timeout(Duration::from_secs(10), r).await {
            lat.extend(l);
            got += g;
        }
    }
    lat.sort_unstable();
    // Memory a few seconds after the load stopped: what the allocator kept.
    tokio::time::sleep(Duration::from_secs(3)).await;
    let settled = stats(&host).await;
    let cpu = |v: &Value| v["utime"].as_f64().unwrap_or(0.0) + v["stime"].as_f64().unwrap_or(0.0);
    let secs = duration.as_secs_f64();
    let msgs = if rate > 0 { sent } else { acked };
    let cpu_s = cpu(&after) - cpu(&before);
    println!(
        "{}",
        json!({
            "cmd": "load", "label": label, "allocator": after["allocator"],
            "rate": rate, "conns": conns, "channels": channels, "senders": senders,
            "window": window, "seconds": secs,
            "msgs": msgs, "msgs_per_s": msgs as f64 / secs,
            "deliveries_expected": sent * conns / channels, "deliveries": got,
            "dropped": after["dropped"].as_u64().unwrap_or(0) - before["dropped"].as_u64().unwrap_or(0),
            "lat_us": {"p50": pct(&lat, 0.50), "p90": pct(&lat, 0.90), "p99": pct(&lat, 0.99),
                       "p999": pct(&lat, 0.999), "max": lat.last().copied().unwrap_or(0)},
            "cpu_s": cpu_s, "cpu_util": cpu_s / secs,
            "tcp_out_segs": after["tcp_out_segs"].as_u64().unwrap_or(0) - before["tcp_out_segs"].as_u64().unwrap_or(0),
            "cpu_us_per_msg": if msgs > 0 { cpu_s * 1e6 / msgs as f64 } else { 0.0 },
            "rss_kib": {"start": idle0["rss_kib"], "idle": idle["rss_kib"], "before": before["rss_kib"],
                        "after": after["rss_kib"], "settled": settled["rss_kib"],
                        "hwm": settled["hwm_kib"]},
            "wall_s": t0.elapsed().as_secs_f64(),
        })
    );
}
