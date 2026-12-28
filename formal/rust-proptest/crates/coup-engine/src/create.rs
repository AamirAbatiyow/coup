use coup_obs::{
    create_rng, shuffle, standard_deck, GameState, Phase, PlayerId, PlayerState, Rng, Setup, World,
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
    if setup.player_count < 2 || setup.player_count > 6 {
        panic!("Coup requires 2 to 6 players");
    }
    let mut rng = create_rng(setup.seed);
    let ids: Vec<PlayerId> = (0..setup.player_count).map(PlayerId).collect();
    let start_id = PlayerId(setup.start_index);
    let start_index = ids
        .iter()
        .position(|id| *id == start_id)
        .expect("starting player is not in the game");

    let deck = shuffle(&standard_deck(), &mut rng);
    let mut players = Vec::new();
    let mut cursor = 0usize;
    let mut paid = 0u32;
    for (i, id) in ids.iter().copied().enumerate() {
        let influences = deck[cursor..cursor + STARTING_INFLUENCE].to_vec();
        cursor += STARTING_INFLUENCE;
        let coins = starting_coins(setup.player_count, i as u8, start_index as u8);
        paid += coins;
        players.push(PlayerState {
            id,
            coins,
            influences,
            revealed: Vec::new(),
        });
    }
    if paid > DEFAULT_BANK {
        panic!("bank is too small for starting coins");
    }
    let state = GameState {
        players,
        deck: deck[cursor..].to_vec(),
        treasury: DEFAULT_BANK - paid,
        bank: DEFAULT_BANK,
        phase: Phase::AwaitAction { actor: start_id },
        actor: start_id,
        turn: 1,
    };
    (state, rng)
}

pub fn create_world(setup: Setup) -> World {
    let (state, rng) = create_game(&setup);
    World { setup, state, rng }
}
