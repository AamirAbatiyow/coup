use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Default)]
pub struct Metrics {
    pub rooms: AtomicU64,
    pub connections: AtomicU64,
    pub commands: AtomicU64,
    pub rejected: AtomicU64,
    pub ws_messages: AtomicU64,
    pub snapshots: AtomicU64,
}

impl Metrics {
    pub fn render(&self, draining: bool) -> String {
        format!(
            "# HELP coup_rooms Active rooms\n\
             # TYPE coup_rooms gauge\n\
             coup_rooms {}\n\
             # HELP coup_connections Active websocket connections\n\
             # TYPE coup_connections gauge\n\
             coup_connections {}\n\
             # HELP coup_commands_total Accepted game commands\n\
             # TYPE coup_commands_total counter\n\
             coup_commands_total {}\n\
             # HELP coup_commands_rejected_total Rejected commands\n\
             # TYPE coup_commands_rejected_total counter\n\
             coup_commands_rejected_total {}\n\
             # HELP coup_ws_messages_total Inbound websocket messages\n\
             # TYPE coup_ws_messages_total counter\n\
             coup_ws_messages_total {}\n\
             # HELP coup_snapshots_total Snapshots sent\n\
             # TYPE coup_snapshots_total counter\n\
             coup_snapshots_total {}\n\
             # HELP coup_draining 1 while SIGTERM drain is in progress\n\
             # TYPE coup_draining gauge\n\
             coup_draining {}\n",
            self.rooms.load(Ordering::Relaxed),
            self.connections.load(Ordering::Relaxed),
            self.commands.load(Ordering::Relaxed),
            self.rejected.load(Ordering::Relaxed),
            self.ws_messages.load(Ordering::Relaxed),
            self.snapshots.load(Ordering::Relaxed),
            if draining { 1 } else { 0 },
        )
    }
}
