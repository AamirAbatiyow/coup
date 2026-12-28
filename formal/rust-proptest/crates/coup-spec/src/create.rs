//! Setup relation Σ(n, seed, start).

use coup_obs::{
    create_rng, shuffle, standard_deck, GameState, Phase, PlayerState, Rng, Setup, World,
    DEFAULT_BANK, STARTING_INFLUENCE,
};

fn starting_coins(player_count: u8, index: u8, start_index: u8) -> u32 {
    if player_count == 2 && index == start_index {
        1
    } else {
        2
    }
}

pub fn create_game(setup: &Setup) -> (GameState, Rng) {
    assert!(
        (2..=6).contains(&setup.player_count),
        "Coup requires 2 to 6 players"
    );
    assert!(setup.start_index < setup.player_count);
    let mut rng = create_rng(setup.seed);
    let deck = shuffle(&standard_deck(), &mut rng);
    let mut players = Vec::new();
    let mut cursor = 0usize;
    let mut paid = 0u32;
    for i in 0..setup.player_count {
        let influences = deck[cursor..cursor + STARTING_INFLUENCE].to_vec();
        cursor += STARTING_INFLUENCE;
        let coins = starting_coins(setup.player_count, i, setup.start_index);
        paid += coins;
        players.push(PlayerState {
            id: coup_obs::PlayerId(i),
            coins,
            influences,
            revealed: Vec::new(),
        });
    }
    let start = setup.starting_player();
    let state = GameState {
        players,
        deck: deck[cursor..].to_vec(),
        treasury: DEFAULT_BANK - paid,
        bank: DEFAULT_BANK,
        phase: Phase::AwaitAction { actor: start },
        actor: start,
        turn: 1,
    };
    (state, rng)
}

pub fn create_world(setup: Setup) -> World {
    let (state, rng) = create_game(&setup);
    World { setup, state, rng }
}
