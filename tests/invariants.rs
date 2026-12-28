use coup::engine::{apply, legal_commands, Game, Phase};
use rand::rngs::StdRng;
use rand::seq::SliceRandom;
use rand::SeedableRng;

fn play_random(seed: u64, players: usize) -> Game {
    let names = (0..players).map(|i| format!("P{i}")).collect();
    let mut game = Game::new(names, seed);
    let mut rng = StdRng::seed_from_u64(seed ^ 0x9e37);
    for _ in 0..400 {
        game.assert_invariants();
        if matches!(game.phase, Phase::GameOver { .. }) {
            return game;
        }
        let seat = acting_seat(&game);
        let mut legal = legal_commands(&game, seat);
        assert!(!legal.is_empty(), "deadlock in {:?}", game.phase);
        legal.shuffle(&mut rng);
        game = apply(game, seat, legal[0].clone()).expect("legal command");
    }
    panic!("game {seed} did not finish");
}

fn acting_seat(game: &Game) -> usize {
    match &game.phase {
        Phase::AwaitingAction { actor } => *actor,
        Phase::AwaitingActionChallenge { pending, .. }
        | Phase::AwaitingBlock { pending, .. }
        | Phase::AwaitingBlockChallenge { pending, .. } => pending[0],
        Phase::AwaitingProve { claimant, .. } => *claimant,
        Phase::AwaitingInfluenceLoss { player, .. } => *player,
        Phase::AwaitingExchange { player, .. } => *player,
        Phase::GameOver { winner } => *winner,
    }
}

#[test]
fn random_games_keep_invariants_and_finish() {
    for players in 2..=6 {
        for seed in 0..40 {
            let game = play_random(seed * 17 + players as u64, players);
            assert!(matches!(game.phase, Phase::GameOver { .. }));
            game.assert_invariants();
        }
    }
}
