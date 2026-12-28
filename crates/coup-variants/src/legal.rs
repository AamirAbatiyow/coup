use crate::command::Command;
use crate::ids::PlayerId;
use crate::phase::Phase;
use crate::query::{living_opponents, must_coup};
use crate::role::CourtRoles;
use crate::state::GameState;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LegalMove {
    pub player: PlayerId,
    pub command: Command,
}

pub fn legal_moves(state: &GameState) -> Vec<LegalMove> {
    match &state.phase {
        Phase::GameOver { .. } => Vec::new(),
        Phase::Draft(draft) => draft
            .sets
            .get(draft.next.index())
            .map(|set| {
                (0..set.len())
                    .map(|index| LegalMove {
                        player: draft.next,
                        command: Command::DraftPick { index },
                    })
                    .collect()
            })
            .unwrap_or_default(),
        Phase::AwaitAction { actor } => action_moves(state, *actor),
        Phase::AwaitActionChallenge { pending, .. }
        | Phase::AwaitBlockChallenge { pending, .. } => {
            let mut moves = Vec::new();
            for player in pending {
                moves.push(LegalMove {
                    player: *player,
                    command: Command::Pass,
                });
                moves.push(LegalMove {
                    player: *player,
                    command: Command::Challenge,
                });
            }
            moves
        }
        Phase::AwaitProve {
            claimant,
            claimed_role,
            ..
        } => {
            let mut moves = vec![LegalMove {
                player: *claimant,
                command: Command::Concede,
            }];
            if let Some(player) = state.player(*claimant) {
                for (index, card) in player.influences.iter().enumerate() {
                    if card.role == *claimed_role {
                        moves.push(LegalMove {
                            player: *claimant,
                            command: Command::Prove {
                                influence_index: index,
                            },
                        });
                    }
                }
            }
            moves
        }
        Phase::AwaitBlock {
            action, pending, ..
        } => {
            let roles = crate::query::block_roles(state.config.court(), action);
            let mut moves = Vec::new();
            for player in pending {
                moves.push(LegalMove {
                    player: *player,
                    command: Command::Pass,
                });
                for role in roles {
                    moves.push(LegalMove {
                        player: *player,
                        command: Command::Block { role: *role },
                    });
                }
            }
            moves
        }
        Phase::AwaitLoseInfluence { player, .. } => state
            .player(*player)
            .map(|p| {
                (0..p.influences.len())
                    .map(|index| LegalMove {
                        player: *player,
                        command: Command::Reveal {
                            influence_index: index,
                        },
                    })
                    .collect()
            })
            .unwrap_or_default(),
        Phase::AwaitAmbassadorExchange { actor, drawn } => {
            exchange_returns(state, *actor, drawn, 2)
        }
        Phase::AwaitInquisitorExchange { actor, drawn } => {
            exchange_returns(state, *actor, std::slice::from_ref(drawn), 1)
        }
        Phase::AwaitExamineShow { target, .. } => state
            .player(*target)
            .map(|p| {
                (0..p.influences.len())
                    .map(|index| LegalMove {
                        player: *target,
                        command: Command::ShowInfluence {
                            influence_index: index,
                        },
                    })
                    .collect()
            })
            .unwrap_or_default(),
        Phase::AwaitExamineDecision { actor, .. } => {
            let mut moves = vec![LegalMove {
                player: *actor,
                command: Command::ExamineKeep,
            }];
            if !state.deck.is_empty() {
                moves.push(LegalMove {
                    player: *actor,
                    command: Command::ExamineForceSwap,
                });
            }
            moves
        }
    }
}

pub fn has_legal_move(state: &GameState) -> bool {
    !legal_moves(state).is_empty()
}

fn action_moves(state: &GameState, actor: PlayerId) -> Vec<LegalMove> {
    let Some(player) = state.player(actor) else {
        return Vec::new();
    };
    if !player.living() {
        return Vec::new();
    }
    let opponents = living_opponents(state, actor);
    if must_coup(state, actor) {
        return opponents
            .into_iter()
            .map(|target| LegalMove {
                player: actor,
                command: Command::Coup { target },
            })
            .collect();
    }

    let mut moves = vec![
        LegalMove {
            player: actor,
            command: Command::Income,
        },
        LegalMove {
            player: actor,
            command: Command::ForeignAid,
        },
        LegalMove {
            player: actor,
            command: Command::Tax,
        },
    ];

    match state.config.court() {
        CourtRoles::Ambassador => {
            if state.deck.len() >= 2 {
                moves.push(LegalMove {
                    player: actor,
                    command: Command::Exchange,
                });
            }
        }
        CourtRoles::Inquisitor => {
            if !state.deck.is_empty() {
                moves.push(LegalMove {
                    player: actor,
                    command: Command::InquisitorExchange,
                });
            }
            for target in &opponents {
                moves.push(LegalMove {
                    player: actor,
                    command: Command::Examine { target: *target },
                });
            }
        }
    }

    if player.coins >= state.config.coup().cost {
        for target in &opponents {
            moves.push(LegalMove {
                player: actor,
                command: Command::Coup { target: *target },
            });
        }
    }
    if player.coins.get() >= 3 {
        for target in &opponents {
            moves.push(LegalMove {
                player: actor,
                command: Command::Assassinate { target: *target },
            });
        }
    }
    for target in opponents {
        moves.push(LegalMove {
            player: actor,
            command: Command::Steal { target },
        });
    }
    moves
}

fn exchange_returns(
    state: &GameState,
    actor: PlayerId,
    drawn: &[crate::card::Card],
    count: usize,
) -> Vec<LegalMove> {
    let Some(player) = state.player(actor) else {
        return Vec::new();
    };
    let mut pool: Vec<_> = player.influences.iter().map(|card| card.id).collect();
    pool.extend(drawn.iter().map(|card| card.id));
    combinations(&pool, count)
        .into_iter()
        .map(|card_ids| LegalMove {
            player: actor,
            command: Command::ReturnCards { card_ids },
        })
        .collect()
}

fn combinations(ids: &[crate::ids::CardId], count: usize) -> Vec<Vec<crate::ids::CardId>> {
    let mut out = Vec::new();
    let mut current = Vec::new();
    combine(ids, count, 0, &mut current, &mut out);
    out
}

fn combine(
    ids: &[crate::ids::CardId],
    count: usize,
    start: usize,
    current: &mut Vec<crate::ids::CardId>,
    out: &mut Vec<Vec<crate::ids::CardId>>,
) {
    if current.len() == count {
        out.push(current.clone());
        return;
    }
    for index in start..ids.len() {
        if let Some(id) = ids.get(index) {
            current.push(*id);
            combine(ids, count, index + 1, current, out);
            current.pop();
        }
    }
}
