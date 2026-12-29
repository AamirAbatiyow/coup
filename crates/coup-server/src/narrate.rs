use coup_engine::{Command, GameState, Phase, Role};
use std::collections::HashMap;

fn name_of(names: &HashMap<String, String>, id: &str) -> String {
    names.get(id).cloned().unwrap_or_else(|| id.to_string())
}

fn title(role: Role) -> &'static str {
    role.title()
}

fn action_line(names: &HashMap<String, String>, actor_id: &str, command: &Command) -> String {
    let who = name_of(names, actor_id);
    match command {
        Command::Income => format!("{who} takes Income."),
        Command::ForeignAid => format!("{who} takes Foreign Aid."),
        Command::Tax => format!("{who} claims Duke and takes Tax."),
        Command::Exchange => format!("{who} claims Ambassador and exchanges."),
        Command::Coup { target } => format!("{who} coups {}.", name_of(names, target)),
        Command::Assassinate { target } => {
            format!(
                "{who} claims Assassin and assassinates {}.",
                name_of(names, target)
            )
        }
        Command::Steal { target } => {
            format!("{who} claims Captain and steals from {}.", name_of(names, target))
        }
        _ => format!("{who} acts."),
    }
}

pub fn narrate_command(
    names: &HashMap<String, String>,
    actor_id: &str,
    command: &Command,
    prev: &GameState,
    next: &GameState,
) -> Vec<String> {
    let who = name_of(names, actor_id);
    let mut lines = Vec::new();
    match command {
        Command::Income
        | Command::ForeignAid
        | Command::Tax
        | Command::Exchange
        | Command::Coup { .. }
        | Command::Assassinate { .. }
        | Command::Steal { .. } => lines.push(action_line(names, actor_id, command)),
        Command::Challenge => lines.push(format!("{who} challenges.")),
        Command::Pass => lines.push(format!("{who} passes.")),
        Command::Block { role } => lines.push(format!("{who} blocks as {}.", title(*role))),
        Command::Prove { influence_index } => {
            let card = prev
                .players
                .iter()
                .find(|player| player.id == actor_id)
                .and_then(|player| player.influences.get(*influence_index));
            lines.push(format!(
                "{who} proves {}.",
                card.map(|card| title(card.role)).unwrap_or("the claim")
            ));
        }
        Command::Concede => lines.push(format!("{who} concedes the challenge.")),
        Command::Reveal { influence_index } => {
            let card = prev
                .players
                .iter()
                .find(|player| player.id == actor_id)
                .and_then(|player| player.influences.get(*influence_index));
            lines.push(format!(
                "{who} reveals {}.",
                card.map(|card| title(card.role)).unwrap_or("a card")
            ));
        }
        Command::ReturnCards { .. } => lines.push(format!("{who} returns two cards to the court.")),
    }
    for player in &next.players {
        if let Some(before) = prev.players.iter().find(|entry| entry.id == player.id) {
            if !before.influences.is_empty() && player.influences.is_empty() {
                lines.push(format!("{} is out.", name_of(names, &player.id)));
            }
        }
    }
    if let Phase::GameOver { winner } = &next.phase {
        if !matches!(prev.phase, Phase::GameOver { .. }) {
            lines.push(format!("{} wins.", name_of(names, winner)));
        }
    }
    lines
}

pub fn phase_label(state: Option<&GameState>, names: &HashMap<String, String>) -> String {
    let Some(state) = state else {
        return "Lobby".into();
    };
    match &state.phase {
        Phase::AwaitAction { actor } => format!("{} to act", name_of(names, actor)),
        Phase::AwaitActionChallenge {
            actor,
            claimed_role,
            ..
        } => format!(
            "Challenge {}'s {}?",
            name_of(names, actor),
            title(*claimed_role)
        ),
        Phase::AwaitProve {
            claimant,
            claimed_role,
            ..
        } => format!(
            "{} must prove {} or concede",
            name_of(names, claimant),
            title(*claimed_role)
        ),
        Phase::AwaitBlock { actor, .. } => {
            format!("Block {}'s action?", name_of(names, actor))
        }
        Phase::AwaitBlockChallenge {
            blocker,
            claimed_role,
            ..
        } => format!(
            "Challenge {}'s {} block?",
            name_of(names, blocker),
            title(*claimed_role)
        ),
        Phase::AwaitLoseInfluence { player, .. } => {
            format!("{} must reveal a card", name_of(names, player))
        }
        Phase::AwaitExchange { actor, .. } => format!("{} is exchanging", name_of(names, actor)),
        Phase::GameOver { winner } => format!("{} wins", name_of(names, winner)),
    }
}
