use prometheus::{
    Encoder, Histogram, HistogramOpts, IntCounter, IntCounterVec, IntGauge, Opts, Registry,
    TextEncoder,
};
use std::sync::Arc;

#[derive(Clone)]
pub struct Metrics {
    inner: Arc<Inner>,
}

struct Inner {
    registry: Registry,
    active_rooms: IntGauge,
    connected_players: IntGauge,
    games_completed: IntCounter,
    ws_latency: Histogram,
    errors: IntCounterVec,
}

impl Metrics {
    pub fn new() -> Result<Self, prometheus::Error> {
        let registry = Registry::new();
        let active_rooms = IntGauge::with_opts(Opts::new(
            "coup_active_rooms",
            "Rooms currently held in memory",
        ))?;
        let connected_players = IntGauge::with_opts(Opts::new(
            "coup_connected_players",
            "Players with an open WebSocket",
        ))?;
        let games_completed = IntCounter::with_opts(Opts::new(
            "coup_games_completed_total",
            "Games that reached a completed state",
        ))?;
        let ws_latency = Histogram::with_opts(
            HistogramOpts::new(
                "coup_ws_latency_seconds",
                "WebSocket message handling latency",
            )
            .buckets(vec![
                0.0005, 0.001, 0.0025, 0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0,
            ]),
        )?;
        let errors = IntCounterVec::new(
            Opts::new("coup_errors_total", "Server errors by kind"),
            &["kind"],
        )?;

        registry.register(Box::new(active_rooms.clone()))?;
        registry.register(Box::new(connected_players.clone()))?;
        registry.register(Box::new(games_completed.clone()))?;
        registry.register(Box::new(ws_latency.clone()))?;
        registry.register(Box::new(errors.clone()))?;

        Ok(Self {
            inner: Arc::new(Inner {
                registry,
                active_rooms,
                connected_players,
                games_completed,
                ws_latency,
                errors,
            }),
        })
    }

    pub fn set_active_rooms(&self, n: i64) {
        self.inner.active_rooms.set(n);
    }

    pub fn set_connected_players(&self, n: i64) {
        self.inner.connected_players.set(n);
    }

    pub fn inc_games_completed(&self) {
        self.inner.games_completed.inc();
    }

    pub fn observe_ws_latency(&self, seconds: f64) {
        self.inner.ws_latency.observe(seconds);
    }

    pub fn inc_error(&self, kind: &str) {
        self.inner.errors.with_label_values(&[kind]).inc();
    }

    pub fn render(&self) -> Result<String, prometheus::Error> {
        let mut buf = Vec::new();
        TextEncoder::new().encode(&self.inner.registry.gather(), &mut buf)?;
        Ok(String::from_utf8_lossy(&buf).into_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_includes_required_series() {
        let metrics = Metrics::new().unwrap();
        metrics.set_active_rooms(2);
        metrics.set_connected_players(3);
        metrics.inc_games_completed();
        metrics.observe_ws_latency(0.012);
        metrics.inc_error("ws");
        let body = metrics.render().unwrap();
        assert!(body.contains("coup_active_rooms 2"));
        assert!(body.contains("coup_connected_players 3"));
        assert!(body.contains("coup_games_completed_total 1"));
        assert!(body.contains("coup_ws_latency_seconds"));
        assert!(body.contains("coup_errors_total{kind=\"ws\"} 1"));
    }
}
