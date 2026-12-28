use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SeatView {
    pub id: String,
    pub name: String,
    pub bot: bool,
    pub connected: bool,
    pub host: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoomSnapshot {
    pub code: String,
    pub invite_path: String,
    pub you: String,
    pub host_id: String,
    pub started: bool,
    pub seats: Vec<SeatView>,
    pub game: Option<coup_engine::PlayerView>,
    pub log: Vec<String>,
    pub stall_ms_left: Option<u64>,
    pub winner: Option<String>,
}
