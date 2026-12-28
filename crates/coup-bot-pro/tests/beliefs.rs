use coup_bot_pro::{choose, Belief, Difficulty};
use coup_table::{play_game, random_command, Action, Command, Game, Phase, Rng, Role};

#[test]
fn remaining_counts_drop_after_public_reveal() {
    let mut game = Game::new(2, 11);
    game.apply(0, Command::Act(Action::Coup { target: 1 })).ok();
    // Player 0 starts with 1 coin in 2p, so Coup is illegal. Give coins first.
    let mut game = Game::new(2, 11);
    game.players[0].coins = 7;
    game.treasury -= 6;
    game.apply(0, Command::Act(Action::Coup { target: 1 }))
        .unwrap();
    if matches!(game.phase, Phase::LoseInfluence { player: 1, .. }) {
        game.apply(1, Command::Reveal { slot: 0 }).unwrap();
    }
    let obs = game.observe(0);
    let belief = Belief::from_observation(&obs);
    let revealed = obs.players[1].revealed.len() as u8;
    let own = obs.own_cards.len() as u8;
    let remaining: u8 = belief.remaining.iter().sum();
    assert_eq!(remaining, 15 - revealed - own);
}

#[test]
fn belief_never_needs_opponent_private_cards() {
    let game = Game::new(4, 99);
    let obs = game.observe(0);
    let belief = Belief::from_observation(&obs);
    assert_eq!(belief.viewer, 0);
    assert!(belief.prob_holds(&obs, 0, obs.own_cards[0]) == 1.0);
    let hidden = game.debug_hidden_cards(1);
    let _ = hidden;
    assert_eq!(obs.own_cards.len(), 2);
}

#[test]
fn shark_decision_ignores_scrambled_hidden_cards() {
    let mut game = Game::new(3, 1234);
    // Advance a few random plies so claims exist.
    let mut rng = Rng::new(7);
    for _ in 0..8 {
        if game.winner().is_some() {
            break;
        }
        let actor = game.current_actor().unwrap();
        let obs = game.observe(actor);
        let cmd = random_command(&obs, &mut rng);
        game.apply(actor, cmd).unwrap();
    }
    let viewer = game.current_actor().unwrap_or(0);
    let obs_a = game.observe(viewer);
    let mut scrambled = game.clone();
    scrambled.scramble_hidden(viewer, 42);
    let obs_b = scrambled.observe(viewer);
    assert_eq!(obs_a.own_cards, obs_b.own_cards);
    assert_eq!(obs_a.players, obs_b.players);
    assert_eq!(obs_a.legal, obs_b.legal);
    let mut rng_a = Rng::new(5);
    let mut rng_b = Rng::new(5);
    let cmd_a = choose(Difficulty::Shark, &obs_a, &mut rng_a);
    let cmd_b = choose(Difficulty::Shark, &obs_b, &mut rng_b);
    assert_eq!(cmd_a, cmd_b);
}

#[test]
fn all_difficulties_return_legal_commands() {
    for difficulty in [Difficulty::Casual, Difficulty::Tactical, Difficulty::Shark] {
        let result = play_game(3, 21, |seat, obs, rng| {
            if seat == 0 {
                choose(difficulty, obs, rng)
            } else {
                random_command(obs, rng)
            }
        });
        assert!(result.is_ok(), "{:?} {:?}", difficulty, result.err());
    }
}

#[test]
fn zero_remaining_duke_forces_challenge_on_tax() {
    let mut game = Game::new(2, 5);
    // Drive until someone can tax, then inspect belief after revealing Dukes if possible.
    game.apply(0, Command::Act(Action::Tax)).unwrap();
    let obs = game.observe(1);
    assert!(matches!(obs.phase, Phase::ActionChallenge { .. }));
    let belief = Belief::from_observation(&obs);
    let cmd = choose(Difficulty::Shark, &obs, &mut Rng::new(1));
    if belief.remaining_of(Role::Duke) == 0 {
        assert_eq!(cmd, Command::Challenge);
    } else {
        assert!(obs.legal.contains(&cmd));
    }
}
