use crate::ids::{CardId, PlayerId};
use crate::role::Role;

/// Player intent. The engine accepts a command only in the matching phase.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    Income,
    ForeignAid,
    Coup { target: PlayerId },
    Tax,
    Assassinate { target: PlayerId },
    Steal { target: PlayerId },
    Exchange,
    InquisitorExchange,
    Examine { target: PlayerId },
    Challenge,
    Pass,
    Block { role: Role },
    Prove { influence_index: usize },
    Concede,
    Reveal { influence_index: usize },
    ReturnCards { card_ids: Vec<CardId> },
    DraftPick { index: usize },
    ShowInfluence { influence_index: usize },
    ExamineKeep,
    ExamineForceSwap,
}

impl Command {
    pub fn is_action(&self) -> bool {
        matches!(
            self,
            Command::Income
                | Command::ForeignAid
                | Command::Coup { .. }
                | Command::Tax
                | Command::Assassinate { .. }
                | Command::Steal { .. }
                | Command::Exchange
                | Command::InquisitorExchange
                | Command::Examine { .. }
        )
    }
}

/// Declared action after the command is accepted. Targets are resolved seats.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Income,
    ForeignAid,
    Coup { target: PlayerId },
    Tax,
    Assassinate { target: PlayerId },
    Steal { target: PlayerId },
    Exchange,
    InquisitorExchange,
    Examine { target: PlayerId },
}

impl Action {
    pub fn from_command(command: &Command) -> Option<Self> {
        match command {
            Command::Income => Some(Action::Income),
            Command::ForeignAid => Some(Action::ForeignAid),
            Command::Coup { target } => Some(Action::Coup { target: *target }),
            Command::Tax => Some(Action::Tax),
            Command::Assassinate { target } => Some(Action::Assassinate { target: *target }),
            Command::Steal { target } => Some(Action::Steal { target: *target }),
            Command::Exchange => Some(Action::Exchange),
            Command::InquisitorExchange => Some(Action::InquisitorExchange),
            Command::Examine { target } => Some(Action::Examine { target: *target }),
            Command::Challenge
            | Command::Pass
            | Command::Block { .. }
            | Command::Prove { .. }
            | Command::Concede
            | Command::Reveal { .. }
            | Command::ReturnCards { .. }
            | Command::DraftPick { .. }
            | Command::ShowInfluence { .. }
            | Command::ExamineKeep
            | Command::ExamineForceSwap => None,
        }
    }

    pub fn target(&self) -> Option<PlayerId> {
        match self {
            Action::Coup { target }
            | Action::Assassinate { target }
            | Action::Steal { target }
            | Action::Examine { target } => Some(*target),
            Action::Income
            | Action::ForeignAid
            | Action::Tax
            | Action::Exchange
            | Action::InquisitorExchange => None,
        }
    }
}
