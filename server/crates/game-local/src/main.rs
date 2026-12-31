//! Runs the game backend on your machine, with no AWS: an in-memory game behind a websocket.
//!
//!   ws://localhost:8080/ws   the same protocol as the API Gateway websocket
//!   http://localhost:8080/   the website (`website/`), pointed at the local websocket
//!   http://localhost:8080/deathdice/   the pixel-art client (`website2/`), likewise
//!
//! Environment: PORT (8080), WEBSITE_DIR (website), WEBSITE2_DIR (website2), RIGGED_DICE_ENABLED (false), DISCONNECT_TIMEOUT (60 seconds),
//! BUG_REPORTS_DIR (.bug-reports/local): where bug reports are saved,
//! LATENCY_MS (0): a pause before each message is handled, to feel like a real network (API Gateway adds ~100ms+).

use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use axum::body::Bytes;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::IntoResponse;
use axum::routing::{get, put};
use futures_util::{SinkExt, StreamExt};
use game_core::account::TrustEveryone;
use game_core::memory::MemoryStore;
use game_core::progress::Total;
use game_core::progress::achievements::ACHIEVEMENTS;
use game_core::services::bugs::{BugReports, MAX_BYTES};
use game_core::store::{ClientNotifier, EventPublisher};
use game_core::{Config, Request, Router, Services};
use serde_json::Value;
use tokio::sync::mpsc;
use tower_http::services::ServeDir;

type Connections = Arc<Mutex<HashMap<String, mpsc::UnboundedSender<String>>>>;

/// Sends to open websockets. A closed one is skipped, like API Gateway's GoneException.
struct LocalNotifier {
    connections: Connections,
}

#[async_trait]
impl ClientNotifier for LocalNotifier {
    async fn send(&self, connection_ids: &[String], message: &Value) {
        tracing::info!("sending notifications to {}", connection_ids.join(","));
        let text = game_core::wire_json::to_string(message);
        let connections = self.connections.lock().unwrap();
        for id in connection_ids {
            if let Some(tx) = connections.get(id) {
                let _ = tx.send(text.clone());
            }
        }
    }
}

/// Stands in for EventBridge → SQS: a disconnect schedules the session timeout check.
struct LocalPublisher {
    timeouts: mpsc::UnboundedSender<String>,
}

#[async_trait]
impl EventPublisher for LocalPublisher {
    async fn publish(
        &self,
        source: &str,
        detail_type: &str,
        detail: Value,
    ) -> game_core::Result<()> {
        tracing::info!(source, detail_type, %detail, "event");
        if source == "Websocket"
            && detail_type == "Disconnected"
            && let Some(session_id) = detail["session_id"].as_str()
        {
            let _ = self.timeouts.send(session_id.to_string());
        }
        Ok(())
    }
}

/// Stands in for S3: the page uploads to this server.
struct LocalBugReports;

#[async_trait]
impl BugReports for LocalBugReports {
    async fn upload_url(&self, name: &str, _bytes: i64) -> game_core::Result<String> {
        Ok(format!("/bug-reports/{name}"))
    }
}

#[derive(Clone)]
struct AppState {
    router: Router,
    connections: Connections,
    website: PathBuf,
    bug_reports: PathBuf,
    latency: Duration,
}

fn env_or<T: std::str::FromStr>(key: &str, default: T) -> T {
    std::env::var(key)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();

    let config = Config {
        rigged_dice_enabled: std::env::var("RIGGED_DICE_ENABLED").as_deref() == Ok("true"),
        disconnect_timeout_secs: env_or("DISCONNECT_TIMEOUT", 60),
    };
    let port: u16 = env_or("PORT", 8080);
    let website = PathBuf::from(std::env::var("WEBSITE_DIR").unwrap_or_else(|_| "website".into()));
    let website2 =
        PathBuf::from(std::env::var("WEBSITE2_DIR").unwrap_or_else(|_| "website2".into()));

    let connections: Connections = Arc::default();
    let (timeouts_tx, mut timeouts_rx) = mpsc::unbounded_channel::<String>();
    let store = Arc::new(MemoryStore::new());
    store.put_total("everything", everything());
    let mut services = Services::new(
        store,
        Arc::new(LocalNotifier {
            connections: connections.clone(),
        }),
        Arc::new(LocalPublisher {
            timeouts: timeouts_tx,
        }),
        config.clone(),
    );
    // Any idToken is an account, so stats can be tried without Cognito. `everything` has every achievement.
    services.accounts = Arc::new(TrustEveryone);
    services.bugs = Arc::new(LocalBugReports);
    let router = Router::new(services);

    // The delayed SQS queue: check each disconnected session once its grace period is over.
    let timeout_router = router.clone();
    let delay = Duration::from_secs(config.disconnect_timeout_secs.max(0) as u64);
    tokio::spawn(async move {
        while let Some(session_id) = timeouts_rx.recv().await {
            let router = timeout_router.clone();
            tokio::spawn(async move {
                tokio::time::sleep(delay).await;
                if let Err(e) = router.handle(Request::session_timeout(&session_id)).await {
                    tracing::error!(%e, "session timeout failed");
                }
            });
        }
    });

    let latency = Duration::from_millis(env_or("LATENCY_MS", 0));
    let state = AppState {
        router,
        connections,
        website: website.clone(),
        bug_reports: env_or("BUG_REPORTS_DIR", PathBuf::from(".bug-reports/local")),
        latency,
    };
    let app = axum::Router::new()
        .route("/ws", get(websocket))
        .route("/js/terraform.js", get(terraform_js))
        // The same paths as on 100percentofthetimehotspaghetti.com
        .route("/deathdice/js/terraform.js", get(terraform_js))
        .route(
            "/bug-reports/{name}",
            put(save_bug_report).layer(DefaultBodyLimit::max(MAX_BYTES as usize)),
        )
        .nest_service("/deathdice", ServeDir::new(&website2))
        .fallback_service(ServeDir::new(&website))
        .with_state(state);

    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    tracing::info!(
        "game server on http://localhost:{port} (websocket ws://localhost:{port}/ws), rigged dice {}, disconnect timeout {}s, latency {}ms",
        config.rigged_dice_enabled,
        config.disconnect_timeout_secs,
        latency.as_millis()
    );
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("port in use?");
    axum::serve(listener, app).await.unwrap();
}

/// Counts enough to have earned every achievement.
fn everything() -> Total {
    let mut total = Total::default();
    for a in ACHIEVEMENTS {
        for counter in a.counters {
            let count = total.progress.counts.entry(counter.to_string());
            let count = count.or_default();
            *count = a.need.max(*count);
        }
    }
    total
}

/// The website's generated config, with the websocket pointed here instead of at API Gateway.
/// (The real file is written by terraform and never edited.)
async fn terraform_js(State(state): State<AppState>, headers: HeaderMap) -> impl IntoResponse {
    let host = headers
        .get(header::HOST)
        .and_then(|h| h.to_str().ok())
        .unwrap_or("localhost:8080");
    let local_url = format!("const gatewayUrl = \"ws://{host}/ws\"");
    let original =
        std::fs::read_to_string(state.website.join("js/terraform.js")).unwrap_or_default();
    let mut lines: Vec<String> = original
        .lines()
        .map(|l| {
            if l.trim_start().starts_with("const gatewayUrl") {
                local_url.clone()
            } else {
                l.to_string()
            }
        })
        .collect();
    if !lines.iter().any(|l| l == &local_url) {
        lines.push(local_url);
    }
    if !lines
        .iter()
        .any(|l| l.trim_start().starts_with("const clientId"))
    {
        lines.push("const clientId = \"\"".into());
    }
    (
        [(header::CONTENT_TYPE, "application/javascript")],
        lines.join("\n") + "\n",
    )
}

async fn save_bug_report(
    State(state): State<AppState>,
    Path(name): Path<String>,
    report: Bytes,
) -> StatusCode {
    let plain = |c: char| c.is_ascii_alphanumeric() || c == '-';
    if !name
        .strip_suffix(".json")
        .is_some_and(|n| n.chars().all(plain))
    {
        return StatusCode::BAD_REQUEST;
    }
    let saved = std::fs::create_dir_all(&state.bug_reports)
        .and_then(|()| std::fs::write(state.bug_reports.join(&name), &report));
    match saved {
        Ok(()) => StatusCode::OK,
        Err(e) => {
            tracing::error!(%e, "couldn't save the bug report");
            StatusCode::INTERNAL_SERVER_ERROR
        }
    }
}

async fn websocket(State(state): State<AppState>, upgrade: WebSocketUpgrade) -> impl IntoResponse {
    upgrade.on_upgrade(move |socket| serve_connection(state, socket))
}

/// One websocket: open → $connect, each text frame → its action, close → $disconnect.
async fn serve_connection(state: AppState, socket: WebSocket) {
    let connection_id = uuid::Uuid::new_v4().to_string();
    let (mut sink, mut stream) = socket.split();
    let (tx, mut rx) = mpsc::unbounded_channel::<String>();
    state
        .connections
        .lock()
        .unwrap()
        .insert(connection_id.clone(), tx);

    let writer = tokio::spawn(async move {
        while let Some(text) = rx.recv().await {
            if sink.send(Message::Text(text.into())).await.is_err() {
                break;
            }
        }
    });

    handle(&state.router, Request::connect(&connection_id)).await;
    while let Some(Ok(msg)) = stream.next().await {
        match msg {
            Message::Text(body) => {
                // Each message is handled in its own task, like separate Lambda invocations.
                let router = state.router.clone();
                let request = Request::message(&connection_id, body.as_str());
                let latency = state.latency;
                tokio::spawn(async move {
                    tokio::time::sleep(latency).await;
                    handle(&router, request).await
                });
            }
            Message::Close(_) => break,
            _ => {}
        }
    }

    state.connections.lock().unwrap().remove(&connection_id);
    writer.abort();
    handle(&state.router, Request::disconnect(&connection_id)).await;
}

async fn handle(router: &Router, request: Request) {
    match router.handle(request).await {
        Ok(status) => tracing::debug!(code = status.code()),
        Err(e) => tracing::error!(%e, "request failed"),
    }
}
