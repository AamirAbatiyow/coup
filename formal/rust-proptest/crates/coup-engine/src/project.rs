use coup_obs::{
    hidden_card_ids, projection_json, GameState, Phase, PlayerId, ProjectedCard, ProjectedPlayer,
    ProjectedState,
};

pub fn project_state_for_player(state: &GameState, viewer: PlayerId) -> ProjectedState {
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
                        #[cfg(feature = "mutant-card-leak")]
                        {
                            // MUTANT: leak every face-down influence to every viewer.
                            let _ = own;
                            ProjectedCard::Visible(*card)
                        }
                        #[cfg(not(feature = "mutant-card-leak"))]
                        {
                            if own {
                                ProjectedCard::Visible(*card)
                            } else {
                                ProjectedCard::Hidden
                            }
                        }
                    })
                    .collect(),
                revealed: player.revealed.clone(),
                eliminated: !player.is_alive(),
            }
        })
        .collect();

    let exchange_drawn_visible = match &state.phase {
        Phase::AwaitExchange { actor, .. } => {
            #[cfg(feature = "mutant-card-leak")]
            {
                let _ = actor;
                true
            }
            #[cfg(not(feature = "mutant-card-leak"))]
            {
                *actor == viewer
            }
        }
        _ => false,
    };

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

pub fn hidden_card_ids_for_viewer(state: &GameState, viewer: PlayerId) -> Vec<String> {
    hidden_card_ids(state, viewer)
}

pub fn projection_contains_hidden(state: &GameState, viewer: PlayerId) -> Option<String> {
    let projected = project_state_for_player(state, viewer);
    let json = projection_json(&projected);
    for hidden in hidden_card_ids_for_viewer(state, viewer) {
        let needle = format!("\"{hidden}\"");
        if json.contains(&needle) {
            return Some(hidden);
        }
    }
    None
}
