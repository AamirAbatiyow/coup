use crate::types::Command;

pub fn format_action_summary(command: &Command) -> String {
    match command {
        Command::Income => "Income".to_string(),
        Command::ForeignAid => "Foreign Aid".to_string(),
        Command::Coup { target } => format!("Coup {}", target.as_str()),
        Command::Tax => "Tax (Duke)".to_string(),
        Command::Assassinate { target } => format!("Assassinate {} (Assassin)", target.as_str()),
        Command::Steal { target } => format!("Steal from {} (Captain)", target.as_str()),
        Command::Exchange => "Exchange (Ambassador)".to_string(),
        Command::Challenge => "Challenge".to_string(),
        Command::Pass => "Pass".to_string(),
        Command::Block { role } => format!("Block as {}", role.as_str()),
        Command::Prove { influence_index } => format!("Prove with influence {influence_index}"),
        Command::Concede => "Concede".to_string(),
        Command::Reveal { influence_index } => format!("Reveal influence {influence_index}"),
        Command::ReturnCards { card_ids } => {
            format!("Return {} and {}", card_ids[0].0, card_ids[1].0)
        }
    }
}
