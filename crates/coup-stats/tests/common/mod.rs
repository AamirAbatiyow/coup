#![allow(dead_code)]

use coup_stats::{
    ActionKind, DealtHand, GameEvent, GameId, InfluenceLossReason, PlayerId, Role, RoomId, Seat,
};

pub fn pid(name: &str) -> PlayerId {
    PlayerId::from(name)
}

pub fn seat(name: &str, coins: u32) -> Seat {
    Seat {
        id: pid(name),
        name: name.to_string(),
        coins,
        influence: 2,
    }
}

pub fn started(players: &[(&str, u32)]) -> GameEvent {
    GameEvent::GameStarted {
        room_id: RoomId::from("room-1"),
        game_id: GameId::from("game-1"),
        seats: players
            .iter()
            .map(|(name, coins)| seat(name, *coins))
            .collect(),
    }
}

pub fn dealt(hands: &[(&str, &[Role])]) -> GameEvent {
    GameEvent::CardsDealt {
        hands: hands
            .iter()
            .map(|(name, roles)| DealtHand {
                player: pid(name),
                roles: roles.to_vec(),
            })
            .collect(),
    }
}

pub fn action(actor: &str, action: ActionKind, target: Option<&str>) -> GameEvent {
    GameEvent::ActionDeclared {
        actor: pid(actor),
        action,
        target: target.map(pid),
    }
}

pub fn block(blocker: &str, claimed: Role) -> GameEvent {
    GameEvent::BlockDeclared {
        blocker: pid(blocker),
        claimed,
    }
}

pub fn challenge(challenger: &str, claimant: &str, claimed: Role) -> GameEvent {
    GameEvent::ChallengeDeclared {
        challenger: pid(challenger),
        claimant: pid(claimant),
        claimed,
    }
}

pub fn proved(claimant: &str, claimed: Role, challenger: &str) -> GameEvent {
    GameEvent::ClaimProved {
        claimant: pid(claimant),
        claimed,
        challenger: pid(challenger),
    }
}

pub fn conceded(claimant: &str, claimed: Role, challenger: &str) -> GameEvent {
    GameEvent::ClaimConceded {
        claimant: pid(claimant),
        claimed,
        challenger: pid(challenger),
    }
}

pub fn unchallenged(claimant: &str, claimed: Role) -> GameEvent {
    GameEvent::ClaimUnchallenged {
        claimant: pid(claimant),
        claimed,
    }
}

pub fn coins(player: &str, coins: u32) -> GameEvent {
    GameEvent::CoinsChanged {
        player: pid(player),
        coins,
    }
}

pub fn reveal(
    player: &str,
    role: Role,
    reason: InfluenceLossReason,
    source: Option<&str>,
) -> GameEvent {
    GameEvent::InfluenceRevealed {
        player: pid(player),
        role,
        reason,
        source: source.map(pid),
    }
}

pub fn replaced(player: &str, drawn: Role) -> GameEvent {
    GameEvent::CardReplaced {
        player: pid(player),
        drawn,
    }
}

pub fn exchanged(player: &str, kept: &[Role]) -> GameEvent {
    GameEvent::ExchangeCompleted {
        player: pid(player),
        kept: kept.to_vec(),
    }
}

pub fn eliminated(player: &str) -> GameEvent {
    GameEvent::PlayerEliminated {
        player: pid(player),
    }
}

pub fn game_over(winner: &str) -> GameEvent {
    GameEvent::GameOver {
        winner: pid(winner),
    }
}

/// Alice bluffs Tax, Bob challenges and catches it, then Alice later wins
/// after falling behind. Bob holds Duke/Captain. Alice holds Contessa/Ambassador.
pub fn caught_bluff_then_comeback() -> Vec<GameEvent> {
    vec![
        started(&[("alice", 2), ("bob", 2)]),
        dealt(&[
            ("alice", &[Role::Contessa, Role::Ambassador]),
            ("bob", &[Role::Duke, Role::Captain]),
        ]),
        action("alice", ActionKind::Tax, None),
        challenge("bob", "alice", Role::Duke),
        conceded("alice", Role::Duke, "bob"),
        reveal(
            "alice",
            Role::Contessa,
            InfluenceLossReason::FailedChallenge,
            Some("bob"),
        ),
        coins("bob", 2),
        action("bob", ActionKind::Tax, None),
        unchallenged("bob", Role::Duke),
        coins("bob", 5),
        action("alice", ActionKind::Income, None),
        coins("alice", 3),
        action("bob", ActionKind::Coup, Some("alice")),
        coins("bob", 0),
        reveal(
            "alice",
            Role::Ambassador,
            InfluenceLossReason::Coup,
            Some("bob"),
        ),
        eliminated("alice"),
        game_over("bob"),
    ]
}

pub fn surviving_bluff_game() -> Vec<GameEvent> {
    vec![
        started(&[("alice", 2), ("bob", 2), ("cara", 2)]),
        dealt(&[
            ("alice", &[Role::Contessa, Role::Ambassador]),
            ("bob", &[Role::Duke, Role::Captain]),
            ("cara", &[Role::Assassin, Role::Contessa]),
        ]),
        action("alice", ActionKind::Tax, None),
        unchallenged("alice", Role::Duke),
        coins("alice", 5),
        action("bob", ActionKind::Steal, Some("alice")),
        unchallenged("bob", Role::Captain),
        coins("alice", 3),
        coins("bob", 4),
        action("cara", ActionKind::Income, None),
        coins("cara", 3),
        action("alice", ActionKind::Assassinate, Some("bob")),
        coins("alice", 0),
        unchallenged("alice", Role::Assassin),
        reveal(
            "bob",
            Role::Captain,
            InfluenceLossReason::Assassinate,
            Some("alice"),
        ),
        action("bob", ActionKind::Coup, Some("cara")),
        coins("bob", 0),
        reveal(
            "cara",
            Role::Assassin,
            InfluenceLossReason::Coup,
            Some("bob"),
        ),
        action("cara", ActionKind::Income, None),
        coins("cara", 4),
        action("alice", ActionKind::Coup, Some("cara")),
        coins("alice", 0),
        reveal(
            "cara",
            Role::Contessa,
            InfluenceLossReason::Coup,
            Some("alice"),
        ),
        eliminated("cara"),
        action("bob", ActionKind::Income, None),
        coins("bob", 1),
        action("alice", ActionKind::Income, None),
        coins("alice", 1),
        action("bob", ActionKind::Coup, Some("alice")),
        coins("bob", 0),
        reveal(
            "alice",
            Role::Ambassador,
            InfluenceLossReason::Coup,
            Some("bob"),
        ),
        action("alice", ActionKind::ForeignAid, None),
        block("bob", Role::Duke),
        unchallenged("bob", Role::Duke),
        action("alice", ActionKind::Coup, Some("bob")),
        coins("alice", 0),
        reveal("bob", Role::Duke, InfluenceLossReason::Coup, Some("alice")),
        eliminated("bob"),
        game_over("alice"),
    ]
}
