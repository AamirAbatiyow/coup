use coup_core::view::{public_card_count, PhaseView, PlayerView};
use coup_core::BANK;

#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct CheckCounts {
    pub views: u64,
    pub seq_gaps: u64,
    pub seq_regress: u64,
    pub card_breaks: u64,
    pub coin_breaks: u64,
    pub hand_breaks: u64,
    pub hidden_field_leaks: u64,
}

impl CheckCounts {
    pub fn failed(&self) -> u64 {
        self.seq_gaps
            + self.seq_regress
            + self.card_breaks
            + self.coin_breaks
            + self.hand_breaks
            + self.hidden_field_leaks
    }
}

pub fn check_view(view: &PlayerView, last_seq: Option<u64>, raw: &[u8], counts: &mut CheckCounts) {
    counts.views += 1;
    if let Some(prev) = last_seq {
        if view.seq < prev {
            counts.seq_regress += 1;
        } else if view.seq > prev + 1 {
            counts.seq_gaps += 1;
        }
    }
    if public_card_count(view) != 15 {
        counts.card_breaks += 1;
    }
    let coins: u16 = view.players.iter().map(|p| p.coins).sum::<u16>() + view.treasury;
    if coins != BANK {
        counts.coin_breaks += 1;
    }
    let me = &view.players[view.you as usize];
    match view.phase {
        PhaseView::AwaitExchange { player, hold } if player == view.you => {
            if view.hand.len() as u8 != hold {
                counts.hand_breaks += 1;
            }
        }
        _ => {
            if view.hand.len() as u8 != me.influence {
                counts.hand_breaks += 1;
            }
        }
    }
    if raw.windows(6).any(|w| w == b"\"deck\"") || raw.windows(7).any(|w| w == b"\"roles\"") {
        counts.hidden_field_leaks += 1;
    }
}
