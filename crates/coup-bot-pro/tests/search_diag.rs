use coup_bot_pro::Belief;
use coup_table::{play_game, random_command, Game, Phase, Role, MAX_PLAYERS};

#[test]
fn sampled_worlds_rebuild() {
    let mut ok = 0;
    play_game(2, 77, |_, obs, rng| {
        if obs.legal.len() > 1 && !matches!(obs.phase, Phase::Exchange { .. }) {
            let belief = Belief::from_observation(obs);
            let mut hands: [Vec<Role>; MAX_PLAYERS] = [
                Vec::new(),
                Vec::new(),
                Vec::new(),
                Vec::new(),
                Vec::new(),
                Vec::new(),
            ];
            let mut deck = Vec::new();
            belief.sample_hands(obs, rng, &mut hands, &mut deck);
            Game::from_determinization(obs, &hands, &deck, 1).expect("legal sample");
            ok += 1;
        }
        random_command(obs, rng)
    })
    .unwrap();
    assert!(ok > 10);
}
