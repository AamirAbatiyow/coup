use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Instant;

use coup_matchmaker::{
    ManualClock, Matchmaker, MatchmakerConfig, MatchmakerError, PlayerId, RoomCode,
};

const OPS: usize = 50_000;
const LOOKUP_OPS: usize = 50_000;
const THREADS: usize = 8;
const SEED_ROOMS: usize = 8_000;

#[derive(Default)]
struct Latencies {
    create: Vec<u64>,
    join: Vec<u64>,
    lookup: Vec<u64>,
    evict: Vec<u64>,
}

impl Latencies {
    fn merge(&mut self, other: Latencies) {
        self.create.extend(other.create);
        self.join.extend(other.join);
        self.lookup.extend(other.lookup);
        self.evict.extend(other.evict);
    }
}

struct Counts {
    create_ok: AtomicU64,
    join_ok: AtomicU64,
    join_expected_err: AtomicU64,
    lookup_hit: AtomicU64,
    lookup_miss: AtomicU64,
    evict_runs: AtomicU64,
    unexpected: AtomicU64,
}

impl Counts {
    fn new() -> Self {
        Self {
            create_ok: AtomicU64::new(0),
            join_ok: AtomicU64::new(0),
            join_expected_err: AtomicU64::new(0),
            lookup_hit: AtomicU64::new(0),
            lookup_miss: AtomicU64::new(0),
            evict_runs: AtomicU64::new(0),
            unexpected: AtomicU64::new(0),
        }
    }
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
    let n = samples.len();
    let sum: u128 = samples.iter().map(|v| *v as u128).sum();
    let mean = if n == 0 { 0.0 } else { sum as f64 / n as f64 };
    println!(
        "{name} n={n} mean_ns={mean:.1} p50_ns={} p95_ns={} p99_ns={} max_ns={}",
        percentile(samples, 0.50),
        percentile(samples, 0.95),
        percentile(samples, 0.99),
        samples.last().copied().unwrap_or(0)
    );
}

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

    fn snapshot(&self) -> Vec<RoomCode> {
        let n = self.len.load(Ordering::Acquire);
        (0..n).map(|i| self.pick(i)).collect()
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

fn long_lived_config() -> MatchmakerConfig {
    MatchmakerConfig {
        idle_ttl_ms: 60 * 60 * 1000,
        abandoned_ttl_ms: 60 * 60 * 1000,
        quick_match_size: 4,
        default_max_players: 6,
    }
}

#[test]
fn stress_50k_concurrent_creates_joins_lookups_evictions() {
    let clock = Arc::new(ManualClock::new(1));
    let mm = Matchmaker::with_clock(long_lived_config(), clock.clone()).expect("config");

    let codes = Arc::new(CodeTable::with_capacity(SEED_ROOMS + OPS));
    let next_player = AtomicU64::new(1);

    let seed_started = Instant::now();
    for _ in 0..SEED_ROOMS {
        let host = PlayerId(next_player.fetch_add(1, Ordering::Relaxed));
        let room = mm.create_private_room(host, 6).expect("seed create");
        codes.push(room.code);
    }
    let seed_elapsed = seed_started.elapsed();

    let next_op = AtomicUsize::new(0);
    let counts = Arc::new(Counts::new());
    let started = Instant::now();
    let mut merged = Latencies::default();

    thread::scope(|scope| {
        let mut handles = Vec::with_capacity(THREADS);
        for _ in 0..THREADS {
            let mm = mm.clone();
            let codes = Arc::clone(&codes);
            let counts = Arc::clone(&counts);
            let next_player = &next_player;
            let next_op = &next_op;
            handles.push(scope.spawn(move || {
                let mut local = Latencies::default();
                loop {
                    let i = next_op.fetch_add(1, Ordering::Relaxed);
                    if i >= OPS {
                        break;
                    }
                    match i % 10 {
                        0 | 1 => {
                            let host = PlayerId(next_player.fetch_add(1, Ordering::Relaxed));
                            let t0 = Instant::now();
                            match mm.create_private_room(host, 6) {
                                Ok(room) => {
                                    local.create.push(t0.elapsed().as_nanos() as u64);
                                    counts.create_ok.fetch_add(1, Ordering::Relaxed);
                                    codes.push(room.code);
                                }
                                Err(_) => {
                                    counts.unexpected.fetch_add(1, Ordering::Relaxed);
                                }
                            }
                        }
                        2..=4 => {
                            let code = codes.pick(i);
                            let t0 = Instant::now();
                            let found = mm.lookup(code);
                            local.lookup.push(t0.elapsed().as_nanos() as u64);
                            if found.is_some() {
                                counts.lookup_hit.fetch_add(1, Ordering::Relaxed);
                            } else {
                                counts.lookup_miss.fetch_add(1, Ordering::Relaxed);
                            }
                        }
                        5..=7 => {
                            let code = codes.pick(i);
                            let guest = PlayerId(next_player.fetch_add(1, Ordering::Relaxed));
                            let t0 = Instant::now();
                            match mm.join(code, guest) {
                                Ok(_) => {
                                    local.join.push(t0.elapsed().as_nanos() as u64);
                                    counts.join_ok.fetch_add(1, Ordering::Relaxed);
                                }
                                Err(
                                    MatchmakerError::RoomFull
                                    | MatchmakerError::RoomNotFound
                                    | MatchmakerError::RoomNotJoinable
                                    | MatchmakerError::AlreadyInRoom,
                                ) => {
                                    local.join.push(t0.elapsed().as_nanos() as u64);
                                    counts.join_expected_err.fetch_add(1, Ordering::Relaxed);
                                }
                                Err(_) => {
                                    counts.unexpected.fetch_add(1, Ordering::Relaxed);
                                }
                            }
                        }
                        _ => {
                            let t0 = Instant::now();
                            let _ = mm.evict_idle();
                            local.evict.push(t0.elapsed().as_nanos() as u64);
                            counts.evict_runs.fetch_add(1, Ordering::Relaxed);
                        }
                    }
                }
                local
            }));
        }
        for handle in handles {
            merged.merge(handle.join().expect("worker"));
        }
    });

    let elapsed = started.elapsed();
    let elapsed_s = elapsed.as_secs_f64();
    let throughput = OPS as f64 / elapsed_s;

    println!("coup-matchmaker stress");
    println!(
        "seed_rooms={SEED_ROOMS} seed_ms={:.3} seed_creates_per_sec={:.1}",
        seed_elapsed.as_secs_f64() * 1000.0,
        SEED_ROOMS as f64 / seed_elapsed.as_secs_f64()
    );
    println!(
        "ops={OPS} threads={THREADS} elapsed_ms={:.3} throughput_ops_per_sec={:.1}",
        elapsed_s * 1000.0,
        throughput
    );
    println!(
        "create_ok={} join_ok={} join_expected_err={} lookup_hit={} lookup_miss={} evict_runs={} unexpected={}",
        counts.create_ok.load(Ordering::Relaxed),
        counts.join_ok.load(Ordering::Relaxed),
        counts.join_expected_err.load(Ordering::Relaxed),
        counts.lookup_hit.load(Ordering::Relaxed),
        counts.lookup_miss.load(Ordering::Relaxed),
        counts.evict_runs.load(Ordering::Relaxed),
        counts.unexpected.load(Ordering::Relaxed)
    );
    report_kind("create", &mut merged.create);
    report_kind("join", &mut merged.join);
    report_kind("lookup", &mut merged.lookup);
    report_kind("evict", &mut merged.evict);

    assert_eq!(counts.unexpected.load(Ordering::Relaxed), 0);
    assert_eq!(
        counts.create_ok.load(Ordering::Relaxed) as usize,
        merged.create.len()
    );
    assert!(counts.lookup_hit.load(Ordering::Relaxed) > 0);
    assert_eq!(counts.lookup_miss.load(Ordering::Relaxed), 0);
    assert!(mm.room_count() >= SEED_ROOMS);

    for code in codes.snapshot() {
        let view = mm.lookup(code).expect("seeded or created room stays live");
        assert!(view.players.len() <= view.max_players as usize);
        assert_eq!(view.code.as_str().len(), 4);
    }

    let lookup_codes: Vec<RoomCode> = codes.snapshot();
    let lookup_next = AtomicUsize::new(0);
    let lookup_started = Instant::now();
    let mut lookup_samples = Vec::new();
    thread::scope(|scope| {
        let mut handles = Vec::with_capacity(THREADS);
        for _ in 0..THREADS {
            let mm = mm.clone();
            let lookup_codes = &lookup_codes;
            let lookup_next = &lookup_next;
            handles.push(scope.spawn(move || {
                let mut local = Vec::new();
                loop {
                    let i = lookup_next.fetch_add(1, Ordering::Relaxed);
                    if i >= LOOKUP_OPS {
                        break;
                    }
                    let code = lookup_codes[i % lookup_codes.len()];
                    let t0 = Instant::now();
                    let found = mm.lookup(code);
                    local.push(t0.elapsed().as_nanos() as u64);
                    assert!(found.is_some());
                }
                local
            }));
        }
        for handle in handles {
            lookup_samples.extend(handle.join().expect("lookup worker"));
        }
    });
    let lookup_elapsed = lookup_started.elapsed();
    println!(
        "lookup_burst ops={LOOKUP_OPS} threads={THREADS} elapsed_ms={:.3} throughput_ops_per_sec={:.1}",
        lookup_elapsed.as_secs_f64() * 1000.0,
        LOOKUP_OPS as f64 / lookup_elapsed.as_secs_f64()
    );
    report_kind("lookup_burst", &mut lookup_samples);

    let rooms_before_evict = mm.room_count();
    clock.advance(long_lived_config().idle_ttl_ms);
    let evict_started = Instant::now();
    thread::scope(|scope| {
        for _ in 0..THREADS {
            let mm = mm.clone();
            scope.spawn(move || {
                mm.evict_idle();
            });
        }
    });
    let evict_elapsed = evict_started.elapsed();
    println!(
        "evict_wave rooms_before={rooms_before_evict} threads={THREADS} elapsed_ms={:.3} rooms_after={}",
        evict_elapsed.as_secs_f64() * 1000.0,
        mm.room_count()
    );
    assert_eq!(mm.room_count(), 0);
    for code in lookup_codes {
        assert!(mm.lookup(code).is_none());
    }
}
