//! Throwaway stand-in for the server (docs/spikes/dependency-audit.md).
//!
//! It touches every candidate dependency once, the way the server would, so
//! that the build pulls in the code a real server would use: the dependency
//! tree, the "used" unsafe counts and the binary size then reflect real use.
//! It is never run against a network.
#![forbid(unsafe_code)]

use axum::{
    Json, Router,
    extract::ws::{WebSocket, WebSocketUpgrade},
    response::Response,
    routing::{get, post},
};
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use utoipa::{OpenApi, ToSchema};
use webauthn_rs::prelude::{Url, WebauthnBuilder};

#[derive(Serialize, Deserialize, ToSchema)]
struct Post {
    channel: u64,
    body: String,
}

#[derive(OpenApi)]
#[openapi(components(schemas(Post)))]
struct Api;

async fn ws(upgrade: WebSocketUpgrade) -> Response {
    upgrade
        .read_buffer_size(4096)
        .max_message_size(64 * 1024)
        .on_upgrade(|mut socket: WebSocket| async move {
            while let Some(Ok(msg)) = socket.recv().await {
                if socket.send(msg).await.is_err() {
                    break;
                }
            }
        })
}

async fn send(Json(post): Json<Post>) -> Json<Post> {
    Json(post)
}

fn install_tls_provider() {
    #[cfg(feature = "tls-aws-lc")]
    let provider = Some(rustls::crypto::aws_lc_rs::default_provider());
    #[cfg(feature = "tls-graviola")]
    let provider = Some(rustls_graviola::default_provider());
    // rustls 0.23.49 marks the ring provider deprecated: no post-quantum.
    #[cfg(feature = "tls-ring")]
    #[allow(deprecated)]
    let provider = Some(rustls::crypto::ring::default_provider());
    #[cfg(not(any(feature = "tls-aws-lc", feature = "tls-graviola", feature = "tls-ring")))]
    let provider: Option<rustls::crypto::CryptoProvider> = None;
    if let Some(p) = provider {
        let _ = p.install_default();
    }
}

#[tokio::main(flavor = "multi_thread", worker_threads = 2)]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt().json().init();
    install_tls_provider();

    // Storage: open, write, back up.
    let db = rusqlite::Connection::open_in_memory()?;
    db.execute_batch("CREATE TABLE m(id INTEGER PRIMARY KEY, body TEXT); INSERT INTO m(body) VALUES('x');")?;
    let mut copy = rusqlite::Connection::open_in_memory()?;
    rusqlite::backup::Backup::new(&db, &mut copy)?.step(-1)?;

    // Session token: 256 random bits, stored as SHA-256.
    let mut token = [0u8; 32];
    getrandom::fill(&mut token)?;
    let stored = Sha256::digest(token);

    // Passkeys.
    let origin = Url::parse("https://chat.example")?;
    let webauthn = WebauthnBuilder::new("chat.example", &origin)?.rp_name("Postmatter").build()?;
    let (_challenge, _state) =
        webauthn.start_passkey_registration(Default::default(), "user", "User", None)?;

    // Outbound email over TLS (built, not sent unless asked).
    let mailer = AsyncSmtpTransport::<Tokio1Executor>::starttls_relay("smtp.example")?.build();
    let mail = Message::builder()
        .from("server@chat.example".parse()?)
        .to("user@chat.example".parse()?)
        .subject("Sign-in link")
        .body(String::from("…"))?;
    if std::env::var_os("SPIKE_SEND_MAIL").is_some() {
        mailer.send(mail).await?;
    }

    tracing::info!(spec = Api::openapi().to_json()?.len(), stored = stored.len(), "ready");

    let app = Router::new().route("/ws", get(ws)).route("/api/posts", post(send));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    if std::env::var_os("SPIKE_SERVE").is_some() {
        axum::serve(listener, app).await?;
    }
    Ok(())
}
