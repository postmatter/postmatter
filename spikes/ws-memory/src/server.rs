//! Spike server: one WebSocket route that holds idle connections.
//!
//! Each connection mimics the planned connection registry: a bounded outbound
//! queue registered in a shared map, plus a periodic ping. A received text or
//! binary message is echoed back through the queue.
//!
//! Configuration (environment; unset means "axum/tungstenite default"):
//!   WS_PORT            listen port on 127.0.0.1 (default 9001)
//!   WS_RUNTIME         `multi` (default) or `current`
//!   WS_PING_SECS       ping interval in seconds (default 30)
//!   WS_QUEUE           outbound queue capacity (default 32)
//!   WS_READ_BUF        read_buffer_size
//!   WS_WRITE_BUF       write_buffer_size
//!   WS_MAX_WRITE_BUF   max_write_buffer_size
//!   WS_MAX_MSG         max_message_size
//!   WS_MAX_FRAME       max_frame_size
#![forbid(unsafe_code)]

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Router;
use axum::extract::State;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::response::Response;
use axum::routing::any;
use tokio::sync::mpsc;

fn env_usize(key: &str) -> Option<usize> {
    std::env::var(key).ok().map(|v| {
        v.parse()
            .unwrap_or_else(|_| panic!("{key} must be an unsigned integer, got {v:?}"))
    })
}

#[derive(Debug)]
struct Config {
    ping: Duration,
    queue: usize,
    read_buf: Option<usize>,
    write_buf: Option<usize>,
    max_write_buf: Option<usize>,
    max_msg: Option<usize>,
    max_frame: Option<usize>,
}

#[derive(Clone)]
struct App {
    cfg: Arc<Config>,
    registry: Arc<Mutex<HashMap<u64, mpsc::Sender<Message>>>>,
    next_id: Arc<AtomicU64>,
}

async fn upgrade(State(app): State<App>, mut up: WebSocketUpgrade) -> Response {
    let cfg = &app.cfg;
    if let Some(v) = cfg.read_buf {
        up = up.read_buffer_size(v);
    }
    if let Some(v) = cfg.write_buf {
        up = up.write_buffer_size(v);
    }
    if let Some(v) = cfg.max_write_buf {
        up = up.max_write_buffer_size(v);
    }
    if let Some(v) = cfg.max_msg {
        up = up.max_message_size(v);
    }
    if let Some(v) = cfg.max_frame {
        up = up.max_frame_size(v);
    }
    up.on_upgrade(move |socket| connection(app, socket))
}

async fn connection(app: App, mut socket: WebSocket) {
    let id = app.next_id.fetch_add(1, Ordering::Relaxed);
    let (tx, mut rx) = mpsc::channel::<Message>(app.cfg.queue);
    app.registry.lock().unwrap().insert(id, tx.clone());

    let mut ping = tokio::time::interval(app.cfg.ping);
    ping.tick().await; // the first tick fires immediately

    loop {
        tokio::select! {
            incoming = socket.recv() => match incoming {
                Some(Ok(msg @ (Message::Text(_) | Message::Binary(_)))) => {
                    // A full queue drops the echo, as a slow consumer would be.
                    let _ = tx.try_send(msg);
                }
                Some(Ok(Message::Close(_))) | Some(Err(_)) | None => break,
                Some(Ok(_)) => {} // ping/pong are handled by the library
            },
            Some(out) = rx.recv() => {
                if socket.send(out).await.is_err() {
                    break;
                }
            }
            _ = ping.tick() => {
                if socket.send(Message::Ping(Default::default())).await.is_err() {
                    break;
                }
            }
        }
    }

    app.registry.lock().unwrap().remove(&id);
}

fn main() {
    let port = env_usize("WS_PORT").unwrap_or(9001);
    let runtime_kind = std::env::var("WS_RUNTIME").unwrap_or_else(|_| "multi".into());
    let cfg = Config {
        ping: Duration::from_secs(env_usize("WS_PING_SECS").unwrap_or(30) as u64),
        queue: env_usize("WS_QUEUE").unwrap_or(32),
        read_buf: env_usize("WS_READ_BUF"),
        write_buf: env_usize("WS_WRITE_BUF"),
        max_write_buf: env_usize("WS_MAX_WRITE_BUF"),
        max_msg: env_usize("WS_MAX_MSG"),
        max_frame: env_usize("WS_MAX_FRAME"),
    };
    eprintln!("server: runtime={runtime_kind} port={port} {cfg:?}");

    let runtime = match runtime_kind.as_str() {
        "multi" => tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build(),
        "current" => tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build(),
        other => panic!("WS_RUNTIME must be `multi` or `current`, got {other:?}"),
    }
    .expect("build runtime");

    runtime.block_on(async move {
        let app = App {
            cfg: Arc::new(cfg),
            registry: Arc::default(),
            next_id: Arc::default(),
        };
        let router = Router::new().route("/ws", any(upgrade)).with_state(app);
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", port as u16))
            .await
            .expect("bind");
        axum::serve(listener, router).await.expect("serve");
    });
}
