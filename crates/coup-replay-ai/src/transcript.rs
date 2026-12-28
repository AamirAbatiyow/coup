use crate::engine::Game;
use crate::replay::{Replay, Scrubber};
use crate::types::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TranscriptEvent {
    pub step: usize,
    pub turn: u32,
    pub player: String,
    pub text: String,
    pub bluff: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Transcript {
    pub seed: u64,
    pub players: Vec<String>,
    pub winner: Option<String>,
    pub events: Vec<TranscriptEvent>,
}

pub fn transcript(replay: &Replay, god: bool) -> Result<Transcript, Error> {
    let mut scrubber = Scrubber::from_replay(replay.clone())?;
    let mut events = Vec::new();
    events.push(TranscriptEvent {
        step: 0,
        turn: 1,
        player: replay.players[0].clone(),
        text: format!(
            "Deal from seed {}. {}",
            replay.seed,
            setup_line(scrubber.current(), god)
        ),
        bluff: None,
    });
    for (i, mv) in replay.moves.iter().enumerate() {
        let before = scrubber.current().clone();
        scrubber.step_forward()?;
        let after = scrubber.current();
        let name = before
            .player(mv.player)
            .map(|p| p.name.clone())
            .unwrap_or_else(|_| format!("P{}", mv.player.0));
        let (text, bluff) = describe_move(&before, after, mv, god);
        events.push(TranscriptEvent {
            step: i + 1,
            turn: before.turn,
            player: name,
            text,
            bluff,
        });
    }
    let winner = scrubber
        .current()
        .winner()
        .and_then(|id| scrubber.current().player(id).ok())
        .map(|p| p.name.clone());
    Ok(Transcript {
        seed: replay.seed,
        players: replay.players.clone(),
        winner,
        events,
    })
}

pub fn transcript_json(replay: &Replay, god: bool) -> Result<String, Error> {
    serde_json::to_string_pretty(&transcript(replay, god)?).map_err(|_| Error::BadReplay)
}

pub fn transcript_text(replay: &Replay, god: bool) -> Result<String, Error> {
    let t = transcript(replay, god)?;
    let mut lines = Vec::new();
    lines.push(format!(
        "Coup replay seed={} players={}",
        t.seed,
        t.players.join(",")
    ));
    for event in &t.events {
        let mark = match event.bluff {
            Some(true) => " BLUFF",
            Some(false) => " TRUE",
            None => "",
        };
        lines.push(format!(
            "{:>3} t{:<3} {}{}: {}",
            event.step, event.turn, event.player, mark, event.text
        ));
    }
    if let Some(winner) = t.winner {
        lines.push(format!("Winner: {winner}"));
    }
    Ok(lines.join("\n"))
}

fn setup_line(game: &Game, god: bool) -> String {
    game.players
        .iter()
        .map(|p| {
            if god {
                format!(
                    "{} [{} {}] {}c",
                    p.name,
                    p.influences[0].role.name(),
                    p.influences[1].role.name(),
                    p.coins
                )
            } else {
                format!("{} ?? ?? {}c", p.name, p.coins)
            }
        })
        .collect::<Vec<_>>()
        .join(" | ")
}

fn describe_move(
    before: &Game,
    after: &Game,
    mv: &RecordedMove,
    god: bool,
) -> (String, Option<bool>) {
    let name = before
        .player(mv.player)
        .map(|p| p.name.as_str())
        .unwrap_or("?");
    match &mv.command {
        Command::Income => (format!("{name} takes Income"), None),
        Command::ForeignAid => (format!("{name} takes Foreign Aid"), None),
        Command::Tax => claim_line(before, mv.player, "Tax", Role::Duke, god),
        Command::Exchange => claim_line(before, mv.player, "Exchange", Role::Ambassador, god),
        Command::Coup { target } => (
            format!("{name} Coups {}", player_name(before, *target)),
            None,
        ),
        Command::Assassinate { target } => {
            let (mut text, bluff) =
                claim_line(before, mv.player, "Assassinate", Role::Assassin, god);
            text.push_str(&format!(" on {}", player_name(before, *target)));
            (text, bluff)
        }
        Command::Steal { target } => {
            let (mut text, bluff) = claim_line(before, mv.player, "Steal", Role::Captain, god);
            text.push_str(&format!(" from {}", player_name(before, *target)));
            (text, bluff)
        }
        Command::Challenge => (format!("{name} challenges"), None),
        Command::Pass => (format!("{name} passes"), None),
        Command::Block { role } => {
            let bluff = holds(before, mv.player, *role).map(|held| !held);
            let mut text = format!("{name} blocks with {}", role.name());
            if god {
                if bluff == Some(true) {
                    text.push_str(" (bluff)");
                } else {
                    text.push_str(" (held)");
                }
            }
            (text, if god { bluff } else { None })
        }
        Command::Prove { influence_index } => {
            let role = before
                .player(mv.player)
                .ok()
                .and_then(|p| p.influences.get(*influence_index as usize))
                .map(|c| c.role.name())
                .unwrap_or("?");
            (format!("{name} proves {role} and redraws"), Some(false))
        }
        Command::Concede => (format!("{name} concedes the claim"), None),
        Command::Reveal { influence_index } => {
            let role = before
                .player(mv.player)
                .ok()
                .and_then(|p| p.influences.get(*influence_index as usize))
                .map(|c| c.role.name())
                .unwrap_or("?");
            let _ = after;
            (format!("{name} reveals {role}"), None)
        }
        Command::ReturnCards { i, j } => {
            (format!("{name} returns exchange cards {i} and {j}"), None)
        }
    }
}

fn claim_line(
    before: &Game,
    player: PlayerId,
    action: &str,
    role: Role,
    god: bool,
) -> (String, Option<bool>) {
    let name = player_name(before, player);
    let bluff = holds(before, player, role).map(|held| !held);
    let mut text = format!("{name} claims {action} as {}", role.name());
    if god {
        if bluff == Some(true) {
            text.push_str(" (bluff)");
        } else {
            text.push_str(" (held)");
        }
    }
    (text, if god { bluff } else { None })
}

fn holds(game: &Game, player: PlayerId, role: Role) -> Option<bool> {
    game.player(player)
        .ok()
        .map(|p| p.influences.iter().any(|c| c.role == role))
}

fn player_name(game: &Game, id: PlayerId) -> String {
    game.player(id)
        .map(|p| p.name.clone())
        .unwrap_or_else(|_| format!("P{}", id.0))
}
