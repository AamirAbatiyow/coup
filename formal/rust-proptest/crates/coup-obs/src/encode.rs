use crate::types::{
    Card, GameState, Phase, PlayerId, ProjectedCard, ProjectedPlayer, ProjectedState,
};

pub fn canonical_state(state: &GameState) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "bank={} treasury={} actor={} turn={} phase={}\n",
        state.bank,
        state.treasury,
        state.actor,
        state.turn,
        encode_phase(&state.phase)
    ));
    for player in &state.players {
        out.push_str(&format!(
            "  {} coins={} inf=[{}] rev=[{}]\n",
            player.id,
            player.coins,
            encode_cards(&player.influences),
            encode_cards(&player.revealed)
        ));
    }
    out.push_str(&format!("  deck=[{}]\n", encode_cards(&state.deck)));
    out
}

fn encode_cards(cards: &[Card]) -> String {
    cards
        .iter()
        .map(|card| format!("{}:{}", card.id_str(), card.role))
        .collect::<Vec<_>>()
        .join(",")
}

fn encode_phase(phase: &Phase) -> String {
    format!("{phase:?}")
}

pub fn hidden_card_ids(state: &GameState, viewer: PlayerId) -> Vec<String> {
    let mut hidden = Vec::new();
    for card in &state.deck {
        hidden.push(card.id_str());
    }
    for player in &state.players {
        if player.id == viewer {
            continue;
        }
        for card in &player.influences {
            hidden.push(card.id_str());
        }
    }
    if let Phase::AwaitExchange { actor, drawn } = &state.phase {
        if *actor != viewer {
            for card in drawn {
                hidden.push(card.id_str());
            }
        }
    }
    hidden
}

pub fn project_for(state: &GameState, viewer: PlayerId) -> ProjectedState {
    let players = state
        .players
        .iter()
        .map(|player| {
            let own = player.id == viewer;
            ProjectedPlayer {
                id: player.id,
                coins: player.coins,
                influence_count: player.influences.len(),
                influences: player
                    .influences
                    .iter()
                    .map(|card| {
                        if own {
                            ProjectedCard::Visible(*card)
                        } else {
                            ProjectedCard::Hidden
                        }
                    })
                    .collect(),
                revealed: player.revealed.clone(),
                eliminated: !player.is_alive(),
            }
        })
        .collect();
    let exchange_drawn_visible = matches!(
        &state.phase,
        Phase::AwaitExchange { actor, .. } if *actor == viewer
    );
    ProjectedState {
        players,
        deck_count: state.deck.len(),
        treasury: state.treasury,
        bank: state.bank,
        phase: state.phase.clone(),
        exchange_drawn_visible,
        actor: state.actor,
        turn: state.turn,
    }
}

pub fn projection_json(projected: &ProjectedState) -> String {
    let mut out = String::from("{");
    out.push_str(&format!("\"deckCount\":{},", projected.deck_count));
    out.push_str(&format!("\"treasury\":{},", projected.treasury));
    out.push_str(&format!("\"bank\":{},", projected.bank));
    out.push_str(&format!("\"actor\":\"{}\",", projected.actor));
    out.push_str(&format!("\"turn\":{},", projected.turn));
    out.push_str("\"players\":[");
    for (i, player) in projected.players.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&format!(
            "{{\"id\":\"{}\",\"coins\":{},\"influenceCount\":{},\"eliminated\":{},\"influences\":[",
            player.id, player.coins, player.influence_count, player.eliminated
        ));
        for (j, card) in player.influences.iter().enumerate() {
            if j > 0 {
                out.push(',');
            }
            match card {
                ProjectedCard::Visible(card) => {
                    out.push_str(&format!(
                        "{{\"visibility\":\"visible\",\"id\":\"{}\",\"role\":\"{}\"}}",
                        card.id_str(),
                        card.role
                    ));
                }
                ProjectedCard::Hidden => {
                    out.push_str("{\"visibility\":\"hidden\"}");
                }
            }
        }
        out.push_str("],\"revealed\":[");
        for (j, card) in player.revealed.iter().enumerate() {
            if j > 0 {
                out.push(',');
            }
            out.push_str(&format!(
                "{{\"id\":\"{}\",\"role\":\"{}\"}}",
                card.id_str(),
                card.role
            ));
        }
        out.push_str("]}");
    }
    out.push_str("],\"phase\":");
    out.push_str(&encode_projected_phase(projected));
    out.push('}');
    out
}

fn encode_projected_phase(projected: &ProjectedState) -> String {
    match &projected.phase {
        Phase::AwaitExchange { actor, drawn } => {
            let mut out = format!(
                "{{\"kind\":\"awaitExchange\",\"actor\":\"{}\",\"drawn\":[",
                actor
            );
            for (i, card) in drawn.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                if projected.exchange_drawn_visible {
                    out.push_str(&format!(
                        "{{\"visibility\":\"visible\",\"id\":\"{}\",\"role\":\"{}\"}}",
                        card.id_str(),
                        card.role
                    ));
                } else {
                    out.push_str("{\"visibility\":\"hidden\"}");
                }
            }
            out.push_str(&format!("],\"drawnCount\":{}}}", drawn.len()));
            out
        }
        other => format!("{other:?}"),
    }
}
