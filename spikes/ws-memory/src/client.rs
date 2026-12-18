//! Spike client and sampler: opens N WebSocket connections to the spike
//! server, walks them through fixed phases, and samples the *server's* memory
//! from /proc after each phase. Runs as its own process so that its memory is
//! never counted. Linux only (reads /proc and /sys).
//!
//! Usage: client <ws-url> <server-pid> <connections> <idle-window-secs> <label>
//!
//! Prints one JSON object per phase on stdout:
//!   baseline          server up, no connections
//!   connected         N connections open, nothing sent
//!   after_msg         each connection sent one 2 KB text and got the echo
//!   after_heartbeat   idle for the window (server pings, client pongs);
//!                     also reports server CPU ticks and loopback bytes
//!   after_disconnect  all connections closed
#![forbid(unsafe_code)]

use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use tokio::net::TcpStream;
use tokio::sync::{mpsc, watch};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

const SETTLE: Duration = Duration::from_secs(3);
const PAYLOAD_BYTES: usize = 2048;

const PHASE_SEND: u8 = 1;
const PHASE_CLOSE: u8 = 2;

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

fn read(path: &str) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("read {path}: {e}"))
}

/// Value in kB of a `Key:   123 kB` line.
fn kb_field(text: &str, key: &str) -> u64 {
    text.lines()
        .find_map(|l| l.strip_prefix(key)?.strip_prefix(':'))
        .and_then(|rest| rest.split_whitespace().next())
        .and_then(|v| v.parse().ok())
        .unwrap_or_else(|| panic!("no {key} field"))
}

/// utime + stime of the process, in clock ticks.
fn cpu_ticks(pid: u32) -> u64 {
    let stat = read(&format!("/proc/{pid}/stat"));
    let after_comm = &stat[stat.rfind(')').expect("stat format") + 2..];
    let fields: Vec<&str> = after_comm.split_whitespace().collect();
    fields[11].parse::<u64>().unwrap() + fields[12].parse::<u64>().unwrap()
}

/// Bytes seen on loopback, including TCP/IP headers and ACKs.
fn loopback_bytes() -> u64 {
    read("/sys/class/net/lo/statistics/rx_bytes")
        .trim()
        .parse()
        .unwrap()
}

fn sample(pid: u32, label: &str, n: usize, phase: &str, extra: &str) {
    let rollup = read(&format!("/proc/{pid}/smaps_rollup"));
    let status = read(&format!("/proc/{pid}/status"));
    println!(
        "{{\"label\":\"{label}\",\"n\":{n},\"phase\":\"{phase}\",\"rss_kb\":{},\"pss_kb\":{},\"anon_kb\":{},\"hwm_kb\":{},\"threads\":{}{extra}}}",
        kb_field(&rollup, "Rss"),
        kb_field(&rollup, "Pss"),
        kb_field(&rollup, "Anonymous"),
        kb_field(&status, "VmHWM"),
        status
            .lines()
            .find_map(|l| l.strip_prefix("Threads:"))
            .map(str::trim)
            .unwrap_or("0"),
    );
}

async fn connection(mut ws: Socket, mut phase: watch::Receiver<u8>, done: mpsc::Sender<()>) {
    loop {
        tokio::select! {
            incoming = ws.next() => match incoming {
                Some(Ok(Message::Text(_))) => { let _ = done.send(()).await; }
                Some(Ok(_)) => {} // pings are answered by the library
                Some(Err(_)) | None => break,
            },
            changed = phase.changed() => {
                if changed.is_err() {
                    break;
                }
                let current = *phase.borrow_and_update();
                match current {
                    PHASE_SEND => {
                        let payload = "x".repeat(PAYLOAD_BYTES);
                        ws.send(Message::text(payload)).await.expect("send");
                    }
                    PHASE_CLOSE => {
                        let _ = ws.close(None).await;
                        while let Some(Ok(_)) = ws.next().await {}
                        break;
                    }
                    _ => {}
                }
            }
        }
    }
    let _ = done.send(()).await;
}

async fn wait_for(done: &mut mpsc::Receiver<()>, n: usize, what: &str) {
    let all = async {
        for _ in 0..n {
            done.recv().await.expect("connection tasks alive");
        }
    };
    tokio::time::timeout(Duration::from_secs(120), all)
        .await
        .unwrap_or_else(|_| panic!("timed out waiting for {what}"));
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 6 {
        eprintln!("usage: client <ws-url> <server-pid> <connections> <idle-window-secs> <label>");
        std::process::exit(2);
    }
    let url = &args[1];
    let pid: u32 = args[2].parse().expect("server pid");
    let n: usize = args[3].parse().expect("connections");
    let window = Duration::from_secs(args[4].parse().expect("idle window"));
    let label = &args[5];

    tokio::time::sleep(SETTLE).await;
    sample(pid, label, n, "baseline", "");

    // Keep the client's own footprint small: it shares the container's
    // memory limit with the server.
    let config = WebSocketConfig::default()
        .read_buffer_size(4096)
        .write_buffer_size(0);
    let (phase_tx, phase_rx) = watch::channel(0u8);
    let (done_tx, mut done_rx) = mpsc::channel::<()>(1024);
    for i in 0..n {
        let (ws, _) = tokio_tungstenite::connect_async_with_config(url, Some(config), false)
            .await
            .unwrap_or_else(|e| panic!("connect #{i}: {e}"));
        tokio::spawn(connection(ws, phase_rx.clone(), done_tx.clone()));
    }
    drop(done_tx);
    tokio::time::sleep(SETTLE).await;
    sample(pid, label, n, "connected", "");

    phase_tx.send(PHASE_SEND).unwrap();
    wait_for(&mut done_rx, n, "echoes").await;
    tokio::time::sleep(SETTLE).await;
    sample(pid, label, n, "after_msg", "");

    let (cpu0, net0) = (cpu_ticks(pid), loopback_bytes());
    tokio::time::sleep(window).await;
    let (cpu1, net1) = (cpu_ticks(pid), loopback_bytes());
    let extra = format!(
        ",\"window_secs\":{},\"cpu_ticks\":{},\"lo_bytes\":{}",
        window.as_secs(),
        cpu1 - cpu0,
        net1 - net0
    );
    sample(pid, label, n, "after_heartbeat", &extra);

    phase_tx.send(PHASE_CLOSE).unwrap();
    wait_for(&mut done_rx, n, "closes").await;
    tokio::time::sleep(SETTLE).await;
    sample(pid, label, n, "after_disconnect", "");
}
