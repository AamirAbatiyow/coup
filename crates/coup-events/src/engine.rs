use crate::action::{Action, ClaimSource, Resume};
use crate::command::Command;
use crate::error::Reject;
use crate::event::{CoinLoc, DomainEvent};
use crate::fold::apply_event;
use crate::ids::{Card, CardId, PlayerId, Role};
use crate::rng::Rng;
use crate::state::{GameState, Phase, Player, BANK, DECK_SIZE, STARTING_COINS};

pub fn legal_commands(state: &GameState) -> Vec<Command> {
    match &state.phase {
        Phase::Unstarted => Vec::new(),
        Phase::GameOver { .. } => Vec::new(),
        Phase::AwaitAction { actor } => legal_actions(state, *actor),
        Phase::AwaitChallenge { pending, .. } | Phase::AwaitBlock { pending, .. } => {
            let Some(player) = pending.first().copied() else {
                return Vec::new();
            };
            let mut cmds = vec![Command::Pass { player }];
            if matches!(state.phase, Phase::AwaitChallenge { .. }) {
                cmds.push(Command::Challenge { player });
            } else if let Phase::AwaitBlock { action, .. } = &state.phase {
                for claim in block_claims(*action) {
                    cmds.push(Command::Block { player, claim });
                }
            }
            cmds
        }
        Phase::AwaitProve {
            claimant, claim, ..
        } => {
            let mut cmds = vec![Command::Concede { player: *claimant }];
            if let Some(player) = state.player(*claimant) {
                for card in &player.influence {
                    if card.role == *claim {
                        cmds.push(Command::Prove {
                            player: *claimant,
                            card: card.id,
                        });
                    }
                }
            }
            cmds
        }
        Phase::AwaitLoseInfluence { player, .. } => state
            .player(*player)
            .map(|p| {
                p.influence
                    .iter()
                    .map(|card| Command::Reveal {
                        player: *player,
                        card: card.id,
                    })
                    .collect()
            })
            .unwrap_or_default(),
        Phase::AwaitExchange { actor, pool } => exchange_returns(*actor, pool),
    }
}

pub fn decide(
    state: &GameState,
    command: &Command,
    rng: &mut Rng,
) -> Result<Vec<DomainEvent>, Reject> {
    match command {
        Command::Start { player_count, seed } => {
            if state.started {
                return Err(Reject::AlreadyStarted);
            }
            let mut start_rng = Rng::new(*seed);
            let events = start_game(*player_count, *seed, &mut start_rng)?;
            *rng = start_rng;
            Ok(events)
        }
        _ => {
            if !state.started {
                return Err(Reject::NotStarted);
            }
            if matches!(state.phase, Phase::GameOver { .. }) {
                return Err(Reject::GameOver);
            }
            if !legal_commands(state).iter().any(|c| c == command) {
                return Err(Reject::Illegal);
            }
            apply_legal(state, command, rng)
        }
    }
}

fn start_game(player_count: u8, seed: u64, rng: &mut Rng) -> Result<Vec<DomainEvent>, Reject> {
    if !(2..=6).contains(&player_count) {
        return Err(Reject::BadPlayerCount(player_count));
    }
    let mut deck = standard_deck();
    rng.shuffle(&mut deck);

    let mut players = Vec::new();
    for i in 0..player_count {
        let coins = if player_count == 2 {
            if i == 0 {
                1
            } else {
                2
            }
        } else {
            STARTING_COINS
        };
        let influence = vec![deck.remove(0), deck.remove(0)];
        players.push(Player {
            id: PlayerId(i),
            coins,
            influence,
            revealed: Vec::new(),
            eliminated: false,
        });
    }
    let paid: u16 = players.iter().map(|p| p.coins).sum();
    let treasury = BANK - paid;

    let mut events = vec![DomainEvent::GameStarted {
        seed,
        bank: BANK,
        treasury,
        players,
        deck,
    }];
    events.push(DomainEvent::TurnStarted {
        turn: 1,
        actor: PlayerId(0),
    });
    events.push(DomainEvent::PhaseEntered {
        phase: Phase::AwaitAction { actor: PlayerId(0) },
    });
    Ok(events)
}

fn apply_legal(
    state: &GameState,
    command: &Command,
    rng: &mut Rng,
) -> Result<Vec<DomainEvent>, Reject> {
    let mut scratch = state.clone();
    let mut events = Vec::new();
    match command {
        Command::Start { .. } => unreachable!(),
        Command::Act { player, action } => {
            emit_action(&mut scratch, &mut events, *player, *action, rng)?
        }
        Command::Pass { player } => emit_pass(&mut scratch, &mut events, *player, rng)?,
        Command::Challenge { player } => emit_challenge(&mut scratch, &mut events, *player)?,
        Command::Block { player, claim } => emit_block(&mut scratch, &mut events, *player, *claim)?,
        Command::Prove { player, card } => {
            emit_prove(&mut scratch, &mut events, *player, *card, rng)?
        }
        Command::Concede { player } => emit_concede(&mut scratch, &mut events, *player, rng)?,
        Command::Reveal { player, card } => {
            emit_reveal(&mut scratch, &mut events, *player, *card, rng)?
        }
        Command::ReturnCards { player, cards } => {
            emit_return(&mut scratch, &mut events, *player, *cards, rng)?
        }
    }
    Ok(events)
}

fn emit_action(
    scratch: &mut GameState,
    events: &mut Vec<DomainEvent>,
    actor: PlayerId,
    action: Action,
    rng: &mut Rng,
) -> Result<(), Reject> {
    push(
        scratch,
        events,
        DomainEvent::ActionDeclared { actor, action },
    )?;
    let cost = action.cost();
    if cost > 0 {
        push(
            scratch,
            events,
            DomainEvent::CoinsPaid {
                player: actor,
                amount: cost,
            },
        )?;
    }
    if let Some(claim) = action.claim() {
        open_challenge(
            scratch,
            events,
            actor,
            action,
            actor,
            claim,
            ClaimSource::Action,
        )?;
        return Ok(());
    }
    if matches!(action, Action::ForeignAid) {
        open_block(scratch, events, actor, action, rng)?;
        return Ok(());
    }
    resolve_action(scratch, events, rng)
}

fn emit_pass(
    scratch: &mut GameState,
    events: &mut Vec<DomainEvent>,
    player: PlayerId,
    rng: &mut Rng,
) -> Result<(), Reject> {
    push(scratch, events, DomainEvent::PlayerPassed { player })?;
    match scratch.phase.clone() {
        Phase::AwaitChallenge {
            actor,
            action,
            claimant,
            claim,
            source,
            mut pending,
        } => {
            pending.remove(0);
            if pending.is_empty() {
                close_challenge_window(scratch, events, actor, action, source, rng)?;
            } else {
                enter(
                    scratch,
                    events,
                    Phase::AwaitChallenge {
                        actor,
                        action,
                        claimant,
                        claim,
                        source,
                        pending,
                    },
                )?;
            }
        }
        Phase::AwaitBlock {
            actor,
            action,
            mut pending,
        } => {
            pending.remove(0);
            if pending.is_empty() {
                resolve_action(scratch, events, rng)?;
            } else {
                enter(
                    scratch,
                    events,
                    Phase::AwaitBlock {
                        actor,
                        action,
                        pending,
                    },
                )?;
            }
        }
        _ => return Err(Reject::Illegal),
    }
    Ok(())
}

fn emit_challenge(
    scratch: &mut GameState,
    events: &mut Vec<DomainEvent>,
    challenger: PlayerId,
) -> Result<(), Reject> {
    let Phase::AwaitChallenge {
        actor,
        action,
        claimant,
        claim,
        source,
        ..
    } = scratch.phase.clone()
    else {
        return Err(Reject::Illegal);
    };
    push(
        scratch,
        events,
        DomainEvent::ChallengeDeclared {
            challenger,
            claimant,
            claim,
        },
    )?;
    enter(
        scratch,
        events,
        Phase::AwaitProve {
            actor,
            action,
            claimant,
            claim,
            source,
            challenger,
        },
    )
}

fn emit_block(
    scratch: &mut GameState,
    events: &mut Vec<DomainEvent>,
    blocker: PlayerId,
    claim: Role,
) -> Result<(), Reject> {
    let Phase::AwaitBlock { actor, action, .. } = scratch.phase.clone() else {
        return Err(Reject::Illegal);
    };
    push(
        scratch,
        events,
        DomainEvent::BlockDeclared { blocker, claim },
    )?;
    open_challenge(
        scratch,
        events,
        actor,
        action,
        blocker,
        claim,
        ClaimSource::Block,
    )
}

fn emit_prove(
    scratch: &mut GameState,
    events: &mut Vec<DomainEvent>,
    player: PlayerId,
    card_id: CardId,
    rng: &mut Rng,
) -> Result<(), Reject> {
    let Phase::AwaitProve {
        claimant,
        claim,
        challenger,
        source,
        actor,
        action,
    } = scratch.phase.clone()
    else {
        return Err(Reject::Illegal);
    };
    if player != claimant {
        return Err(Reject::Illegal);
    }
    let card = scratch
        .player(claimant)
        .and_then(|p| p.influence.iter().copied().find(|c| c.id == card_id))
        .ok_or(Reject::MissingCard(claimant, card_id))?;
    if card.role != claim {
        return Err(Reject::Illegal);
    }
    push(scratch, events, DomainEvent::ClaimProved { claimant, card })?;
    let mut deck = scratch.deck.clone();
    rng.shuffle(&mut deck);
    push(scratch, events, DomainEvent::DeckReplaced { deck })?;
    let drawn = *scratch.deck.first().ok_or(Reject::Illegal)?;
    push(
        scratch,
        events,
        DomainEvent::CardDrawn {
            player: claimant,
            card: drawn,
        },
    )?;
    let _ = (actor, action);
    force_or_prompt_loss(
        scratch,
        events,
        challenger,
        Resume::ClaimStands { source },
        rng,
    )
}

fn emit_concede(
    scratch: &mut GameState,
    events: &mut Vec<DomainEvent>,
    player: PlayerId,
    rng: &mut Rng,
) -> Result<(), Reject> {
    let Phase::AwaitProve {
        claimant,
        source,
        action,
        ..
    } = scratch.phase.clone()
    else {
        return Err(Reject::Illegal);
    };
    if player != claimant {
        return Err(Reject::Illegal);
    }
    push(scratch, events, DomainEvent::ClaimConceded { claimant })?;
    let resume = match source {
        ClaimSource::Action => Resume::CancelAction {
            refund: action.cost(),
        },
        ClaimSource::Block => Resume::BlockFailed,
    };
    force_or_prompt_loss(scratch, events, claimant, resume, rng)
}

fn emit_reveal(
    scratch: &mut GameState,
    events: &mut Vec<DomainEvent>,
    player: PlayerId,
    card_id: CardId,
    rng: &mut Rng,
) -> Result<(), Reject> {
    let Phase::AwaitLoseInfluence {
        player: expected,
        resume,
    } = scratch.phase.clone()
    else {
        return Err(Reject::Illegal);
    };
    if player != expected {
        return Err(Reject::Illegal);
    }
    lose_card(scratch, events, player, card_id)?;
    continue_after_loss(scratch, events, resume, rng)
}

fn emit_return(
    scratch: &mut GameState,
    events: &mut Vec<DomainEvent>,
    player: PlayerId,
    cards: [CardId; 2],
    rng: &mut Rng,
) -> Result<(), Reject> {
    let Phase::AwaitExchange { actor, pool } = scratch.phase.clone() else {
        return Err(Reject::Illegal);
    };
    if player != actor {
        return Err(Reject::Illegal);
    }
    let mut returned = Vec::new();
    let mut kept = Vec::new();
    for card in &pool {
        if cards.contains(&card.id) {
            returned.push(*card);
        } else {
            kept.push(*card);
        }
    }
    if returned.len() != 2 {
        return Err(Reject::Illegal);
    }
    push(
        scratch,
        events,
        DomainEvent::ExchangeResolved {
            player,
            kept,
            returned,
        },
    )?;
    finish_turn(scratch, events, rng)
}

fn close_challenge_window(
    scratch: &mut GameState,
    events: &mut Vec<DomainEvent>,
    actor: PlayerId,
    action: Action,
    source: ClaimSource,
    rng: &mut Rng,
) -> Result<(), Reject> {
    match source {
        ClaimSource::Action => {
            if can_be_blocked(action) {
                open_block(scratch, events, actor, action, rng)
            } else {
                resolve_action(scratch, events, rng)
            }
        }
        ClaimSource::Block => {
            push(
                scratch,
                events,
                DomainEvent::ActionCancelled {
                    reason: "blocked".into(),
                },
            )?;
            finish_turn(scratch, events, rng)
        }
    }
}

fn open_challenge(
    scratch: &mut GameState,
    events: &mut Vec<DomainEvent>,
    actor: PlayerId,
    action: Action,
    claimant: PlayerId,
    claim: Role,
    source: ClaimSource,
) -> Result<(), Reject> {
    let pending = scratch.responders_after(claimant);
    push(
        scratch,
        events,
        DomainEvent::ChallengeOpened {
            claimant,
            claim,
            source,
        },
    )?;
    enter(
        scratch,
        events,
        Phase::AwaitChallenge {
            actor,
            action,
            claimant,
            claim,
            source,
            pending,
        },
    )
}

fn open_block(
    scratch: &mut GameState,
    events: &mut Vec<DomainEvent>,
    actor: PlayerId,
    action: Action,
    rng: &mut Rng,
) -> Result<(), Reject> {
    let pending = block_responders(scratch, actor, action);
    push(scratch, events, DomainEvent::BlockOpened { action })?;
    if pending.is_empty() {
        return resolve_action(scratch, events, rng);
    }
    enter(
        scratch,
        events,
        Phase::AwaitBlock {
            actor,
            action,
            pending,
        },
    )
}

fn resolve_action(
    scratch: &mut GameState,
    events: &mut Vec<DomainEvent>,
    rng: &mut Rng,
) -> Result<(), Reject> {
    let pending = scratch.pending.clone().ok_or(Reject::Illegal)?;
    let actor = pending.actor;
    let action = pending.action;
    match action {
        Action::Income => {
            let amount = scratch.treasury.min(1);
            push(
                scratch,
                events,
                DomainEvent::CoinsMoved {
                    from: CoinLoc::Treasury,
                    to: CoinLoc::Player(actor),
                    amount,
                },
            )?;
        }
        Action::ForeignAid => {
            let amount = scratch.treasury.min(2);
            push(
                scratch,
                events,
                DomainEvent::CoinsMoved {
                    from: CoinLoc::Treasury,
                    to: CoinLoc::Player(actor),
                    amount,
                },
            )?;
        }
        Action::Tax => {
            let amount = scratch.treasury.min(3);
            push(
                scratch,
                events,
                DomainEvent::CoinsMoved {
                    from: CoinLoc::Treasury,
                    to: CoinLoc::Player(actor),
                    amount,
                },
            )?;
        }
        Action::Steal { target } => {
            if scratch.player(target).map(|p| p.living()).unwrap_or(false) {
                let amount = scratch.player(target).unwrap().coins.min(2);
                push(
                    scratch,
                    events,
                    DomainEvent::CoinsMoved {
                        from: CoinLoc::Player(target),
                        to: CoinLoc::Player(actor),
                        amount,
                    },
                )?;
            }
        }
        Action::Coup { target } | Action::Assassinate { target } => {
            if scratch.player(target).map(|p| p.living()).unwrap_or(false) {
                push(scratch, events, DomainEvent::ActionResolved { action })?;
                return force_or_prompt_loss(scratch, events, target, Resume::FinishAction, rng);
            }
        }
        Action::Exchange => {
            let draw_n = scratch.deck.len().min(2);
            let drawn: Vec<Card> = scratch.deck.iter().copied().take(draw_n).collect();
            push(
                scratch,
                events,
                DomainEvent::ExchangeTaken {
                    player: actor,
                    drawn: drawn.clone(),
                },
            )?;
            let pool = scratch.holding.clone();
            push(scratch, events, DomainEvent::ActionResolved { action })?;
            return enter(scratch, events, Phase::AwaitExchange { actor, pool });
        }
    }
    push(scratch, events, DomainEvent::ActionResolved { action })?;
    finish_turn(scratch, events, rng)
}

fn force_or_prompt_loss(
    scratch: &mut GameState,
    events: &mut Vec<DomainEvent>,
    player: PlayerId,
    resume: Resume,
    rng: &mut Rng,
) -> Result<(), Reject> {
    let influence = scratch
        .player(player)
        .map(|p| p.influence.clone())
        .unwrap_or_default();
    if influence.is_empty() {
        return continue_after_loss(scratch, events, resume, rng);
    }
    if influence.len() == 1 {
        lose_card(scratch, events, player, influence[0].id)?;
        return continue_after_loss(scratch, events, resume, rng);
    }
    enter(
        scratch,
        events,
        Phase::AwaitLoseInfluence { player, resume },
    )
}

fn lose_card(
    scratch: &mut GameState,
    events: &mut Vec<DomainEvent>,
    player: PlayerId,
    card_id: CardId,
) -> Result<(), Reject> {
    let card = scratch
        .player(player)
        .and_then(|p| p.influence.iter().copied().find(|c| c.id == card_id))
        .ok_or(Reject::MissingCard(player, card_id))?;
    push(scratch, events, DomainEvent::InfluenceLost { player, card })?;
    let remaining = scratch
        .player(player)
        .map(|p| p.influence.len())
        .unwrap_or(0);
    if remaining == 0 {
        let coins = scratch.player(player).map(|p| p.coins).unwrap_or(0);
        push(
            scratch,
            events,
            DomainEvent::PlayerEliminated {
                player,
                coins_returned: coins,
            },
        )?;
    }
    Ok(())
}

fn continue_after_loss(
    scratch: &mut GameState,
    events: &mut Vec<DomainEvent>,
    resume: Resume,
    rng: &mut Rng,
) -> Result<(), Reject> {
    if scratch.living_count() <= 1 {
        return end_game(scratch, events);
    }
    match resume {
        Resume::FinishAction => finish_turn(scratch, events, rng),
        Resume::CancelAction { refund } => {
            if refund > 0 {
                let actor = scratch
                    .pending
                    .as_ref()
                    .map(|p| p.actor)
                    .ok_or(Reject::Illegal)?;
                if scratch.player(actor).map(|p| p.living()).unwrap_or(false) {
                    push(
                        scratch,
                        events,
                        DomainEvent::CoinsMoved {
                            from: CoinLoc::Treasury,
                            to: CoinLoc::Player(actor),
                            amount: refund,
                        },
                    )?;
                }
            }
            push(
                scratch,
                events,
                DomainEvent::ActionCancelled {
                    reason: "claim failed".into(),
                },
            )?;
            finish_turn(scratch, events, rng)
        }
        Resume::ClaimStands { source } => {
            let pending = scratch.pending.clone().ok_or(Reject::Illegal)?;
            match source {
                ClaimSource::Block => {
                    push(
                        scratch,
                        events,
                        DomainEvent::ActionCancelled {
                            reason: "blocked".into(),
                        },
                    )?;
                    finish_turn(scratch, events, rng)
                }
                ClaimSource::Action => {
                    if can_be_blocked(pending.action) {
                        open_block(scratch, events, pending.actor, pending.action, rng)
                    } else {
                        resolve_action(scratch, events, rng)
                    }
                }
            }
        }
        Resume::BlockFailed => resolve_action(scratch, events, rng),
    }
}

fn finish_turn(
    scratch: &mut GameState,
    events: &mut Vec<DomainEvent>,
    _rng: &mut Rng,
) -> Result<(), Reject> {
    if scratch.living_count() <= 1 {
        return end_game(scratch, events);
    }
    let current = scratch
        .pending
        .as_ref()
        .map(|p| p.actor)
        .or(match scratch.phase {
            Phase::AwaitAction { actor } => Some(actor),
            Phase::AwaitExchange { actor, .. } => Some(actor),
            _ => None,
        })
        .unwrap_or(PlayerId(0));
    let next = scratch.next_living_after(current).ok_or(Reject::Illegal)?;
    let turn = scratch.turn + 1;
    push(
        scratch,
        events,
        DomainEvent::TurnStarted { turn, actor: next },
    )?;
    enter(scratch, events, Phase::AwaitAction { actor: next })
}

fn end_game(scratch: &mut GameState, events: &mut Vec<DomainEvent>) -> Result<(), Reject> {
    let winner = scratch
        .living_ids()
        .into_iter()
        .next()
        .ok_or(Reject::Illegal)?;
    push(scratch, events, DomainEvent::GameEnded { winner })?;
    enter(scratch, events, Phase::GameOver { winner })
}

fn enter(
    scratch: &mut GameState,
    events: &mut Vec<DomainEvent>,
    phase: Phase,
) -> Result<(), Reject> {
    push(scratch, events, DomainEvent::PhaseEntered { phase })
}

fn push(
    scratch: &mut GameState,
    events: &mut Vec<DomainEvent>,
    event: DomainEvent,
) -> Result<(), Reject> {
    *scratch = apply_event(scratch.clone(), &event).map_err(|_| Reject::Illegal)?;
    events.push(event);
    Ok(())
}

fn legal_actions(state: &GameState, actor: PlayerId) -> Vec<Command> {
    let Some(player) = state.player(actor) else {
        return Vec::new();
    };
    let opponents: Vec<PlayerId> = state
        .living_ids()
        .into_iter()
        .filter(|id| *id != actor)
        .collect();
    let mut actions = Vec::new();
    if player.coins >= 10 {
        for target in opponents {
            actions.push(Action::Coup { target });
        }
    } else {
        actions.push(Action::Income);
        actions.push(Action::ForeignAid);
        actions.push(Action::Tax);
        actions.push(Action::Exchange);
        if player.coins >= 7 {
            for target in &opponents {
                actions.push(Action::Coup { target: *target });
            }
        }
        if player.coins >= 3 {
            for target in &opponents {
                actions.push(Action::Assassinate { target: *target });
            }
        }
        for target in opponents {
            actions.push(Action::Steal { target });
        }
    }
    actions
        .into_iter()
        .map(|action| Command::Act {
            player: actor,
            action,
        })
        .collect()
}

fn can_be_blocked(action: Action) -> bool {
    matches!(
        action,
        Action::ForeignAid | Action::Steal { .. } | Action::Assassinate { .. }
    )
}

fn block_claims(action: Action) -> Vec<Role> {
    match action {
        Action::ForeignAid => vec![Role::Duke],
        Action::Steal { .. } => vec![Role::Captain, Role::Ambassador],
        Action::Assassinate { .. } => vec![Role::Contessa],
        _ => Vec::new(),
    }
}

fn block_responders(state: &GameState, actor: PlayerId, action: Action) -> Vec<PlayerId> {
    match action {
        Action::ForeignAid => state.responders_after(actor),
        Action::Steal { target } | Action::Assassinate { target } => {
            if state.player(target).map(|p| p.living()).unwrap_or(false) {
                vec![target]
            } else {
                Vec::new()
            }
        }
        _ => Vec::new(),
    }
}

fn exchange_returns(actor: PlayerId, pool: &[Card]) -> Vec<Command> {
    let mut ids: Vec<CardId> = pool.iter().map(|c| c.id).collect();
    ids.sort();
    let mut cmds = Vec::new();
    for i in 0..ids.len() {
        for j in (i + 1)..ids.len() {
            cmds.push(Command::ReturnCards {
                player: actor,
                cards: [ids[i], ids[j]],
            });
        }
    }
    cmds
}

fn standard_deck() -> Vec<Card> {
    let mut deck = Vec::with_capacity(DECK_SIZE);
    let mut id = 0u8;
    for role in Role::ALL {
        for _ in 0..3 {
            deck.push(Card {
                id: CardId(id),
                role,
            });
            id += 1;
        }
    }
    deck
}
