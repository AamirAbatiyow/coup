use crate::engine::{Action, Command};
use crate::view::{PhaseView, PlayerView};

pub fn choose(view: &PlayerView, challenge: bool) -> Option<Command> {
    if view.legal.is_empty() {
        return None;
    }
    if let Some(cmd) = view
        .legal
        .iter()
        .find(|c| matches!(c, Command::Lose { .. }))
    {
        return Some(cmd.clone());
    }
    if let Some(cmd) = view
        .legal
        .iter()
        .find(|c| matches!(c, Command::Return { .. }))
    {
        return Some(cmd.clone());
    }
    if view
        .legal
        .iter()
        .any(|c| matches!(c, Command::Prove { .. }))
    {
        return view
            .legal
            .iter()
            .find(|c| matches!(c, Command::Prove { .. }))
            .cloned();
    }
    if view.legal.iter().any(|c| matches!(c, Command::Concede)) {
        return Some(Command::Concede);
    }
    if view
        .legal
        .iter()
        .any(|c| matches!(c, Command::Pass | Command::Challenge))
    {
        if challenge && view.legal.iter().any(|c| matches!(c, Command::Challenge)) {
            if matches!(view.phase, PhaseView::AwaitActionChallenge { .. }) && view.seq % 17 == 0 {
                return Some(Command::Challenge);
            }
        }
        return Some(Command::Pass);
    }
    pick_action(view)
}

fn pick_action(view: &PlayerView) -> Option<Command> {
    let coins = view.players[view.you as usize].coins;
    let coup = view
        .legal
        .iter()
        .find(|c| matches!(c, Command::Act(Action::Coup { .. })));
    if coins >= 7 {
        if let Some(cmd) = coup {
            return Some(cmd.clone());
        }
    }
    if let Some(cmd) = view
        .legal
        .iter()
        .find(|c| matches!(c, Command::Act(Action::Tax)))
    {
        return Some(cmd.clone());
    }
    view.legal.first().cloned()
}
