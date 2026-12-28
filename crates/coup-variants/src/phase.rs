use crate::card::Card;
use crate::command::Action;
use crate::ids::PlayerId;
use crate::role::Role;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChallengeSource {
    Action,
    Block,
}

/// What the engine does after a required influence loss.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Continuation {
    EndTurn,
    OpenBlockOrResolve { action: Action, actor: PlayerId },
    ResolveAction { action: Action, actor: PlayerId },
    CancelAction { action: Action, actor: PlayerId },
    BlockSucceeded,
    AfterFailedBlockChallenge { action: Action, actor: PlayerId },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DraftState {
    pub sets: Vec<Vec<Card>>,
    pub third: Vec<Card>,
    pub picks: Vec<Option<Card>>,
    pub next: PlayerId,
}

/// Game phase. Each variant carries only the fields that phase needs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Phase {
    Draft(DraftState),
    AwaitAction {
        actor: PlayerId,
    },
    AwaitActionChallenge {
        actor: PlayerId,
        action: Action,
        claimed_role: Role,
        pending: Vec<PlayerId>,
        responded: Vec<PlayerId>,
    },
    AwaitProve {
        claimant: PlayerId,
        challenger: PlayerId,
        claimed_role: Role,
        source: ChallengeSource,
        action: Action,
        actor: PlayerId,
    },
    AwaitBlock {
        actor: PlayerId,
        action: Action,
        pending: Vec<PlayerId>,
        responded: Vec<PlayerId>,
    },
    AwaitBlockChallenge {
        actor: PlayerId,
        action: Action,
        blocker: PlayerId,
        claimed_role: Role,
        pending: Vec<PlayerId>,
        responded: Vec<PlayerId>,
    },
    AwaitLoseInfluence {
        actor: PlayerId,
        player: PlayerId,
        then: Continuation,
    },
    AwaitAmbassadorExchange {
        actor: PlayerId,
        drawn: Vec<Card>,
    },
    AwaitInquisitorExchange {
        actor: PlayerId,
        drawn: Card,
    },
    AwaitExamineShow {
        actor: PlayerId,
        target: PlayerId,
    },
    AwaitExamineDecision {
        actor: PlayerId,
        target: PlayerId,
        shown: Card,
    },
    GameOver {
        winner: PlayerId,
    },
}

impl Phase {
    pub fn actor(&self) -> Option<PlayerId> {
        match self {
            Phase::Draft(draft) => Some(draft.next),
            Phase::AwaitAction { actor }
            | Phase::AwaitActionChallenge { actor, .. }
            | Phase::AwaitProve { actor, .. }
            | Phase::AwaitBlock { actor, .. }
            | Phase::AwaitBlockChallenge { actor, .. }
            | Phase::AwaitLoseInfluence { actor, .. }
            | Phase::AwaitAmbassadorExchange { actor, .. }
            | Phase::AwaitInquisitorExchange { actor, .. }
            | Phase::AwaitExamineShow { actor, .. }
            | Phase::AwaitExamineDecision { actor, .. } => Some(*actor),
            Phase::GameOver { .. } => None,
        }
    }

    pub fn is_response_window(&self) -> bool {
        matches!(
            self,
            Phase::AwaitActionChallenge { .. }
                | Phase::AwaitProve { .. }
                | Phase::AwaitBlock { .. }
                | Phase::AwaitBlockChallenge { .. }
                | Phase::AwaitLoseInfluence { .. }
                | Phase::AwaitAmbassadorExchange { .. }
                | Phase::AwaitInquisitorExchange { .. }
                | Phase::AwaitExamineShow { .. }
                | Phase::AwaitExamineDecision { .. }
                | Phase::Draft(_)
        )
    }
}
