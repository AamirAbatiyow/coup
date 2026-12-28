use crate::coins::Coins;
use crate::error::ConfigError;
use crate::ids::TimerMillis;
use crate::role::CourtRoles;

/// How a two-player table is dealt. Ignored for 3–6 player games.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TwoPlayerSetup {
    /// Shuffle 15 cards and deal two to each player.
    Deal,
    /// Official draft: three sets of five, each player keeps one card from a set.
    OfficialDraft,
}

impl TwoPlayerSetup {
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "deal" | "standard" => Some(TwoPlayerSetup::Deal),
            "draft" | "official-draft" | "official_draft" => Some(TwoPlayerSetup::OfficialDraft),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            TwoPlayerSetup::Deal => "deal",
            TwoPlayerSetup::OfficialDraft => "draft",
        }
    }
}

/// Starting-coin policy. Official two-player play gives the first player one coin.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StartingCoins {
    /// Two coins each, except a two-player starting player who receives one.
    Official,
    /// Every seat receives the same count, including two-player games.
    Uniform(Coins),
    /// Explicit two-player split: first seat `first`, second seat `second`.
    TwoPlayer { first: Coins, second: Coins },
}

/// Coup price and the coin count that forces a Coup.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CoupRules {
    pub cost: Coins,
    pub mandatory_at: Coins,
}

impl CoupRules {
    pub const STANDARD: Self = Self {
        cost: Coins::new(7),
        mandatory_at: Coins::new(10),
    };
}

/// Optional turn and response clocks. `None` means the window does not expire.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct Timers {
    pub turn: Option<TimerMillis>,
    pub response: Option<TimerMillis>,
}

/// Untyped room settings as they arrive from a lobby, CLI, or JSON adapter.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct RawRoomConfig {
    pub ruleset: Option<String>,
    pub two_player_setup: Option<String>,
    pub starting_coins: Option<u16>,
    pub two_player_first_coins: Option<u16>,
    pub two_player_second_coins: Option<u16>,
    pub coup_cost: Option<u16>,
    pub coup_mandatory_at: Option<u16>,
    pub turn_timer_ms: Option<u32>,
    pub response_timer_ms: Option<u32>,
    pub bank: Option<u16>,
}

/// Validated room configuration. Construction goes through [`RoomConfig::parse`]
/// or a named preset so illegal combinations never enter the engine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomConfig {
    court: CourtRoles,
    two_player_setup: TwoPlayerSetup,
    starting_coins: StartingCoins,
    coup: CoupRules,
    timers: Timers,
    bank: Coins,
}

impl RoomConfig {
    pub const DEFAULT_BANK: Coins = Coins::new(50);
    pub const DEFAULT_STARTING: Coins = Coins::new(2);
    pub const OFFICIAL_TWO_PLAYER_FIRST: Coins = Coins::new(1);

    pub fn standard() -> Self {
        Self {
            court: CourtRoles::Ambassador,
            two_player_setup: TwoPlayerSetup::Deal,
            starting_coins: StartingCoins::Official,
            coup: CoupRules::STANDARD,
            timers: Timers::default(),
            bank: Self::DEFAULT_BANK,
        }
    }

    pub fn official_two_player() -> Self {
        Self {
            court: CourtRoles::Ambassador,
            two_player_setup: TwoPlayerSetup::OfficialDraft,
            starting_coins: StartingCoins::Official,
            coup: CoupRules::STANDARD,
            timers: Timers::default(),
            bank: Self::DEFAULT_BANK,
        }
    }

    pub fn inquisitor() -> Self {
        Self {
            court: CourtRoles::Inquisitor,
            two_player_setup: TwoPlayerSetup::Deal,
            starting_coins: StartingCoins::Official,
            coup: CoupRules::STANDARD,
            timers: Timers::default(),
            bank: Self::DEFAULT_BANK,
        }
    }

    pub fn parse(raw: RawRoomConfig) -> Result<Self, ConfigError> {
        let court = match raw.ruleset.as_deref() {
            None | Some("standard") | Some("ambassador") => CourtRoles::Ambassador,
            Some("inquisitor") => CourtRoles::Inquisitor,
            Some(_) => return Err(ConfigError::UnknownRuleset),
        };
        let two_player_setup = match raw.two_player_setup.as_deref() {
            None => TwoPlayerSetup::Deal,
            Some(name) => TwoPlayerSetup::parse(name).ok_or(ConfigError::UnknownTwoPlayerSetup)?,
        };
        let starting_coins = parse_starting_coins(&raw)?;
        let coup = CoupRules {
            cost: Coins::new(raw.coup_cost.unwrap_or(CoupRules::STANDARD.cost.get())),
            mandatory_at: Coins::new(
                raw.coup_mandatory_at
                    .unwrap_or(CoupRules::STANDARD.mandatory_at.get()),
            ),
        };
        if coup.cost.get() == 0 {
            return Err(ConfigError::CoupCost);
        }
        if coup.mandatory_at < coup.cost {
            return Err(ConfigError::MandatoryCoupBelowCost);
        }
        let timers = Timers {
            turn: parse_timer(raw.turn_timer_ms)?,
            response: parse_timer(raw.response_timer_ms)?,
        };
        let bank = Coins::new(raw.bank.unwrap_or(Self::DEFAULT_BANK.get()));
        let config = Self {
            court,
            two_player_setup,
            starting_coins,
            coup,
            timers,
            bank,
        };
        config.validate_bank_floor()?;
        Ok(config)
    }

    pub fn court(&self) -> CourtRoles {
        self.court
    }

    pub fn two_player_setup(&self) -> TwoPlayerSetup {
        self.two_player_setup
    }

    pub fn starting_coins(&self) -> StartingCoins {
        self.starting_coins
    }

    pub fn coup(&self) -> CoupRules {
        self.coup
    }

    pub fn timers(&self) -> Timers {
        self.timers
    }

    pub fn bank(&self) -> Coins {
        self.bank
    }

    pub fn with_timers(mut self, timers: Timers) -> Self {
        self.timers = timers;
        self
    }

    pub fn with_starting_coins(
        mut self,
        starting_coins: StartingCoins,
    ) -> Result<Self, ConfigError> {
        self.starting_coins = starting_coins;
        self.validate_bank_floor()?;
        Ok(self)
    }

    pub fn with_coup(mut self, coup: CoupRules) -> Result<Self, ConfigError> {
        if coup.cost.get() == 0 {
            return Err(ConfigError::CoupCost);
        }
        if coup.mandatory_at < coup.cost {
            return Err(ConfigError::MandatoryCoupBelowCost);
        }
        self.coup = coup;
        Ok(self)
    }

    pub fn with_bank(mut self, bank: Coins) -> Result<Self, ConfigError> {
        self.bank = bank;
        self.validate_bank_floor()?;
        Ok(self)
    }

    pub fn with_court(mut self, court: CourtRoles) -> Self {
        self.court = court;
        self
    }

    pub fn with_two_player_setup(mut self, setup: TwoPlayerSetup) -> Self {
        self.two_player_setup = setup;
        self
    }

    /// Coins dealt to `seat` when `player_count` players sit and `start` acts first.
    pub fn coins_for_seat(
        &self,
        player_count: usize,
        seat: usize,
        start: usize,
    ) -> Result<Coins, ConfigError> {
        if !(2..=6).contains(&player_count) {
            return Err(ConfigError::PlayerCount);
        }
        match self.starting_coins {
            StartingCoins::Official => {
                if player_count == 2 && seat == start {
                    Ok(Self::OFFICIAL_TWO_PLAYER_FIRST)
                } else {
                    Ok(Self::DEFAULT_STARTING)
                }
            }
            StartingCoins::Uniform(coins) => Ok(coins),
            StartingCoins::TwoPlayer { first, second } => {
                if player_count != 2 {
                    return Err(ConfigError::DraftRequiresTwoPlayers);
                }
                if seat == start {
                    Ok(first)
                } else {
                    Ok(second)
                }
            }
        }
    }

    pub fn validate_for_player_count(&self, player_count: usize) -> Result<(), ConfigError> {
        if !(2..=6).contains(&player_count) {
            return Err(ConfigError::PlayerCount);
        }
        if self.two_player_setup == TwoPlayerSetup::OfficialDraft && player_count != 2 {
            return Err(ConfigError::DraftRequiresTwoPlayers);
        }
        if matches!(self.starting_coins, StartingCoins::TwoPlayer { .. }) && player_count != 2 {
            return Err(ConfigError::TwoPlayerFirstCoins);
        }
        let mut paid = 0u16;
        for seat in 0..player_count {
            paid = paid.saturating_add(self.coins_for_seat(player_count, seat, 0)?.get());
        }
        if paid > self.bank.get() {
            return Err(ConfigError::BankTooSmall);
        }
        Ok(())
    }

    fn validate_bank_floor(&self) -> Result<(), ConfigError> {
        for count in 2..=6 {
            if self.two_player_setup == TwoPlayerSetup::OfficialDraft && count != 2 {
                continue;
            }
            if matches!(self.starting_coins, StartingCoins::TwoPlayer { .. }) && count != 2 {
                continue;
            }
            self.validate_for_player_count(count)?;
        }
        Ok(())
    }
}

fn parse_starting_coins(raw: &RawRoomConfig) -> Result<StartingCoins, ConfigError> {
    match (
        raw.starting_coins,
        raw.two_player_first_coins,
        raw.two_player_second_coins,
    ) {
        (None, None, None) => Ok(StartingCoins::Official),
        (Some(uniform), None, None) => Ok(StartingCoins::Uniform(Coins::new(uniform))),
        (None, Some(first), Some(second)) => Ok(StartingCoins::TwoPlayer {
            first: Coins::new(first),
            second: Coins::new(second),
        }),
        (Some(second), Some(first), None) => Ok(StartingCoins::TwoPlayer {
            first: Coins::new(first),
            second: Coins::new(second),
        }),
        _ => Err(ConfigError::StartingCoins),
    }
}

fn parse_timer(raw: Option<u32>) -> Result<Option<TimerMillis>, ConfigError> {
    match raw {
        None => Ok(None),
        Some(0) => Err(ConfigError::TimerZero),
        Some(ms) => Ok(TimerMillis::new(ms)),
    }
}

/// Frozen standard-mode table used to prove variants do not leak into default rooms.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StandardFingerprint {
    pub court: CourtRoles,
    pub two_player_setup: TwoPlayerSetup,
    pub starting_coins: StartingCoins,
    pub coup_cost: Coins,
    pub coup_mandatory_at: Coins,
    pub bank: Coins,
    pub turn_timer: Option<TimerMillis>,
    pub response_timer: Option<TimerMillis>,
    pub steal_block_roles: &'static [crate::role::Role],
    pub exchange_draw: u8,
    pub examine_available: bool,
}

impl RoomConfig {
    pub fn fingerprint(&self) -> StandardFingerprint {
        StandardFingerprint {
            court: self.court,
            two_player_setup: self.two_player_setup,
            starting_coins: self.starting_coins,
            coup_cost: self.coup.cost,
            coup_mandatory_at: self.coup.mandatory_at,
            bank: self.bank,
            turn_timer: self.timers.turn,
            response_timer: self.timers.response,
            steal_block_roles: self.court.steal_block_roles(),
            exchange_draw: match self.court {
                CourtRoles::Ambassador => 2,
                CourtRoles::Inquisitor => 1,
            },
            examine_available: matches!(self.court, CourtRoles::Inquisitor),
        }
    }
}
