use crate::card::Card;
use crate::coins::Coins;
use crate::config::RoomConfig;
use crate::ids::PlayerId;
use crate::phase::Phase;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerState {
    pub id: PlayerId,
    pub coins: Coins,
    pub influences: Vec<Card>,
    pub revealed: Vec<Card>,
}

impl PlayerState {
    pub fn living(&self) -> bool {
        !self.influences.is_empty() || self.revealed.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameState {
    pub config: RoomConfig,
    pub players: Vec<PlayerState>,
    pub deck: Vec<Card>,
    pub removed: Vec<Card>,
    pub pending: Vec<Card>,
    pub treasury: Coins,
    pub bank: Coins,
    pub phase: Phase,
    pub start: PlayerId,
    pub turn: u32,
}

impl GameState {
    pub fn player(&self, id: PlayerId) -> Option<&PlayerState> {
        self.players.get(id.index())
    }

    pub fn player_mut(&mut self, id: PlayerId) -> Option<&mut PlayerState> {
        self.players.get_mut(id.index())
    }

    pub fn living_ids(&self) -> Vec<PlayerId> {
        self.players
            .iter()
            .filter(|player| player.living())
            .map(|player| player.id)
            .collect()
    }

    pub fn living_count(&self) -> usize {
        self.players.iter().filter(|player| player.living()).count()
    }

    pub fn next_living_after(&self, from: PlayerId) -> Option<PlayerId> {
        let n = self.players.len();
        if n == 0 {
            return None;
        }
        for offset in 1..=n {
            let index = (from.index() + offset) % n;
            if let Some(player) = self.players.get(index) {
                if player.living() {
                    return Some(player.id);
                }
            }
        }
        None
    }

    pub fn all_cards(&self) -> Vec<Card> {
        let mut cards = Vec::new();
        for player in &self.players {
            cards.extend(player.influences.iter().copied());
            cards.extend(player.revealed.iter().copied());
        }
        cards.extend(self.deck.iter().copied());
        cards.extend(self.removed.iter().copied());
        cards.extend(self.pending.iter().copied());
        if let Phase::Draft(draft) = &self.phase {
            for set in &draft.sets {
                cards.extend(set.iter().copied());
            }
            cards.extend(draft.third.iter().copied());
        }
        cards
    }

    pub fn player_coins(&self) -> Coins {
        self.players
            .iter()
            .fold(Coins::ZERO, |sum, player| sum.saturating_add(player.coins))
    }
}
