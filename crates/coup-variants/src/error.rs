use crate::ids::PlayerId;
use crate::role::Role;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConfigError {
    UnknownRuleset,
    UnknownTwoPlayerSetup,
    PlayerCount,
    DraftRequiresTwoPlayers,
    StartingCoins,
    TwoPlayerFirstCoins,
    CoupCost,
    MandatoryCoupBelowCost,
    BankTooSmall,
    TimerZero,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ApplyError {
    GameOver,
    UnknownPlayer,
    Eliminated,
    WrongPhase,
    NotActor,
    MustCoup,
    InsufficientCoins,
    InvalidTarget,
    CannotTargetSelf,
    AlreadyResponded,
    CannotChallengeSelf,
    InvalidBlockRole { role: Role },
    NotEligibleToBlock,
    CannotProve,
    InvalidInfluenceIndex,
    InvalidReturnCards,
    InvalidDraftPick,
    CourtTooSmall,
    ActionUnavailable,
    NotYourResponse { player: PlayerId },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SetupError {
    Config(ConfigError),
    PlayerCount,
    StartingPlayerMissing,
    BankTooSmall,
}
