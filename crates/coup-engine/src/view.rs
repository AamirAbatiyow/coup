use serde::{Deserialize, Serialize};

use crate::game::Game;
use crate::types::{Action, Phase, PlayerId, PublicPlayer, Role};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "kind"
)]
pub enum PublicPhase {
    AwaitAction {
        actor: String,
    },
    AwaitActionChallenge {
        actor: String,
        action: Action,
        claim: Role,
        pending: Vec<String>,
    },
    AwaitProve {
        claimant: String,
        claim: Role,
        challenger: String,
    },
    AwaitBlock {
        actor: String,
        action: Action,
        pending: Vec<String>,
        claims: Vec<Role>,
    },
    AwaitBlockChallenge {
        actor: String,
        action: Action,
        blocker: String,
        claim: Role,
        pending: Vec<String>,
    },
    AwaitLoseInfluence {
        player: String,
    },
    AwaitExchange {
        actor: String,
    },
    GameOver {
        winner: String,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "kind"
)]
pub enum LegalHint {
    Income,
    ForeignAid,
    Coup { targets: Vec<String> },
    Tax,
    Assassinate { targets: Vec<String> },
    Steal { targets: Vec<String> },
    Exchange,
    Pass,
    Challenge,
    Block { claims: Vec<Role> },
    Prove { card_indexes: Vec<usize> },
    Concede,
    LoseInfluence { card_indexes: Vec<usize> },
    ExchangeKeep { keep_count: usize, pool_size: usize },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrivateView {
    pub cards: Vec<Role>,
    pub revealed: Vec<Role>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exchange_pool: Option<Vec<Role>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerView {
    pub you: String,
    pub players: Vec<PublicPlayer>,
    pub phase: PublicPhase,
    pub deck_size: usize,
    pub treasury: u16,
    pub private: PrivateView,
    pub legal: Vec<LegalHint>,
}

pub fn project(game: &Game, viewer: PlayerId) -> PlayerView {
    let players = game
        .players
        .iter()
        .map(|p| PublicPlayer {
            id: p.id.wire(),
            coins: p.coins,
            influence: p.live_count(),
            revealed: p.revealed_roles(),
            alive: p.alive(),
        })
        .collect();

    let me = &game.players[viewer.index()];
    let exchange_pool = match &game.phase {
        Phase::AwaitExchange { actor, pool, .. } if *actor == viewer => Some(pool.clone()),
        _ => None,
    };

    PlayerView {
        you: viewer.wire(),
        players,
        phase: public_phase(game),
        deck_size: game.deck.len(),
        treasury: game.treasury,
        private: PrivateView {
            cards: me.hidden_roles(),
            revealed: me.revealed_roles(),
            exchange_pool,
        },
        legal: legal_hints(game, viewer),
    }
}

fn public_phase(game: &Game) -> PublicPhase {
    match &game.phase {
        Phase::AwaitAction { actor } => PublicPhase::AwaitAction {
            actor: actor.wire(),
        },
        Phase::AwaitActionChallenge {
            actor,
            action,
            claim,
            pending,
        } => PublicPhase::AwaitActionChallenge {
            actor: actor.wire(),
            action: action.clone(),
            claim: *claim,
            pending: pending.iter().map(|p| p.wire()).collect(),
        },
        Phase::AwaitProve {
            claimant,
            claim,
            challenger,
            ..
        } => PublicPhase::AwaitProve {
            claimant: claimant.wire(),
            claim: *claim,
            challenger: challenger.wire(),
        },
        Phase::AwaitBlock {
            actor,
            action,
            pending,
        } => PublicPhase::AwaitBlock {
            actor: actor.wire(),
            action: action.clone(),
            pending: pending.iter().map(|p| p.wire()).collect(),
            claims: block_claims(action),
        },
        Phase::AwaitBlockChallenge {
            actor,
            action,
            blocker,
            claim,
            pending,
        } => PublicPhase::AwaitBlockChallenge {
            actor: actor.wire(),
            action: action.clone(),
            blocker: blocker.wire(),
            claim: *claim,
            pending: pending.iter().map(|p| p.wire()).collect(),
        },
        Phase::AwaitLoseInfluence { player, .. } => PublicPhase::AwaitLoseInfluence {
            player: player.wire(),
        },
        Phase::AwaitExchange { actor, .. } => PublicPhase::AwaitExchange {
            actor: actor.wire(),
        },
        Phase::GameOver { winner } => PublicPhase::GameOver {
            winner: winner.wire(),
        },
    }
}

fn block_claims(action: &Action) -> Vec<Role> {
    match action {
        Action::ForeignAid => vec![Role::Duke],
        Action::Steal { .. } => vec![Role::Captain, Role::Ambassador],
        Action::Assassinate { .. } => vec![Role::Contessa],
        _ => vec![],
    }
}

fn living_targets(game: &Game, actor: PlayerId) -> Vec<String> {
    game.players
        .iter()
        .filter(|p| p.alive() && p.id != actor)
        .map(|p| p.id.wire())
        .collect()
}

fn legal_hints(game: &Game, viewer: PlayerId) -> Vec<LegalHint> {
    let mut out = Vec::new();
    match &game.phase {
        Phase::AwaitAction { actor } if *actor == viewer => {
            let coins = game.players[viewer.index()].coins;
            if coins >= 10 {
                out.push(LegalHint::Coup {
                    targets: living_targets(game, viewer),
                });
                return out;
            }
            out.push(LegalHint::Income);
            out.push(LegalHint::ForeignAid);
            out.push(LegalHint::Tax);
            out.push(LegalHint::Exchange);
            if coins >= 3 {
                out.push(LegalHint::Assassinate {
                    targets: living_targets(game, viewer),
                });
            }
            out.push(LegalHint::Steal {
                targets: living_targets(game, viewer),
            });
            if coins >= 7 {
                out.push(LegalHint::Coup {
                    targets: living_targets(game, viewer),
                });
            }
        }
        Phase::AwaitActionChallenge { pending, .. } if pending.contains(&viewer) => {
            out.push(LegalHint::Challenge);
            out.push(LegalHint::Pass);
        }
        Phase::AwaitProve {
            claimant, claim, ..
        } if *claimant == viewer => {
            let indexes: Vec<usize> = game.players[viewer.index()]
                .cards
                .iter()
                .enumerate()
                .filter(|(_, c)| !c.revealed && c.role == *claim)
                .map(|(i, _)| i)
                .collect();
            if !indexes.is_empty() {
                out.push(LegalHint::Prove {
                    card_indexes: indexes,
                });
            }
            out.push(LegalHint::Concede);
        }
        Phase::AwaitBlock {
            action, pending, ..
        } if pending.contains(&viewer) => {
            out.push(LegalHint::Block {
                claims: block_claims(action),
            });
            out.push(LegalHint::Pass);
        }
        Phase::AwaitBlockChallenge { pending, .. } if pending.contains(&viewer) => {
            out.push(LegalHint::Challenge);
            out.push(LegalHint::Pass);
        }
        Phase::AwaitLoseInfluence { player, .. } if *player == viewer => {
            let indexes: Vec<usize> = game.players[viewer.index()]
                .cards
                .iter()
                .enumerate()
                .filter(|(_, c)| !c.revealed)
                .map(|(i, _)| i)
                .collect();
            out.push(LegalHint::LoseInfluence {
                card_indexes: indexes,
            });
        }
        Phase::AwaitExchange { actor, pool, keep } if *actor == viewer => {
            out.push(LegalHint::ExchangeKeep {
                keep_count: *keep,
                pool_size: pool.len(),
            });
        }
        _ => {}
    }
    out
}
