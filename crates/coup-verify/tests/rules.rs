use coup_verify::check::{check_state, project};
use coup_verify::engine::{apply, legal_moves, Move};
use coup_verify::model::{Action, Game, Phase, Role};
use coup_verify::scenarios::{adversarial_starts, reduced_deck_starts};

fn play(game: Game, actor: u8, action: Action) -> Game {
    apply(&game, Move::player(actor, action)).expect("legal play")
}

fn chance(game: Game, role: Role) -> Game {
    apply(&game, Move::chance(Action::Draw { role })).expect("legal draw")
}

#[test]
fn reduced_starts_satisfy_invariants() {
    let starts = reduced_deck_starts(20);
    assert!(
        starts.len() > 50,
        "expected many reduced deals, got {}",
        starts.len()
    );
    for start in starts.iter().take(20) {
        check_state(start).unwrap();
    }
}

#[test]
fn income_advances_turn_and_pays_one() {
    let mut game = reduced_deck_starts(20)[0];
    let actor = game.actor;
    let before = game.player(actor).coins;
    game = play(game, actor, Action::Income);
    assert_eq!(game.player(actor).coins, before + 1);
    assert!(matches!(game.phase, Phase::AwaitAction));
    assert_ne!(game.actor, actor);
    check_state(&game).unwrap();
}

#[test]
fn ten_coins_forces_coup_only() {
    let game = adversarial_starts()
        .into_iter()
        .find(|(label, _)| *label == "mandatory-coup-10")
        .unwrap()
        .1;
    let moves = legal_moves(&game);
    assert!(!moves.is_empty());
    assert!(moves
        .iter()
        .all(|mv| matches!(mv.action, Action::Coup { .. })));
    check_state(&game).unwrap();
}

#[test]
fn assassinate_failed_challenge_can_remove_second_influence() {
    let mut game = adversarial_starts()
        .into_iter()
        .find(|(label, _)| *label == "assassinate-double-loss")
        .unwrap()
        .1;
    game = play(game, 0, Action::Assassinate { target: 1 });
    game = play(game, 1, Action::Challenge);
    game = play(
        game,
        0,
        Action::Prove {
            role: Role::Assassin,
        },
    );
    let draw = Role::ALL
        .into_iter()
        .find(|role| game.deck[role.idx()] > 0)
        .expect("deck card");
    game = chance(game, draw);
    // Challenger lost one influence automatically if they had one; they have two, so they choose.
    assert!(
        matches!(game.phase, Phase::AwaitLoseInfluence { player: 1, .. }),
        "phase after failed challenge redraw: {:?}",
        game.phase
    );
    game = play(
        game,
        1,
        Action::Reveal {
            role: Role::Captain,
        },
    );
    // Assassination continues: target may block.
    assert!(matches!(game.phase, Phase::AwaitBlock { .. }));
    game = play(game, 1, Action::Pass);
    // One influence remains, so the engine reveals it with no extra prompt.
    assert!(matches!(game.phase, Phase::GameOver { winner: 0 }));
    check_state(&game).unwrap();
}

#[test]
fn contessa_block_cancels_assassination_and_keeps_payment() {
    let mut game = adversarial_starts()
        .into_iter()
        .find(|(label, _)| *label == "contessa-block")
        .unwrap()
        .1;
    let coins_before = game.player(0).coins;
    game = play(game, 0, Action::Assassinate { target: 1 });
    game = play(game, 1, Action::Pass);
    game = play(
        game,
        1,
        Action::Block {
            role: Role::Contessa,
        },
    );
    game = play(game, 0, Action::Pass);
    assert_eq!(game.player(0).coins, coins_before - 3);
    assert_eq!(game.player(1).live_n(), 2);
    assert!(matches!(game.phase, Phase::AwaitAction));
    check_state(&game).unwrap();
}

#[test]
fn ambassador_exchange_returns_two_cards() {
    let mut game = adversarial_starts()
        .into_iter()
        .find(|(label, _)| *label == "ambassador-exchange")
        .unwrap()
        .1;
    game = play(game, 0, Action::Exchange);
    game = play(game, 1, Action::Pass);
    assert!(matches!(game.phase, Phase::AwaitExchangeDraw { .. }));
    game = chance(game, Role::Assassin);
    game = chance(game, Role::Contessa);
    assert!(matches!(game.phase, Phase::AwaitExchangeReturn { .. }));
    let view_actor = project(&game, 0);
    let view_opp = project(&game, 1);
    match view_actor.phase {
        coup_verify::check::ProjectedPhase::ExchangeReturn { own_held, .. } => {
            assert!(own_held.is_some());
        }
        other => panic!("unexpected phase {other:?}"),
    }
    match view_opp.phase {
        coup_verify::check::ProjectedPhase::ExchangeReturn { own_held, .. } => {
            assert!(own_held.is_none());
        }
        other => panic!("unexpected phase {other:?}"),
    }
    game = play(
        game,
        0,
        Action::Return {
            a: Role::Assassin,
            b: Role::Contessa,
        },
    );
    assert_eq!(game.player(0).live[Role::Ambassador.idx()], 1);
    assert_eq!(game.player(0).live[Role::Duke.idx()], 1);
    check_state(&game).unwrap();
}

#[test]
fn opponent_projection_hides_live_roles() {
    let game = reduced_deck_starts(20)[0];
    let view = project(&game, 0);
    assert!(view.players[0].own_live.is_some());
    assert!(view.players[1].own_live.is_none());
}
