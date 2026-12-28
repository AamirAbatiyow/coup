use crate::engine::{Game, PlayerView, Role};
use crate::protocol::ServerMsg;

#[derive(Clone, Debug, Default)]
pub struct Corruption {
    pub reasons: Vec<String>,
}

impl Corruption {
    pub fn ok(&self) -> bool {
        self.reasons.is_empty()
    }

    pub fn push(&mut self, reason: impl Into<String>) {
        self.reasons.push(reason.into());
    }
}

pub fn check_oracle(game: &Game) -> Corruption {
    let mut c = Corruption::default();
    if let Err(e) = game.check_invariants() {
        c.push(format!("oracle: {e}"));
    }
    c
}

pub fn check_view(view: &PlayerView, viewer: u8) -> Corruption {
    let mut c = Corruption::default();
    if view.you != viewer {
        c.push(format!("view.you {} != viewer {viewer}", view.you));
    }
    if !(2..=6).contains(&view.players.len()) {
        c.push(format!("view player count {}", view.players.len()));
    }
    let mut hidden_total = 0usize;
    let mut revealed_total = 0usize;
    for p in &view.players {
        hidden_total += p.hidden_count as usize;
        revealed_total += p.revealed.len();
        if p.hidden_count > 2 {
            c.push(format!("player {} hidden_count {}", p.id, p.hidden_count));
        }
        if p.alive != (p.hidden_count > 0) {
            c.push(format!("player {} alive/hidden mismatch", p.id));
        }
        if !p.alive && p.coins != 0 {
            c.push(format!("eliminated player {} has coins", p.id));
        }
        match (&p.hidden, p.id == viewer) {
            (Some(cards), true) => {
                if cards.len() != p.hidden_count as usize {
                    c.push("own hidden cards length mismatch".to_string());
                }
            }
            (None, false) => {}
            (Some(_), false) => c.push(format!("viewer {viewer} saw player {} hidden cards", p.id)),
            (None, true) => c.push("viewer missing own hidden cards".to_string()),
        }
    }
    let accounted = hidden_total + revealed_total + view.deck_size;
    let exchange_extra = view.exchange_cards.as_ref().map(|cards| {
        cards.len().saturating_sub(
            view.players
                .iter()
                .find(|p| p.id == viewer)
                .map(|p| p.hidden_count as usize)
                .unwrap_or(0),
        )
    });
    let total = accounted + exchange_extra.unwrap_or(0);
    let in_exchange = matches!(view.phase, crate::engine::PhaseView::AwaitExchange { .. });
    // Non-exchanging viewers cannot see the two drawn cards, so 13 is legal
    // only while an exchange is pending.
    let allowed = if in_exchange {
        total == 15 || total == 13
    } else {
        total == 15
    };
    if !allowed {
        c.push(format!(
            "public card accounting {total} unexpected (hidden {hidden_total} revealed {revealed_total} deck {})",
            view.deck_size
        ));
    }
    let coins: u16 = view.players.iter().map(|p| p.coins as u16).sum::<u16>() + view.treasury;
    if coins != 50 {
        c.push(format!("view coin conservation {coins} != 50"));
    }
    if let Some(winner) = view.winner {
        let living: Vec<u8> = view
            .players
            .iter()
            .filter(|p| p.alive)
            .map(|p| p.id)
            .collect();
        if living != vec![winner] {
            c.push("view winner does not match living players".to_string());
        }
    }
    c
}

pub fn hidden_leak_scan(raw: &str, foreign_card_ids: &[u8]) -> Corruption {
    let mut c = Corruption::default();
    for id in foreign_card_ids {
        let patterns = [format!("\"id\":{id}"), format!("\"id\": {id}")];
        if patterns.iter().any(|p| raw.contains(p)) {
            c.push(format!("snapshot leaked foreign card id {id}"));
        }
    }
    c
}

pub fn check_server_msg(msg: &ServerMsg, viewer: u8) -> Corruption {
    match msg {
        ServerMsg::Snapshot { view, .. } => check_view(view, viewer),
        _ => Corruption::default(),
    }
}

pub fn role_multiset_ok(roles: &[Role]) -> bool {
    Role::ALL
        .iter()
        .all(|role| roles.iter().filter(|r| *r == role).count() == 3)
}
