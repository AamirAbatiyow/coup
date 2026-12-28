//! Exhaustive BFS/DFS explorer with canonical hashing.

use crate::check::{canonical_key, check_state, CheckFailure};
use crate::engine::successors;
use crate::model::Game;
use std::collections::{HashSet, VecDeque};
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchOrder {
    Bfs,
    Dfs,
}

#[derive(Clone, Debug)]
pub struct ExploreConfig {
    pub order: SearchOrder,
    pub max_states: Option<usize>,
    pub max_coins: Option<u8>,
    pub label: String,
}

impl ExploreConfig {
    pub fn exhaustive(label: impl Into<String>) -> Self {
        Self {
            order: SearchOrder::Bfs,
            max_states: None,
            max_coins: None,
            label: label.into(),
        }
    }

    pub fn bounded(label: impl Into<String>, max_states: usize, max_coins: Option<u8>) -> Self {
        Self {
            order: SearchOrder::Bfs,
            max_states: Some(max_states),
            max_coins,
            label: label.into(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct ExploreReport {
    pub label: String,
    pub unique_states: usize,
    pub transitions: usize,
    pub runtime_ms: u128,
    pub terminal_states: usize,
    pub max_depth: usize,
    pub failures: Vec<CheckFailure>,
    pub truncated: bool,
}

impl ExploreReport {
    pub fn ok(&self) -> bool {
        self.failures.is_empty()
    }

    pub fn summary_line(&self) -> String {
        format!(
            "COUP_VERIFY label={} unique_states={} transitions={} runtime_ms={} terminals={} max_depth={} truncated={} failures={}",
            self.label,
            self.unique_states,
            self.transitions,
            self.runtime_ms,
            self.terminal_states,
            self.max_depth,
            self.truncated,
            self.failures.len()
        )
    }
}

pub fn explore_bfs(starts: &[Game], config: ExploreConfig) -> ExploreReport {
    let mut config = config;
    config.order = SearchOrder::Bfs;
    explore(starts, config)
}

pub fn explore_dfs(starts: &[Game], config: ExploreConfig) -> ExploreReport {
    let mut config = config;
    config.order = SearchOrder::Dfs;
    explore(starts, config)
}

pub fn explore(starts: &[Game], config: ExploreConfig) -> ExploreReport {
    let started = Instant::now();
    let mut seen: HashSet<Vec<u8>> = HashSet::new();
    let mut bfs: VecDeque<(Game, usize)> = VecDeque::new();
    let mut dfs: Vec<(Game, usize)> = Vec::new();
    let mut transitions = 0usize;
    let mut terminals = 0usize;
    let mut max_depth = 0usize;
    let mut failures = Vec::new();
    let mut truncated = false;

    for start in starts {
        let key = canonical_key(start);
        if seen.insert(key) {
            match config.order {
                SearchOrder::Bfs => bfs.push_back((*start, 0)),
                SearchOrder::Dfs => dfs.push((*start, 0)),
            }
        }
    }

    loop {
        let next = match config.order {
            SearchOrder::Bfs => bfs.pop_front(),
            SearchOrder::Dfs => dfs.pop(),
        };
        let Some((state, depth)) = next else {
            break;
        };
        max_depth = max_depth.max(depth);
        if let Err(failure) = check_state(&state) {
            failures.push(failure);
            break;
        }
        if state.phase.is_terminal() {
            terminals += 1;
        }
        if let Some(max_coins) = config.max_coins {
            if (0..state.n).any(|id| state.player(id).coins > max_coins) {
                continue;
            }
        }
        for (_, succ) in successors(&state) {
            transitions += 1;
            if let Some(max_coins) = config.max_coins {
                if (0..succ.n).any(|id| succ.player(id).coins > max_coins) {
                    continue;
                }
            }
            let key = canonical_key(&succ);
            if seen.insert(key) {
                if let Some(max_states) = config.max_states {
                    if seen.len() > max_states {
                        truncated = true;
                        break;
                    }
                }
                match config.order {
                    SearchOrder::Bfs => bfs.push_back((succ, depth + 1)),
                    SearchOrder::Dfs => dfs.push((succ, depth + 1)),
                }
            }
        }
        if truncated {
            break;
        }
        if failures.len() >= 8 {
            break;
        }
    }

    ExploreReport {
        label: config.label,
        unique_states: seen.len(),
        transitions,
        runtime_ms: started.elapsed().as_millis(),
        terminal_states: terminals,
        max_depth,
        failures,
        truncated,
    }
}
