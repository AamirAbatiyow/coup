use crate::command::Command;
use crate::error::ApplyError;
use crate::ids::PlayerId;
use crate::legal::legal_moves;
use crate::phase::Phase;
use crate::query::must_coup;
use crate::state::GameState;

/// Default command when a configured clock expires. Timers never invent illegal moves.
pub fn timeout_command(state: &GameState, player: PlayerId) -> Result<Command, ApplyError> {
    match &state.phase {
        Phase::AwaitAction { actor } if *actor == player => {
            if must_coup(state, player) {
                legal_moves(state)
                    .into_iter()
                    .find(|mv| mv.player == player)
                    .map(|mv| mv.command)
                    .ok_or(ApplyError::MustCoup)
            } else {
                Ok(Command::Income)
            }
        }
        Phase::AwaitActionChallenge { pending, .. } | Phase::AwaitBlock { pending, .. }
            if pending.contains(&player) =>
        {
            Ok(Command::Pass)
        }
        Phase::AwaitBlockChallenge { pending, .. } if pending.contains(&player) => {
            Ok(Command::Pass)
        }
        Phase::AwaitProve { claimant, .. } if *claimant == player => Ok(Command::Concede),
        Phase::AwaitLoseInfluence { player: loser, .. } if *loser == player => {
            Ok(Command::Reveal { influence_index: 0 })
        }
        Phase::AwaitAmbassadorExchange { actor, .. }
        | Phase::AwaitInquisitorExchange { actor, .. }
            if *actor == player =>
        {
            legal_moves(state)
                .into_iter()
                .find(|mv| mv.player == player)
                .map(|mv| mv.command)
                .ok_or(ApplyError::WrongPhase)
        }
        Phase::AwaitExamineShow { target, .. } if *target == player => {
            Ok(Command::ShowInfluence { influence_index: 0 })
        }
        Phase::AwaitExamineDecision { actor, .. } if *actor == player => Ok(Command::ExamineKeep),
        Phase::Draft(draft) if draft.next == player => Ok(Command::DraftPick { index: 0 }),
        Phase::GameOver { .. } => Err(ApplyError::GameOver),
        _ => Err(ApplyError::WrongPhase),
    }
}

pub fn timer_for_phase(state: &GameState) -> Option<crate::ids::TimerMillis> {
    let timers = state.config.timers();
    if matches!(state.phase, Phase::AwaitAction { .. }) {
        timers.turn
    } else if state.phase.is_response_window() {
        timers.response
    } else {
        None
    }
}
