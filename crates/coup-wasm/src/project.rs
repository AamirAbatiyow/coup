use crate::query::get_player;
use crate::types::{
    GameState, PlayerId, ProjectedCard, ProjectedPhase, ProjectedPlayer, ProjectedState,
};

fn visible_card(card: &crate::types::Card) -> ProjectedCard {
    ProjectedCard::Visible {
        id: card.id.clone(),
        role: card.role,
    }
}

fn hidden_card() -> ProjectedCard {
    ProjectedCard::Hidden
}

pub fn project_state_for_player(state: &GameState, viewer: &PlayerId) -> ProjectedState {
    let players = state
        .players
        .iter()
        .map(|player| {
            let own = player.id == *viewer;
            ProjectedPlayer {
                id: player.id.clone(),
                coins: player.coins,
                influence_count: player.influences.len(),
                influences: player
                    .influences
                    .iter()
                    .map(|card| {
                        if own {
                            visible_card(card)
                        } else {
                            hidden_card()
                        }
                    })
                    .collect(),
                revealed: player.revealed.clone(),
                eliminated: !player.is_alive(),
            }
        })
        .collect();

    let phase = match &state.phase {
        crate::types::Phase::AwaitAction { actor } => ProjectedPhase::AwaitAction {
            actor: actor.clone(),
        },
        crate::types::Phase::AwaitActionChallenge {
            actor,
            action,
            claimed_role,
            pending,
        } => ProjectedPhase::AwaitActionChallenge {
            actor: actor.clone(),
            action: action.clone(),
            claimed_role: *claimed_role,
            pending: pending.clone(),
        },
        crate::types::Phase::AwaitProve {
            claimant,
            challenger,
            claimed_role,
            source,
            action,
            actor,
        } => ProjectedPhase::AwaitProve {
            claimant: claimant.clone(),
            challenger: challenger.clone(),
            claimed_role: *claimed_role,
            source: *source,
            action: action.clone(),
            actor: actor.clone(),
        },
        crate::types::Phase::AwaitBlock {
            actor,
            action,
            pending,
        } => ProjectedPhase::AwaitBlock {
            actor: actor.clone(),
            action: action.clone(),
            pending: pending.clone(),
        },
        crate::types::Phase::AwaitBlockChallenge {
            actor,
            action,
            blocker,
            claimed_role,
            pending,
        } => ProjectedPhase::AwaitBlockChallenge {
            actor: actor.clone(),
            action: action.clone(),
            blocker: blocker.clone(),
            claimed_role: *claimed_role,
            pending: pending.clone(),
        },
        crate::types::Phase::AwaitLoseInfluence {
            actor,
            player,
            then,
        } => ProjectedPhase::AwaitLoseInfluence {
            actor: actor.clone(),
            player: player.clone(),
            then: then.clone(),
        },
        crate::types::Phase::AwaitExchange { actor, drawn } => {
            let own = actor == viewer;
            ProjectedPhase::AwaitExchange {
                actor: actor.clone(),
                drawn: drawn
                    .iter()
                    .map(|card| {
                        if own {
                            visible_card(card)
                        } else {
                            hidden_card()
                        }
                    })
                    .collect(),
                drawn_count: drawn.len(),
            }
        }
        crate::types::Phase::GameOver { winner } => ProjectedPhase::GameOver {
            winner: winner.clone(),
        },
    };

    let _ = get_player(state, viewer);
    ProjectedState {
        players,
        deck_count: state.deck.len(),
        treasury: state.treasury,
        bank: state.bank,
        phase,
        actor: state.actor.clone(),
        turn: state.turn,
    }
}

pub fn hidden_card_ids_for_viewer(state: &GameState, viewer: &PlayerId) -> Vec<String> {
    let mut hidden = Vec::new();
    for card in &state.deck {
        hidden.push(card.id.0.clone());
    }
    for player in &state.players {
        if player.id == *viewer {
            continue;
        }
        for card in &player.influences {
            hidden.push(card.id.0.clone());
        }
    }
    if let crate::types::Phase::AwaitExchange { actor, drawn } = &state.phase {
        if actor != viewer {
            for card in drawn {
                hidden.push(card.id.0.clone());
            }
        }
    }
    hidden
}

pub fn view_from_projected(projected: &ProjectedState) -> crate::types::TableView {
    use crate::types::{TablePhase, TablePlayer, TableView};

    let players = projected
        .players
        .iter()
        .map(|player| {
            let visible: Option<Vec<crate::types::Card>> = player
                .influences
                .iter()
                .map(|card| match card {
                    ProjectedCard::Visible { id, role } => Some(crate::types::Card {
                        id: id.clone(),
                        role: *role,
                    }),
                    ProjectedCard::Hidden => None,
                })
                .collect();
            TablePlayer {
                id: player.id.clone(),
                coins: player.coins,
                influences: visible,
                influence_count: player.influence_count,
                revealed: player.revealed.clone(),
            }
        })
        .collect();

    let phase = match &projected.phase {
        ProjectedPhase::AwaitAction { actor } => TablePhase::AwaitAction {
            actor: actor.clone(),
        },
        ProjectedPhase::AwaitActionChallenge {
            actor,
            action,
            claimed_role,
            pending,
        } => TablePhase::AwaitActionChallenge {
            actor: actor.clone(),
            action: action.clone(),
            claimed_role: *claimed_role,
            pending: pending.clone(),
        },
        ProjectedPhase::AwaitProve {
            claimant,
            challenger,
            claimed_role,
            source,
            action,
            actor,
        } => TablePhase::AwaitProve {
            claimant: claimant.clone(),
            challenger: challenger.clone(),
            claimed_role: *claimed_role,
            source: *source,
            action: action.clone(),
            actor: actor.clone(),
        },
        ProjectedPhase::AwaitBlock {
            actor,
            action,
            pending,
        } => TablePhase::AwaitBlock {
            actor: actor.clone(),
            action: action.clone(),
            pending: pending.clone(),
        },
        ProjectedPhase::AwaitBlockChallenge {
            actor,
            action,
            blocker,
            claimed_role,
            pending,
        } => TablePhase::AwaitBlockChallenge {
            actor: actor.clone(),
            action: action.clone(),
            blocker: blocker.clone(),
            claimed_role: *claimed_role,
            pending: pending.clone(),
        },
        ProjectedPhase::AwaitLoseInfluence {
            actor,
            player,
            then,
        } => TablePhase::AwaitLoseInfluence {
            actor: actor.clone(),
            player: player.clone(),
            then: then.clone(),
        },
        ProjectedPhase::AwaitExchange {
            actor,
            drawn,
            drawn_count,
        } => {
            let visible: Option<Vec<crate::types::Card>> = drawn
                .iter()
                .map(|card| match card {
                    ProjectedCard::Visible { id, role } => Some(crate::types::Card {
                        id: id.clone(),
                        role: *role,
                    }),
                    ProjectedCard::Hidden => None,
                })
                .collect();
            TablePhase::AwaitExchange {
                actor: actor.clone(),
                drawn: visible,
                drawn_count: *drawn_count,
            }
        }
        ProjectedPhase::GameOver { winner } => TablePhase::GameOver {
            winner: winner.clone(),
        },
    };

    TableView {
        players,
        phase,
        actor: projected.actor.clone(),
    }
}
