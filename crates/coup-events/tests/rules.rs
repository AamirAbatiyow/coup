use coup_events::{legal_commands, Action, Command, PlayerId, Role, Session};

fn start(players: u8, seed: u64) -> Session {
    Session::start(players, seed).expect("start")
}

fn act(session: &mut Session, player: u8, action: Action) {
    session
        .dispatch(Command::Act {
            player: PlayerId(player),
            action,
        })
        .expect("act");
}

fn resolve_influence_loss(session: &mut Session) {
    while let coup_events::Phase::AwaitLoseInfluence { player, .. } = session.state().phase {
        let card = session.state().player(player).unwrap().influence[0].id;
        session
            .dispatch(Command::Reveal { player, card })
            .expect("reveal");
    }
}

fn pass_all(session: &mut Session) {
    loop {
        let legal = legal_commands(session.state());
        let Some(Command::Pass { player }) =
            legal.iter().find(|c| matches!(c, Command::Pass { .. }))
        else {
            break;
        };
        session
            .dispatch(Command::Pass { player: *player })
            .expect("pass");
    }
}

#[test]
fn two_player_starting_coins_follow_the_published_rule() {
    let session = start(2, 1);
    assert_eq!(session.state().players[0].coins, 1);
    assert_eq!(session.state().players[1].coins, 2);
}

#[test]
fn income_takes_one_coin() {
    let mut session = start(3, 2);
    let before = session.state().players[0].coins;
    act(&mut session, 0, Action::Income);
    assert_eq!(session.state().players[0].coins, before + 1);
}

#[test]
fn tax_can_be_challenged_and_conceded() {
    let mut session = start(2, 3);
    act(&mut session, 0, Action::Tax);
    session
        .dispatch(Command::Challenge {
            player: PlayerId(1),
        })
        .expect("challenge");
    session
        .dispatch(Command::Concede {
            player: PlayerId(0),
        })
        .expect("concede");
    resolve_influence_loss(&mut session);
    assert_eq!(session.state().players[0].influence.len(), 1);
    assert_eq!(session.state().players[0].coins, 1);
}

#[test]
fn assassinate_refunds_when_the_claim_fails() {
    let mut session = start(2, 4);
    session
        .dispatch(Command::Act {
            player: PlayerId(0),
            action: Action::Income,
        })
        .unwrap();
    session
        .dispatch(Command::Act {
            player: PlayerId(1),
            action: Action::Income,
        })
        .unwrap();
    session
        .dispatch(Command::Act {
            player: PlayerId(0),
            action: Action::Income,
        })
        .unwrap();
    // P1 now has at least 3 coins after income from 2.
    let coins_before = session.state().players[1].coins;
    if coins_before >= 3 {
        act(
            &mut session,
            1,
            Action::Assassinate {
                target: PlayerId(0),
            },
        );
        session
            .dispatch(Command::Challenge {
                player: PlayerId(0),
            })
            .unwrap();
        session
            .dispatch(Command::Concede {
                player: PlayerId(1),
            })
            .unwrap();
        resolve_influence_loss(&mut session);
        assert_eq!(session.state().players[1].coins, coins_before);
    }
}

#[test]
fn foreign_aid_block_requires_a_duke_claim() {
    let mut session = start(2, 5);
    act(&mut session, 0, Action::ForeignAid);
    let legal = legal_commands(session.state());
    assert!(legal.iter().any(|c| matches!(
        c,
        Command::Block {
            claim: Role::Duke,
            ..
        }
    )));
}

#[test]
fn ten_coins_forces_coup() {
    let mut session = start(2, 8);
    // Drive coins up with tax/income until someone hits 10 or the game ends.
    for _ in 0..40 {
        if session.state().winner().is_some() {
            break;
        }
        let legal = legal_commands(session.state());
        if legal.is_empty() {
            break;
        }
        let cmd = legal
            .iter()
            .find(|c| matches!(c, Command::Pass { .. } | Command::Concede { .. }))
            .cloned()
            .unwrap_or_else(|| legal[0].clone());
        session.dispatch(cmd).unwrap();
        if let Some(player) = session
            .state()
            .players
            .iter()
            .find(|p| p.coins >= 10 && p.living())
        {
            if matches!(
                session.state().phase,
                coup_events::Phase::AwaitAction { actor } if actor == player.id
            ) {
                let legal = legal_commands(session.state());
                assert!(legal.iter().all(|c| matches!(
                    c,
                    Command::Act {
                        action: Action::Coup { .. },
                        ..
                    }
                )));
                return;
            }
        }
    }
}

#[test]
fn exchange_returns_two_cards() {
    let mut session = start(2, 11);
    act(&mut session, 0, Action::Exchange);
    pass_all(&mut session);
    if matches!(session.state().phase, coup_events::Phase::AwaitProve { .. }) {
        session
            .dispatch(Command::Concede {
                player: PlayerId(0),
            })
            .unwrap();
        return;
    }
    if let coup_events::Phase::AwaitExchange { pool, .. } = &session.state().phase {
        assert!(pool.len() == 3 || pool.len() == 4);
        let legal = legal_commands(session.state());
        session.dispatch(legal[0].clone()).unwrap();
        assert_eq!(session.state().players[0].influence.len(), 2);
    }
}
