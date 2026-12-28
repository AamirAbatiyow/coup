use hdrhistogram::Histogram;
use serde::Serialize;

#[derive(Clone, Debug, Default, Serialize)]
pub struct LatencyReport {
    pub samples: u64,
    pub min_us: u64,
    pub p50_us: u64,
    pub p95_us: u64,
    pub p99_us: u64,
    pub max_us: u64,
    pub mean_us: f64,
}

pub struct Latencies {
    hist: Histogram<u64>,
}

impl Latencies {
    pub fn new() -> Self {
        Self {
            hist: Histogram::new_with_bounds(1, 60_000_000, 3).expect("histogram"),
        }
    }

    pub fn record_us(&mut self, us: u64) {
        let _ = self.hist.record(us.max(1));
    }

    pub fn merge(&mut self, other: &Latencies) {
        self.hist.add(&other.hist).ok();
    }

    pub fn report(&self) -> LatencyReport {
        if self.hist.is_empty() {
            return LatencyReport::default();
        }
        LatencyReport {
            samples: self.hist.len(),
            min_us: self.hist.min(),
            p50_us: self.hist.value_at_quantile(0.50),
            p95_us: self.hist.value_at_quantile(0.95),
            p99_us: self.hist.value_at_quantile(0.99),
            max_us: self.hist.max(),
            mean_us: self.hist.mean(),
        }
    }
}

pub fn merge_reports(parts: Vec<Latencies>) -> LatencyReport {
    let mut all = Latencies::new();
    for p in parts {
        all.merge(&p);
    }
    all.report()
}
