use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FaultMetrics {
    pub frames_seen: u64,
    pub frames_forwarded: u64,
    pub frames_dropped: u64,
    pub frames_duplicated: u64,
    pub frames_delayed: u64,
    pub delay_ms_min: u64,
    pub delay_ms_max: u64,
    pub delay_ms_sum: u64,
    pub disconnects: u64,
    pub burst_reconnect_closes: u64,
    pub connections_accepted: u64,
}

impl FaultMetrics {
    pub fn record_delay(&mut self, ms: u64) {
        self.frames_delayed += 1;
        self.delay_ms_sum += ms;
        if self.delay_ms_min == 0 || ms < self.delay_ms_min {
            self.delay_ms_min = ms;
        }
        if ms > self.delay_ms_max {
            self.delay_ms_max = ms;
        }
    }

    pub fn delay_ms_avg(&self) -> f64 {
        if self.frames_delayed == 0 {
            0.0
        } else {
            self.delay_ms_sum as f64 / self.frames_delayed as f64
        }
    }

    pub fn merge(&mut self, other: &FaultMetrics) {
        self.frames_seen += other.frames_seen;
        self.frames_forwarded += other.frames_forwarded;
        self.frames_dropped += other.frames_dropped;
        self.frames_duplicated += other.frames_duplicated;
        self.frames_delayed += other.frames_delayed;
        self.delay_ms_sum += other.delay_ms_sum;
        if other.frames_delayed > 0 {
            if self.delay_ms_min == 0 || other.delay_ms_min < self.delay_ms_min {
                self.delay_ms_min = other.delay_ms_min;
            }
            if other.delay_ms_max > self.delay_ms_max {
                self.delay_ms_max = other.delay_ms_max;
            }
        }
        self.disconnects += other.disconnects;
        self.burst_reconnect_closes += other.burst_reconnect_closes;
        self.connections_accepted += other.connections_accepted;
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameResult {
    pub players: u8,
    pub seed: u64,
    pub completed: bool,
    pub winner: Option<u8>,
    pub deadlocked: bool,
    pub corrupted: bool,
    pub corruption_reasons: Vec<String>,
    pub duration_ms: u64,
    pub turns_or_seq: u64,
    pub reconnects: u64,
    pub commands_sent: u64,
    pub faults: FaultMetrics,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CampaignMetrics {
    pub seed: u64,
    pub games_started: u32,
    pub games_completed: u32,
    pub games_deadlocked: u32,
    pub games_corrupted: u32,
    pub completion_rate: f64,
    pub player_counts: Vec<u8>,
    pub duration_ms: u64,
    pub faults: FaultMetrics,
    pub delay_ms_avg: f64,
    pub games: Vec<GameResult>,
}

impl CampaignMetrics {
    pub fn from_games(seed: u64, duration_ms: u64, games: Vec<GameResult>) -> Self {
        let mut faults = FaultMetrics::default();
        let mut completed = 0;
        let mut deadlocked = 0;
        let mut corrupted = 0;
        let mut player_counts = Vec::new();
        for g in &games {
            faults.merge(&g.faults);
            if g.completed {
                completed += 1;
            }
            if g.deadlocked {
                deadlocked += 1;
            }
            if g.corrupted {
                corrupted += 1;
            }
            if !player_counts.contains(&g.players) {
                player_counts.push(g.players);
            }
        }
        player_counts.sort_unstable();
        let started = games.len() as u32;
        let delay_ms_avg = faults.delay_ms_avg();
        Self {
            seed,
            games_started: started,
            games_completed: completed,
            games_deadlocked: deadlocked,
            games_corrupted: corrupted,
            completion_rate: if started == 0 {
                0.0
            } else {
                completed as f64 / started as f64
            },
            player_counts,
            duration_ms,
            faults,
            delay_ms_avg,
            games,
        }
    }

    pub fn passed(&self) -> bool {
        self.games_started > 0
            && self.games_completed == self.games_started
            && self.games_deadlocked == 0
            && self.games_corrupted == 0
            && self.completion_rate == 1.0
    }

    pub fn render(&self) -> String {
        let mut out = String::new();
        out.push_str("=== coup-chaos campaign metrics ===\n");
        out.push_str(&format!("seed: {}\n", self.seed));
        out.push_str(&format!("games_started: {}\n", self.games_started));
        out.push_str(&format!("games_completed: {}\n", self.games_completed));
        out.push_str(&format!("games_deadlocked: {}\n", self.games_deadlocked));
        out.push_str(&format!("games_corrupted: {}\n", self.games_corrupted));
        out.push_str(&format!("completion_rate: {:.3}\n", self.completion_rate));
        out.push_str(&format!("player_counts: {:?}\n", self.player_counts));
        out.push_str(&format!("duration_ms: {}\n", self.duration_ms));
        out.push_str(&format!("frames_seen: {}\n", self.faults.frames_seen));
        out.push_str(&format!(
            "frames_forwarded: {}\n",
            self.faults.frames_forwarded
        ));
        out.push_str(&format!("frames_dropped: {}\n", self.faults.frames_dropped));
        out.push_str(&format!(
            "frames_duplicated: {}\n",
            self.faults.frames_duplicated
        ));
        out.push_str(&format!("frames_delayed: {}\n", self.faults.frames_delayed));
        out.push_str(&format!("delay_ms_min: {}\n", self.faults.delay_ms_min));
        out.push_str(&format!("delay_ms_max: {}\n", self.faults.delay_ms_max));
        out.push_str(&format!("delay_ms_avg: {:.2}\n", self.delay_ms_avg));
        out.push_str(&format!("disconnects: {}\n", self.faults.disconnects));
        out.push_str(&format!(
            "burst_reconnect_closes: {}\n",
            self.faults.burst_reconnect_closes
        ));
        out.push_str(&format!(
            "connections_accepted: {}\n",
            self.faults.connections_accepted
        ));
        out.push_str(&format!(
            "verdict: {}\n",
            if self.passed() { "PASS" } else { "FAIL" }
        ));
        for g in &self.games {
            out.push_str(&format!(
                "game players={} seed={} completed={} winner={:?} deadlocked={} corrupted={} duration_ms={} seq={} reconnects={} drops={} dups={} delays={} disconnects={}\n",
                g.players,
                g.seed,
                g.completed,
                g.winner,
                g.deadlocked,
                g.corrupted,
                g.duration_ms,
                g.turns_or_seq,
                g.reconnects,
                g.faults.frames_dropped,
                g.faults.frames_duplicated,
                g.faults.frames_delayed,
                g.faults.disconnects
            ));
            if !g.corruption_reasons.is_empty() {
                out.push_str(&format!("  corruption: {:?}\n", g.corruption_reasons));
            }
        }
        out
    }
}
