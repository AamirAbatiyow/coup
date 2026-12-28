use std::hint::black_box;
use std::time::Instant;

use coup_ci_gate::mix64;

fn percentile_sorted(sorted: &[f64], pct: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = ((sorted.len() - 1) as f64 * pct).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

fn main() {
    const WARMUP: usize = 8;
    const SAMPLES: usize = 21;
    const OPS: u32 = 20_000;

    for _ in 0..WARMUP {
        black_box(mix64(0xC0FFEE, OPS));
    }

    let mut ns_per_op = Vec::with_capacity(SAMPLES);
    for sample in 0..SAMPLES {
        let start = Instant::now();
        let mut acc = sample as u64;
        for op in 0..OPS {
            acc = mix64(black_box(acc ^ u64::from(op)), 256);
        }
        black_box(acc);
        let elapsed = start.elapsed().as_nanos() as f64;
        ns_per_op.push(elapsed / f64::from(OPS));
    }

    ns_per_op.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let median = percentile_sorted(&ns_per_op, 0.50);
    println!("BENCH name=gate_mix ns_per_op={median:.3} samples={SAMPLES} ops={OPS}");
}
