//! Rerun the 50k mixed stress workload and print throughput plus latency.
//!
//! `cargo run --release --example stress`

use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Instant;

use coup_matchmaker::{Matchmaker, MatchmakerConfig, PlayerId, RoomCode};

const OPS: usize = 50_000;
const THREADS: usize = 8;
const SEED_ROOMS: usize = 8_000;

struct CodeTable {
    slots: Vec<AtomicU32>,
    len: AtomicUsize,
}

impl CodeTable {
    fn with_capacity(cap: usize) -> Self {
        let mut slots = Vec::with_capacity(cap);
        slots.resize_with(cap, || AtomicU32::new(0));
        Self {
            slots,
            len: AtomicUsize::new(0),
        }
    }

    fn push(&self, code: RoomCode) {
        let packed = pack_code(code);
        let idx = self.len.fetch_add(1, Ordering::AcqRel);
        self.slots[idx].store(packed, Ordering::Release);
    }

    fn pick(&self, i: usize) -> RoomCode {
        let n = self.len.load(Ordering::Acquire);
        loop {
            let packed = self.slots[i % n].load(Ordering::Acquire);
            if packed != 0 {
                return unpack_code(packed);
            }
            std::hint::spin_loop();
        }
    }
}

fn pack_code(code: RoomCode) -> u32 {
    let b = code.as_str().as_bytes();
    u32::from_le_bytes([b[0], b[1], b[2], b[3]])
}

fn unpack_code(packed: u32) -> RoomCode {
    let b = packed.to_le_bytes();
    RoomCode::parse(std::str::from_utf8(&b).expect("ascii code")).expect("room code")
}

fn percentile(sorted: &[u64], pct: f64) -> u64 {
    if sorted.is_empty() {
        return 0;
    }
    let idx = ((sorted.len() as f64 - 1.0) * pct).round() as usize;
    sorted[idx]
}

fn report_kind(name: &str, samples: &mut [u64]) {
    samples.sort_unstable();
    println!(
        "{name} n={} p50_ns={} p95_ns={} p99_ns={} max_ns={}",
        samples.len(),
        percentile(samples, 0.50),
        percentile(samples, 0.95),
        percentile(samples, 0.99),
        samples.last().copied().unwrap_or(0)
    );
}

fn main() {
    let mm = Matchmaker::new(MatchmakerConfig {
        idle_ttl_ms: 60 * 60 * 1000,
        abandoned_ttl_ms: 60 * 60 * 1000,
        ..MatchmakerConfig::default()
    })
    .expect("config");

    let codes = Arc::new(CodeTable::with_capacity(SEED_ROOMS + OPS));
    let next_player = AtomicU64::new(1);
    for _ in 0..SEED_ROOMS {
        let host = PlayerId(next_player.fetch_add(1, Ordering::Relaxed));
        let room = mm.create_private_room(host, 6).expect("seed");
        codes.push(room.code);
    }

    let next_op = AtomicUsize::new(0);
    let started = Instant::now();
    let mut creates = Vec::new();
    let mut joins = Vec::new();
    let mut lookups = Vec::new();
    let mut evicts = Vec::new();

    thread::scope(|scope| {
        let mut handles = Vec::new();
        for _ in 0..THREADS {
            let mm = mm.clone();
            let codes = Arc::clone(&codes);
            let next_player = &next_player;
            let next_op = &next_op;
            handles.push(scope.spawn(move || {
                let mut c = Vec::new();
                let mut j = Vec::new();
                let mut l = Vec::new();
                let mut e = Vec::new();
                loop {
                    let i = next_op.fetch_add(1, Ordering::Relaxed);
                    if i >= OPS {
                        break;
                    }
                    match i % 10 {
                        0 | 1 => {
                            let host = PlayerId(next_player.fetch_add(1, Ordering::Relaxed));
                            let t0 = Instant::now();
                            let room = mm.create_private_room(host, 6).expect("create");
                            c.push(t0.elapsed().as_nanos() as u64);
                            codes.push(room.code);
                        }
                        2..=4 => {
                            let code = codes.pick(i);
                            let t0 = Instant::now();
                            let _ = mm.lookup(code);
                            l.push(t0.elapsed().as_nanos() as u64);
                        }
                        5..=7 => {
                            let code = codes.pick(i);
                            let guest = PlayerId(next_player.fetch_add(1, Ordering::Relaxed));
                            let t0 = Instant::now();
                            let _ = mm.join(code, guest);
                            j.push(t0.elapsed().as_nanos() as u64);
                        }
                        _ => {
                            let t0 = Instant::now();
                            let _ = mm.evict_idle();
                            e.push(t0.elapsed().as_nanos() as u64);
                        }
                    }
                }
                (c, j, l, e)
            }));
        }
        for handle in handles {
            let (c, j, l, e) = handle.join().expect("worker");
            creates.extend(c);
            joins.extend(j);
            lookups.extend(l);
            evicts.extend(e);
        }
    });

    let elapsed = started.elapsed();
    println!(
        "ops={OPS} threads={THREADS} elapsed_ms={:.3} throughput_ops_per_sec={:.1} rooms={}",
        elapsed.as_secs_f64() * 1000.0,
        OPS as f64 / elapsed.as_secs_f64(),
        mm.room_count()
    );
    report_kind("create", &mut creates);
    report_kind("join", &mut joins);
    report_kind("lookup", &mut lookups);
    report_kind("evict", &mut evicts);
}
