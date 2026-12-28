//! Pure Coup state machine: legal moves and deterministic successors.
//!
//! Chance (deck draws) is modeled as explicit `Draw` moves so the explorer
//! can enumerate every shuffle outcome without storing deck order.

use crate::model::{
    Action, ActionKind, Cont, Declared, Game, Phase, Role, Source, ASSASSINATE_COST, COUP_COST,
    MAX_PLAYERS, MUST_COUP_COINS, NO_PLAYER, ROLE_COUNT,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Move {
    pub actor: u8,
    pub action: Action,
}

impl Move {
    pub fn player(actor: u8, action: Action) -> Self {
        Self { actor, action }
    }

    pub fn chance(action: Action) -> Self {
        Self {
            actor: NO_PLAYER,
            action,
        }
    }
}

pub fn legal_moves(game: &Game) -> Vec<Move> {
    let mut moves = Vec::new();
    match game.phase {
        Phase::GameOver { .. } => {}
        Phase::AwaitAction => fill_turn_actions(game, &mut moves),
        Phase::AwaitActionChallenge { pending, .. }
        | Phase::AwaitBlockChallenge { pending, .. } => {
            for id in pending_ids(pending) {
                moves.push(Move::player(id, Action::Challenge));
                moves.push(Move::player(id, Action::Pass));
            }
        }
        Phase::AwaitBlock { action, pending } => {
            for id in pending_ids(pending) {
                moves.push(Move::player(id, Action::Pass));
                for role in block_roles(action.kind) {
                    moves.push(Move::player(id, Action::Block { role: *role }));
                }
            }
        }
        Phase::AwaitProve {
            claimant, claimed, ..
        } => {
            moves.push(Move::player(claimant, Action::Concede));
            if game.player(claimant).live[claimed.idx()] > 0 {
                moves.push(Move::player(claimant, Action::Prove { role: claimed }));
            }
        }
        Phase::AwaitProveRedraw { .. } | Phase::AwaitExchangeDraw { .. } => {
            for role in Role::ALL {
                if game.deck[role.idx()] > 0 {
                    moves.push(Move::chance(Action::Draw { role }));
                }
            }
        }
        Phase::AwaitLoseInfluence { player, .. } => {
            for role in Role::ALL {
                if game.player(player).live[role.idx()] > 0 {
                    moves.push(Move::player(player, Action::Reveal { role }));
                }
            }
        }
        Phase::AwaitExchangeReturn { held, .. } => {
            for (a, b) in return_pairs(held) {
                moves.push(Move::player(game.actor, Action::Return { a, b }));
            }
        }
    }
    moves
}

pub fn successors(game: &Game) -> Vec<(Move, Game)> {
    legal_moves(game)
        .into_iter()
        .map(|mv| {
            let next = apply(game, mv).expect("legal move must apply");
            (mv, next)
        })
        .collect()
}

pub fn apply(game: &Game, mv: Move) -> Result<Game, &'static str> {
    if !legal_moves(game).iter().any(|legal| *legal == mv) {
        return Err("illegal move");
    }
    let mut next = *game;
    match (game.phase, mv.action) {
        (Phase::AwaitAction, Action::Income) => {
            resolve_action(&mut next, Declared::untargeted(ActionKind::Income));
        }
        (Phase::AwaitAction, Action::ForeignAid) => {
            open_block_or_resolve(&mut next, Declared::untargeted(ActionKind::ForeignAid));
        }
        (Phase::AwaitAction, Action::Coup { target }) => {
            pay(&mut next, game.actor, COUP_COST);
            resolve_action(&mut next, Declared::new(ActionKind::Coup, target));
        }
        (Phase::AwaitAction, Action::Tax) => {
            open_challenge_or_continue(&mut next, Declared::untargeted(ActionKind::Tax));
        }
        (Phase::AwaitAction, Action::Assassinate { target }) => {
            pay(&mut next, game.actor, ASSASSINATE_COST);
            open_challenge_or_continue(&mut next, Declared::new(ActionKind::Assassinate, target));
        }
        (Phase::AwaitAction, Action::Steal { target }) => {
            open_challenge_or_continue(&mut next, Declared::new(ActionKind::Steal, target));
        }
        (Phase::AwaitAction, Action::Exchange) => {
            open_challenge_or_continue(&mut next, Declared::untargeted(ActionKind::Exchange));
        }
        (
            Phase::AwaitActionChallenge {
                action,
                claimed,
                pending,
            },
            Action::Pass,
        ) => {
            let pending = pending & !(1 << mv.actor);
            if pending == 0 {
                open_block_or_resolve(&mut next, action);
            } else {
                next.phase = Phase::AwaitActionChallenge {
                    action,
                    claimed,
                    pending,
                };
            }
        }
        (
            Phase::AwaitActionChallenge {
                action, claimed, ..
            },
            Action::Challenge,
        ) => {
            next.phase = Phase::AwaitProve {
                claimant: game.actor,
                challenger: mv.actor,
                claimed,
                source: Source::Action,
                action,
            };
        }
        (Phase::AwaitBlock { action, pending }, Action::Pass) => {
            let pending = pending & !(1 << mv.actor);
            if pending == 0 {
                resolve_action(&mut next, action);
            } else {
                next.phase = Phase::AwaitBlock { action, pending };
            }
        }
        (Phase::AwaitBlock { action, .. }, Action::Block { role }) => {
            let pending = next.pending_mask_except(mv.actor);
            if pending == 0 {
                end_turn(&mut next);
            } else {
                next.phase = Phase::AwaitBlockChallenge {
                    action,
                    blocker: mv.actor,
                    claimed: role,
                    pending,
                };
            }
        }
        (
            Phase::AwaitBlockChallenge {
                action,
                claimed,
                pending,
                ..
            },
            Action::Pass,
        ) => {
            let pending = pending & !(1 << mv.actor);
            if pending == 0 {
                end_turn(&mut next);
            } else {
                next.phase = Phase::AwaitBlockChallenge {
                    action,
                    blocker: match game.phase {
                        Phase::AwaitBlockChallenge { blocker, .. } => blocker,
                        _ => unreachable!(),
                    },
                    claimed,
                    pending,
                };
            }
        }
        (
            Phase::AwaitBlockChallenge {
                action,
                blocker,
                claimed,
                ..
            },
            Action::Challenge,
        ) => {
            next.phase = Phase::AwaitProve {
                claimant: blocker,
                challenger: mv.actor,
                claimed,
                source: Source::Block,
                action,
            };
        }
        (Phase::AwaitProve { claimed, .. }, Action::Prove { role }) if role == claimed => {
            let claimant = mv.actor;
            next.player_mut(claimant).live[role.idx()] -= 1;
            next.deck[role.idx()] += 1;
            let Phase::AwaitProve {
                challenger,
                source,
                action,
                ..
            } = game.phase
            else {
                unreachable!()
            };
            next.phase = Phase::AwaitProveRedraw {
                claimant,
                challenger,
                source,
                action,
            };
        }
        (Phase::AwaitProve { source, action, .. }, Action::Concede) => {
            if source == Source::Action {
                refund_assassinate(&mut next, game.actor, action);
                lose_influence(&mut next, mv.actor, Cont::EndTurn);
            } else {
                lose_influence(&mut next, mv.actor, Cont::AfterFailedBlock(action));
            }
        }
        (
            Phase::AwaitProveRedraw {
                claimant,
                challenger,
                source,
                action,
            },
            Action::Draw { role },
        ) => {
            next.deck[role.idx()] -= 1;
            next.player_mut(claimant).live[role.idx()] += 1;
            let then = match source {
                Source::Action => Cont::OpenBlockOrResolve(action),
                Source::Block => Cont::BlockSucceeded,
            };
            lose_influence(&mut next, challenger, then);
        }
        (Phase::AwaitLoseInfluence { player, then }, Action::Reveal { role }) => {
            reveal(&mut next, player, role);
            run_continuation(&mut next, then);
        }
        (
            Phase::AwaitExchangeDraw {
                keep,
                left,
                mut drawn,
                mut held,
            },
            Action::Draw { role },
        ) => {
            next.deck[role.idx()] -= 1;
            drawn[role.idx()] += 1;
            held[role.idx()] += 1;
            if left <= 1 {
                next.phase = Phase::AwaitExchangeReturn { keep, held };
            } else {
                next.phase = Phase::AwaitExchangeDraw {
                    keep,
                    left: left - 1,
                    drawn,
                    held,
                };
            }
        }
        (Phase::AwaitExchangeReturn { keep, mut held }, Action::Return { a, b }) => {
            held[a.idx()] -= 1;
            held[b.idx()] -= 1;
            next.deck[a.idx()] += 1;
            next.deck[b.idx()] += 1;
            next.player_mut(game.actor).live = held;
            debug_assert_eq!(next.player(game.actor).live_n(), keep);
            end_turn(&mut next);
        }
        _ => return Err("phase/action mismatch"),
    }
    Ok(next)
}

fn fill_turn_actions(game: &Game, moves: &mut Vec<Move>) {
    let actor = game.actor;
    if !game.is_alive(actor) {
        return;
    }
    let coins = game.player(actor).coins;
    let opponents: Vec<u8> = game.living_ids().filter(|&id| id != actor).collect();
    if coins >= COUP_COST {
        for target in &opponents {
            moves.push(Move::player(actor, Action::Coup { target: *target }));
        }
    }
    if coins >= MUST_COUP_COINS {
        return;
    }
    moves.push(Move::player(actor, Action::Income));
    moves.push(Move::player(actor, Action::ForeignAid));
    moves.push(Move::player(actor, Action::Tax));
    moves.push(Move::player(actor, Action::Exchange));
    if coins >= ASSASSINATE_COST {
        for target in &opponents {
            moves.push(Move::player(actor, Action::Assassinate { target: *target }));
        }
    }
    for target in opponents {
        moves.push(Move::player(actor, Action::Steal { target }));
    }
}

fn pending_ids(mask: u8) -> impl Iterator<Item = u8> {
    (0..MAX_PLAYERS as u8).filter(move |id| mask & (1 << id) != 0)
}

fn block_roles(kind: ActionKind) -> &'static [Role] {
    match kind {
        ActionKind::ForeignAid => &[Role::Duke],
        ActionKind::Assassinate => &[Role::Contessa],
        ActionKind::Steal => &[Role::Captain, Role::Ambassador],
        _ => &[],
    }
}

fn return_pairs(held: [u8; ROLE_COUNT]) -> Vec<(Role, Role)> {
    let mut pairs = Vec::new();
    for i in 0..ROLE_COUNT {
        for j in i..ROLE_COUNT {
            if i == j {
                if held[i] >= 2 {
                    pairs.push((Role::from_idx(i), Role::from_idx(j)));
                }
            } else if held[i] >= 1 && held[j] >= 1 {
                pairs.push((Role::from_idx(i), Role::from_idx(j)));
            }
        }
    }
    pairs
}

fn pay(game: &mut Game, player: u8, amount: u8) {
    game.player_mut(player).coins -= amount;
    game.treasury += amount;
}

fn take_treasury(game: &mut Game, player: u8, amount: u8) {
    let taken = amount.min(game.treasury);
    game.treasury -= taken;
    game.player_mut(player).coins += taken;
}

fn refund_assassinate(game: &mut Game, actor: u8, action: Declared) {
    if action.kind == ActionKind::Assassinate {
        game.treasury -= ASSASSINATE_COST;
        game.player_mut(actor).coins += ASSASSINATE_COST;
    }
}

fn reveal(game: &mut Game, player: u8, role: Role) {
    game.player_mut(player).live[role.idx()] -= 1;
    game.player_mut(player).revealed[role.idx()] += 1;
    if game.player(player).live_n() == 0 {
        let coins = game.player(player).coins;
        game.player_mut(player).coins = 0;
        game.treasury += coins;
    }
}

fn living_winner(game: &Game) -> Option<u8> {
    let mut winner = None;
    let mut count = 0u8;
    for id in 0..game.n {
        if game.is_alive(id) {
            count += 1;
            winner = Some(id);
        }
    }
    if count == 1 {
        winner
    } else {
        None
    }
}

fn end_turn(game: &mut Game) {
    if let Some(winner) = living_winner(game) {
        game.phase = Phase::GameOver { winner };
        return;
    }
    let next = game.next_living(game.actor).expect("two living players");
    game.actor = next;
    game.phase = Phase::AwaitAction;
}

fn lose_influence(game: &mut Game, player: u8, then: Cont) {
    if let Some(winner) = living_winner(game) {
        game.phase = Phase::GameOver { winner };
        return;
    }
    if !game.is_alive(player) {
        run_continuation(game, then);
        return;
    }
    let live_n = game.player(player).live_n();
    if live_n == 1 {
        let role = Role::ALL
            .into_iter()
            .find(|role| game.player(player).live[role.idx()] == 1)
            .expect("one live card");
        reveal(game, player, role);
        if let Some(winner) = living_winner(game) {
            game.phase = Phase::GameOver { winner };
            return;
        }
        run_continuation(game, then);
        return;
    }
    game.phase = Phase::AwaitLoseInfluence { player, then };
}

fn open_challenge_or_continue(game: &mut Game, action: Declared) {
    if let Some(role) = action.kind.claimed_role() {
        let pending = game.pending_mask_except(game.actor);
        if pending == 0 {
            open_block_or_resolve(game, action);
        } else {
            game.phase = Phase::AwaitActionChallenge {
                action,
                claimed: role,
                pending,
            };
        }
    } else {
        open_block_or_resolve(game, action);
    }
}

fn eligible_blockers(game: &Game, action: Declared) -> u8 {
    match action.kind {
        ActionKind::ForeignAid => game.pending_mask_except(game.actor),
        ActionKind::Steal | ActionKind::Assassinate => {
            if action.target < game.n && game.is_alive(action.target) {
                1 << action.target
            } else {
                0
            }
        }
        _ => 0,
    }
}

fn open_block_or_resolve(game: &mut Game, action: Declared) {
    if let Some(winner) = living_winner(game) {
        game.phase = Phase::GameOver { winner };
        return;
    }
    if !action.kind.blockable() {
        resolve_action(game, action);
        return;
    }
    let pending = eligible_blockers(game, action);
    if pending == 0 {
        resolve_action(game, action);
    } else {
        game.phase = Phase::AwaitBlock { action, pending };
    }
}

fn resolve_action(game: &mut Game, action: Declared) {
    if let Some(winner) = living_winner(game) {
        game.phase = Phase::GameOver { winner };
        return;
    }
    match action.kind {
        ActionKind::Income => {
            take_treasury(game, game.actor, 1);
            end_turn(game);
        }
        ActionKind::ForeignAid => {
            take_treasury(game, game.actor, 2);
            end_turn(game);
        }
        ActionKind::Tax => {
            take_treasury(game, game.actor, 3);
            end_turn(game);
        }
        ActionKind::Coup | ActionKind::Assassinate => {
            if action.target < game.n && game.is_alive(action.target) {
                lose_influence(game, action.target, Cont::EndTurn);
            } else {
                end_turn(game);
            }
        }
        ActionKind::Steal => {
            if action.target < game.n && game.is_alive(action.target) {
                let amount = game.player(action.target).coins.min(2);
                game.player_mut(action.target).coins -= amount;
                game.player_mut(game.actor).coins += amount;
            }
            end_turn(game);
        }
        ActionKind::Exchange => {
            if game.deck_n() < 2 {
                end_turn(game);
                return;
            }
            let keep = game.player(game.actor).live_n();
            let held = game.player(game.actor).live;
            game.player_mut(game.actor).live = [0; ROLE_COUNT];
            game.phase = Phase::AwaitExchangeDraw {
                keep,
                left: 2,
                drawn: [0; ROLE_COUNT],
                held,
            };
        }
    }
}

fn run_continuation(game: &mut Game, then: Cont) {
    if let Some(winner) = living_winner(game) {
        game.phase = Phase::GameOver { winner };
        return;
    }
    match then {
        Cont::EndTurn => end_turn(game),
        Cont::OpenBlockOrResolve(action) => open_block_or_resolve(game, action),
        Cont::Resolve(action) => resolve_action(game, action),
        Cont::Cancel(action) => {
            refund_assassinate(game, game.actor, action);
            end_turn(game);
        }
        Cont::BlockSucceeded => end_turn(game),
        Cont::AfterFailedBlock(action) => resolve_action(game, action),
    }
}
