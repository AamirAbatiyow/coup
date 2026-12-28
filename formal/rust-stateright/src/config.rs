//! Model bounds and mutation guards.
//!
//! Exhaustive checking is bounded. The bounds are part of the verification
//! claim and are recorded in `REPORT.md`.

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Mode {
    /// Create, join, seat assignment, hello bind, start, disconnect, reconnect.
    Session,
    /// Live match: serialized commands, challenge/block races, dedup, winner.
    Match,
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct Guards {
    /// Real server key: `occupantId:commandId`. When false, duplicates re-apply.
    pub command_dedup: bool,
    /// Real engine rule: the first valid challenge or block in a window wins.
    pub single_resolution: bool,
}

impl Guards {
    pub fn production() -> Self {
        Self {
            command_dedup: true,
            single_resolution: true,
        }
    }

    pub fn without_dedup() -> Self {
        Self {
            command_dedup: false,
            single_resolution: true,
        }
    }

    pub fn without_single_resolution() -> Self {
        Self {
            command_dedup: true,
            single_resolution: false,
        }
    }
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct Config {
    pub mode: Mode,
    pub client_count: u8,
    pub max_network: usize,
    pub max_handled: u8,
    pub max_commands_per_client: u8,
    pub duplicating_network: bool,
    pub retransmit_commands: bool,
    pub lossy: bool,
    pub unordered: bool,
    pub play_foreign_aid: bool,
    pub guards: Guards,
}

impl Config {
    /// Join / seat / reconnect / host-transfer protocol.
    pub fn session() -> Self {
        Self {
            mode: Mode::Session,
            client_count: 3,
            max_network: 8,
            max_handled: 14,
            max_commands_per_client: 0,
            duplicating_network: false,
            retransmit_commands: false,
            lossy: false,
            unordered: false,
            play_foreign_aid: false,
            guards: Guards::production(),
        }
    }

    /// In-progress match with three seated clients.
    pub fn exhaustive() -> Self {
        Self {
            mode: Mode::Match,
            client_count: 3,
            max_network: 8,
            max_handled: 20,
            max_commands_per_client: 4,
            duplicating_network: false,
            retransmit_commands: true,
            lossy: false,
            unordered: false,
            play_foreign_aid: false,
            guards: Guards::production(),
        }
    }

    /// Smaller match model used to extract short mutation counterexamples.
    pub fn mutation() -> Self {
        Self {
            mode: Mode::Match,
            client_count: 3,
            max_network: 6,
            max_handled: 10,
            max_commands_per_client: 2,
            duplicating_network: false,
            retransmit_commands: true,
            lossy: false,
            unordered: false,
            play_foreign_aid: false,
            guards: Guards::production(),
        }
    }

    /// Tiny duplicating-network probe used to show redelivery is modeled.
    pub fn duplicating_probe() -> Self {
        Self {
            mode: Mode::Match,
            client_count: 2,
            max_network: 4,
            max_handled: 8,
            max_commands_per_client: 1,
            duplicating_network: true,
            retransmit_commands: false,
            lossy: true,
            unordered: true,
            play_foreign_aid: false,
            guards: Guards::production(),
        }
    }

    /// Two-player foreign-aid / block window.
    pub fn block_match() -> Self {
        Self {
            mode: Mode::Match,
            client_count: 2,
            max_network: 6,
            max_handled: 10,
            max_commands_per_client: 2,
            duplicating_network: false,
            retransmit_commands: true,
            lossy: false,
            unordered: false,
            play_foreign_aid: true,
            guards: Guards::production(),
        }
    }

    /// Lossy ordered probe. Loss is equivalent to unbounded delay for these
    /// invariants, so the exhaustive models omit it; this probe still checks
    /// the safety properties when messages may disappear.
    pub fn lossy_probe() -> Self {
        Self {
            mode: Mode::Match,
            client_count: 2,
            max_network: 5,
            max_handled: 8,
            max_commands_per_client: 1,
            duplicating_network: false,
            retransmit_commands: true,
            lossy: true,
            unordered: false,
            play_foreign_aid: false,
            guards: Guards::production(),
        }
    }

    /// Unordered reordering probe across client sockets.
    pub fn reordering_probe() -> Self {
        Self {
            mode: Mode::Session,
            client_count: 2,
            max_network: 5,
            max_handled: 10,
            max_commands_per_client: 0,
            duplicating_network: false,
            retransmit_commands: false,
            lossy: false,
            unordered: true,
            play_foreign_aid: false,
            guards: Guards::production(),
        }
    }

    pub fn with_guards(mut self, guards: Guards) -> Self {
        self.guards = guards;
        self
    }
}
