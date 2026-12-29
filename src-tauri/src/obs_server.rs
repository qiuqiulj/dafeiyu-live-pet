use crate::config::AppConfig;
use crate::events::{AssetManifest, InputPayload, ReactionPayload, ServerBroadcast};
use crate::input_hook::next_input_seq;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Redirect};
use axum::routing::{get, post};
use axum::{Json, Router};
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use std::fs;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, RwLock};
use tauri::{AppHandle, Emitter};
use tokio::sync::broadcast;
use tower_http::cors::CorsLayer;
use tower_http::services::ServeDir;

#[derive(Clone)]
pub struct ObsServerState {
    pub app: AppHandle,
    pub config: Arc<RwLock<AppConfig>>,
    pub tx: broadcast::Sender<ServerBroadcast>,
    pub obs_clients: Arc<AtomicUsize>,
    pub assets_dir: PathBuf,
    pub dist_dir: Option<PathBuf>,
    pub port: u16,
}

pub fn scan_assets(assets_dir: &PathBuf, port: u16) -> AssetManifest {
    let list_stem = |sub: &str, ext: &str| -> Vec<String> {
        let mut items = Vec::new();
        if let Ok(entries) = fs::read_dir(assets_dir.join(sub)) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_file() {
                    if let Some(e) = path.extension().and_then(|s| s.to_str()) {
                        if e.eq_ignore_ascii_case(ext) {
                            if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                                items.push(stem.to_string());
                            }
                        }
                    }
                }
            }
        }
        items.sort();
        items
    };

    let mut keymap_files = Vec::new();
    if let Ok(entries) = fs::read_dir(assets_dir.join("keymap")) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file() {
                if let Some(name) = path.file_name().and_then(|s| s.to_str()) {
                    keymap_files.push(name.to_string());
                }
            }
        }
    }
    keymap_files.sort();

    AssetManifest {
        webm: list_stem("webm", "webm"),
        memes: list_stem("memes", "png"),
        keymap_files,
        obs_url: format!("http://127.0.0.1:{}/obs", port),
        assets_base_url: format!("http://127.0.0.1:{}/assets", port),
    }
}

async fn get_config(State(state): State<ObsServerState>) -> Json<AppConfig> {
    let cfg = state.config.read().map(|g| g.clone()).unwrap_or_default();
    Json(cfg)
}

async fn get_assets(State(state): State<ObsServerState>) -> Json<AssetManifest> {
    Json(scan_assets(&state.assets_dir, state.port))
}

async fn post_event(
    State(state): State<ObsServerState>,
    Json(payload): Json<ReactionPayload>,
) -> impl IntoResponse {
    let _ = state.app.emit("fatfish-reaction", &payload);
    let _ = state.tx.send(ServerBroadcast::Reaction(payload));
    (StatusCode::OK, Json(serde_json::json!({ "ok": true })))
}

async fn post_test_input(
    State(state): State<ObsServerState>,
    Json(mut payload): Json<InputPayload>,
) -> impl IntoResponse {
    if payload.seq == 0 {
        payload.seq = next_input_seq();
    }
    let _ = state.app.emit("fatfish-input", &payload);
    let _ = state.tx.send(ServerBroadcast::Input(payload));
    (StatusCode::OK, Json(serde_json::json!({ "ok": true })))
}

#[derive(Deserialize, Default)]
struct WsQuery {
    role: Option<String>,
}

async fn obs_stage_handler(State(state): State<ObsServerState>) -> impl IntoResponse {
    if let Some(dist_dir) = &state.dist_dir {
        let index_path = dist_dir.join("index.html");
        if let Ok(html) = fs::read_to_string(index_path) {
            let inject = format!(
                "<script>window.__FATFISH_FORCE_VIEW__='obs';window.__FATFISH_API_BASE__='http://127.0.0.1:{}';</script></head>",
                state.port
            );
            let patched = html.replacen("</head>", &inject, 1);
            return Html(patched).into_response();
        }
    }
    // Dev fallback: redirect to Vite dev server with OBS view params
    let target = format!(
        "http://127.0.0.1:1420/?view=obs&api=http://127.0.0.1:{}",
        state.port
    );
    Redirect::temporary(&target).into_response()
}

async fn ws_handler(
    ws: WebSocketUpgrade,
    Query(query): Query<WsQuery>,
    State(state): State<ObsServerState>,
) -> impl IntoResponse {
    let is_obs_client = query.role.as_deref() != Some("desktop");
    ws.on_upgrade(move |socket| handle_socket(socket, state, is_obs_client))
}

async fn handle_socket(socket: WebSocket, state: ObsServerState, is_obs_client: bool) {
    let (mut sender, mut receiver) = socket.split();

    if is_obs_client {
        let count = state.obs_clients.fetch_add(1, Ordering::SeqCst) + 1;
        let _ = state.app.emit("fatfish-stats", serde_json::json!({ "obsClients": count }));
        let _ = state.tx.send(ServerBroadcast::Stats { obs_clients: count });
    }

    // Send initial config snapshot
    let initial_cfg = state.config.read().map(|g| g.clone()).unwrap_or_default();
    if let Ok(text) = serde_json::to_string(&ServerBroadcast::Config(initial_cfg)) {
        let _ = sender.send(Message::Text(text.into())).await;
    }

    let mut rx = state.tx.subscribe();
    let send_task = tokio::spawn(async move {
        while let Ok(msg) = rx.recv().await {
            if let Ok(text) = serde_json::to_string(&msg) {
                if sender.send(Message::Text(text.into())).await.is_err() {
                    break;
                }
            }
        }
    });

    // Also allow inbound JSON reactions from external WebSocket live bots
    let state_in = state.clone();
    let recv_task = tokio::spawn(async move {
        while let Some(Ok(msg)) = receiver.next().await {
            if let Message::Text(text) = msg {
                if let Ok(reaction) = serde_json::from_str::<ReactionPayload>(&text) {
                    let _ = state_in.app.emit("fatfish-reaction", &reaction);
                    let _ = state_in.tx.send(ServerBroadcast::Reaction(reaction));
                }
            }
        }
    });

    tokio::select! {
        _ = send_task => {},
        _ = recv_task => {},
    }

    if is_obs_client {
        let count = state.obs_clients.fetch_sub(1, Ordering::SeqCst).saturating_sub(1);
        let _ = state.app.emit("fatfish-stats", serde_json::json!({ "obsClients": count }));
        let _ = state.tx.send(ServerBroadcast::Stats { obs_clients: count });
    }
}

pub fn spawn_obs_server(state: ObsServerState) {
    let port = state.port;
    let assets_dir = state.assets_dir.clone();
    let dist_dir = state.dist_dir.clone();

    // Bind TCP port synchronously during startup so http://127.0.0.1:PORT is
    // guaranteed ready before the WebView requests its first animation asset.
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let std_listener = match std::net::TcpListener::bind(addr) {
        Ok(l) => {
            let _ = l.set_nonblocking(true);
            Some(l)
        }
        Err(_) => None,
    };

    tauri::async_runtime::spawn(async move {
        let mut router = Router::new()
            .route("/obs", get(obs_stage_handler))
            .route("/ws", get(ws_handler))
            .route("/api/config", get(get_config))
            .route("/api/assets", get(get_assets))
            .route("/api/event", post(post_event))
            .route("/api/input", post(post_test_input))
            .nest_service("/assets", ServeDir::new(assets_dir))
            .layer(CorsLayer::permissive())
            .with_state(state);

        if let Some(dist) = dist_dir {
            router = router.fallback_service(ServeDir::new(dist));
        }

        let listener = match std_listener.and_then(|l| tokio::net::TcpListener::from_std(l).ok()) {
            Some(l) => Ok(l),
            None => tokio::net::TcpListener::bind(addr).await,
        };
        if let Ok(listener) = listener {
            let _ = axum::serve(listener, router).await;
        }
    });
}
