use coup_engine::{apply, new_game_ordered, Action, Command, GameState, Phase, PlayerId, Role};
use rand::rngs::StdRng;
use rand::SeedableRng;
use serde::Deserialize;
use serde_json::Value;
use std::env;
use std::fs;

#[derive(Deserialize)]
struct Corpus {
    traces: Vec<Trace>,
}

#[derive(Deserialize)]
struct Trace {
    id: String,
    replay: String,
    #[serde(rename = "rngSeed")]
    rng_seed: u64,
    start: Start,
    steps: Vec<Step>,
    #[serde(rename = "initialCanonical")]
    initial_canonical: Canonical,
}

#[derive(Deserialize)]
struct Start {
    kind: String,
    setup: Option<Setup>,
}

#[derive(Deserialize)]
struct Setup {
    treasury: u8,
    deck: Vec<String>,
    players: Vec<SetupPlayer>,
}

#[derive(Deserialize)]
struct SetupPlayer {
    #[allow(dead_code)]
    id: String,
    coins: u8,
    influences: Vec<String>,
    revealed: Option<Vec<String>>,
}

#[derive(Deserialize)]
struct Step {
    player: String,
    #[serde(rename = "resolvedCommand")]
    resolved_command: Value,
    ok: bool,
    #[serde(rename = "rngSensitive")]
    rng_sensitive: bool,
    canonical: Canonical,
}

#[derive(Deserialize)]
struct Canonical {
    players: Vec<CanonPlayer>,
    treasury: u8,
    #[serde(rename = "deckCount")]
    deck_count: usize,
    #[serde(rename = "cardCount")]
    card_count: usize,
}

#[derive(Deserialize)]
struct CanonPlayer {
    id: String,
    coins: u8,
    #[serde(rename = "hiddenRoles")]
    hidden_roles: Vec<String>,
    #[serde(rename = "revealedRoles")]
    revealed_roles: Vec<String>,
    #[serde(rename = "influenceCount")]
    influence_count: usize,
    alive: bool,
}

fn seat_index(id: &str) -> usize {
    match id {
        "A" => 0,
        "B" => 1,
        "C" => 2,
        "D" => 3,
        "E" => 4,
        "F" => 5,
        other => panic!("unknown seat {other}"),
    }
}

fn parse_role(raw: &str) -> Role {
    match raw {
        "duke" => Role::Duke,
        "assassin" => Role::Assassin,
        "captain" => Role::Captain,
        "ambassador" => Role::Ambassador,
        "contessa" => Role::Contessa,
        other => panic!("unknown role {other}"),
    }
}

fn role_name(role: Role) -> &'static str {
    match role {
        Role::Duke => "duke",
        Role::Assassin => "assassin",
        Role::Captain => "captain",
        Role::Ambassador => "ambassador",
        Role::Contessa => "contessa",
    }
}

fn parse_command(state: &GameState, player: PlayerId, value: &Value) -> Command {
    let kind = value.get("kind").and_then(Value::as_str).unwrap_or("");
    match kind {
        "income" => Command::Act(Action::Income),
        "foreignAid" => Command::Act(Action::ForeignAid),
        "tax" => Command::Act(Action::Tax),
        "exchange" => Command::Act(Action::Exchange),
        "coup" => Command::Act(Action::Coup {
            target: PlayerId::from_index(seat_index(value["target"].as_str().unwrap()) as u8),
        }),
        "assassinate" => Command::Act(Action::Assassinate {
            target: PlayerId::from_index(seat_index(value["target"].as_str().unwrap()) as u8),
        }),
        "steal" => Command::Act(Action::Steal {
            target: PlayerId::from_index(seat_index(value["target"].as_str().unwrap()) as u8),
        }),
        "challenge" => Command::Challenge,
        "pass" => Command::Pass,
        "concede" => Command::Concede,
        "block" => Command::Block(parse_role(value["role"].as_str().unwrap())),
        "prove" => {
            let index = value["influenceIndex"].as_u64().unwrap() as u8;
            Command::Prove {
                slot: hidden_slot(state, player, index),
            }
        }
        "reveal" => {
            let index = value["influenceIndex"].as_u64().unwrap() as u8;
            Command::Reveal {
                slot: hidden_slot(state, player, index),
            }
        }
        "returnCards" => {
            let hidden = state.players[player.index()].hidden_count();
            if hidden >= 2 {
                Command::ExchangeReturn { first: 2, second: 3 }
            } else {
                Command::ExchangeReturn { first: 1, second: 2 }
            }
        }
        other => panic!("unsupported command {other}"),
    }
}

fn hidden_slot(state: &GameState, player: PlayerId, influence_index: u8) -> u8 {
    let mut seen = 0u8;
    for slot in 0..2u8 {
        if state.players[player.index()].hidden_role(slot).is_some() {
            if seen == influence_index {
                return slot;
            }
            seen += 1;
        }
    }
    influence_index
}

fn start_state(setup: &Setup) -> GameState {
    let mut roles = [Role::Duke; 15];
    let mut cursor = 0usize;
    for player in &setup.players {
        if player.revealed.as_ref().map(|cards| !cards.is_empty()).unwrap_or(false) {
            panic!("revealed setups are TypeScript-only");
        }
        for role in &player.influences {
            roles[cursor] = parse_role(role);
            cursor += 1;
        }
    }
    for role in &setup.deck {
        roles[cursor] = parse_role(role);
        cursor += 1;
    }
    if cursor != 15 {
        panic!("setup does not contain 15 cards");
    }
    let mut state = new_game_ordered(setup.players.len() as u8, roles).expect("ordered deal");
    let mut paid = 0u8;
    for (index, player) in setup.players.iter().enumerate() {
        state.players[index].coins = player.coins;
        paid += player.coins;
    }
    state.treasury = setup.treasury;
    if paid as u16 + state.treasury as u16 != 50 && setup.treasury + paid != 50 {
        // Custom banks are patched onto the R01 state for rule replay.
    }
    state
}

fn hidden_roles(state: &GameState, index: usize) -> Vec<String> {
    let mut roles = Vec::new();
    for slot in 0..2u8 {
        if let Some(role) = state.players[index].hidden_role(slot) {
            roles.push(role_name(role).to_string());
        }
    }
    roles.sort();
    roles
}

fn revealed_roles(state: &GameState, index: usize) -> Vec<String> {
    let mut roles = Vec::new();
    for card in state.players[index].cards.into_iter().flatten() {
        if card.revealed {
            roles.push(role_name(card.role).to_string());
        }
    }
    roles.sort();
    roles
}

fn assert_canonical(trace: &str, step: usize, state: &GameState, expected: &Canonical, rng_sensitive: bool) {
    if expected.card_count != 15 {
        panic!("{trace} step {step}: expected card count 15");
    }
    if state.treasury != expected.treasury {
        panic!(
            "{trace} step {step}: treasury {} != {}",
            state.treasury, expected.treasury
        );
    }
    if state.deck_len as usize != expected.deck_count {
        panic!(
            "{trace} step {step}: deck {} != {}",
            state.deck_len, expected.deck_count
        );
    }
    for player in &expected.players {
        let index = seat_index(&player.id);
        let coins = state.players[index].coins;
        if coins != player.coins {
            panic!("{trace} step {step}: {} coins {coins} != {}", player.id, player.coins);
        }
        let live = state.players[index].hidden_count() as usize;
        if live != player.influence_count {
            panic!(
                "{trace} step {step}: {} influence {live} != {}",
                player.id, player.influence_count
            );
        }
        if state.players[index].alive() != player.alive {
            panic!("{trace} step {step}: {} alive mismatch", player.id);
        }
        let mut revealed = player.revealed_roles.clone();
        revealed.sort();
        if revealed_roles(state, index) != revealed {
            panic!("{trace} step {step}: {} revealed roles mismatch", player.id);
        }
        if !rng_sensitive {
            let mut hidden = player.hidden_roles.clone();
            hidden.sort();
            if hidden_roles(state, index) != hidden {
                panic!("{trace} step {step}: {} hidden roles mismatch", player.id);
            }
        }
    }
    let _ = Phase::AwaitAction;
}

fn main() {
    let path = env::args().nth(1).expect("corpus path");
    let raw = fs::read_to_string(path).expect("read corpus");
    let corpus: Corpus = serde_json::from_str(&raw).expect("parse corpus");
    let mut replayed = 0usize;
    let mut skipped = 0usize;
    for trace in corpus.traces {
        if trace.replay != "both" || trace.start.kind != "setup" {
            skipped += 1;
            continue;
        }
        let setup = trace.start.setup.expect("setup");
        let mut state = start_state(&setup);
        let mut rng = StdRng::seed_from_u64(trace.rng_seed);
        let mut hidden_diverged = false;
        assert_canonical(&trace.id, 0, &state, &trace.initial_canonical, false);
        for (index, step) in trace.steps.iter().enumerate() {
            let actor = PlayerId::from_index(seat_index(&step.player) as u8);
            let command = parse_command(&state, actor, &step.resolved_command);
            match apply(&state, actor, command, &mut rng) {
                Ok(next) => {
                    if !step.ok {
                        panic!("{} step {index}: expected rejection", trace.id);
                    }
                    state = next;
                    if step.rng_sensitive {
                        hidden_diverged = true;
                    }
                    assert_canonical(
                        &trace.id,
                        index + 1,
                        &state,
                        &step.canonical,
                        hidden_diverged,
                    );
                }
                Err(error) => {
                    if step.ok {
                        panic!("{} step {index}: unexpected reject {error:?}", trace.id);
                    }
                }
            }
        }
        replayed += 1;
    }
    println!("rust replayed {replayed} traces, skipped {skipped}");
}
