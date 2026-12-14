use axum::{
    extract::{Path, State},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, fs, sync::Arc};
use tokio::sync::Mutex;
use tower_http::services::ServeDir;

const SAVE_FILE: &str = "players.json";

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct PlayerSave {
    nights_beaten: Vec<u8>,          // e.g., [1, 2, 3, 4, 5, 6]
    custom_nights_beaten: Vec<String>, // e.g., ["4/20 Mode", "Ladies Night"]
}

type Db = Arc<Mutex<HashMap<String, PlayerSave>>>;

#[derive(Deserialize)]
struct CompleteNightReq {
    player: String,
    night: u8,
}

#[derive(Deserialize)]
struct CompleteCustomReq {
    player: String,
    preset: String,
}

fn load_db() -> HashMap<String, PlayerSave> {
    fs::read_to_string(SAVE_FILE)
        .ok()
        .and_then(|data| serde_json::from_str(&data).ok())
        .unwrap_or_default()
}

fn save_db(db: &HashMap<String, PlayerSave>) {
    if let Ok(json) = serde_json::to_string_pretty(db) {
        let _ = fs::write(SAVE_FILE, json);
    }
}

async fn get_player(State(db): State<Db>, Path(player): Path<String>) -> Json<PlayerSave> {
    let mut map = db.lock().await;
    let entry = map.entry(player).or_default().clone();
    save_db(&map);
    Json(entry)
}

async fn beat_night(
    State(db): State<Db>,
    Json(req): Json<CompleteNightReq>,
) -> Json<PlayerSave> {
    let mut map = db.lock().await;
    let entry = map.entry(req.player).or_default();
    if !entry.nights_beaten.contains(&req.night) {
        entry.nights_beaten.push(req.night);
        entry.nights_beaten.sort_unstable();
    }
    let result = entry.clone();
    save_db(&map);
    Json(result)
}

async fn beat_custom(
    State(db): State<Db>,
    Json(req): Json<CompleteCustomReq>,
) -> Json<PlayerSave> {
    let mut map = db.lock().await;
    let entry = map.entry(req.player).or_default();
    if !entry.custom_nights_beaten.contains(&req.preset) {
        entry.custom_nights_beaten.push(req.preset);
    }
    let result = entry.clone();
    save_db(&map);
    Json(result)
}

#[tokio::main]
async fn main() {
    let db: Db = Arc::new(Mutex::new(load_db()));

    let app = Router::new()
        .route("/api/player/{name}", get(get_player))
        .route("/api/beat-night", post(beat_night))
        .route("/api/beat-custom", post(beat_custom))
        .fallback_service(ServeDir::new("static"))
        .with_state(db);

    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000")
        .await
        .unwrap();
    println!("Running at http://127.0.0.1:3000");
    axum::serve(listener, app).await.unwrap();
}