export const CHARACTERS = [
  "Duke",
  "Assassin",
  "Captain",
  "Ambassador",
  "Contessa",
] as const;

export type Character = (typeof CHARACTERS)[number];

export type PlayerId = string;
export type CardId = string;
export type CommandId = string;

export type Card = {
  readonly id: CardId;
  readonly character: Character;
};

export type Influence = {
  readonly card: Card;
  readonly revealed: boolean;
};

export type LobbyPlayer = {
  readonly id: PlayerId;
  readonly name: string;
  readonly connected: boolean;
};

export type SeatedPlayer = {
  readonly id: PlayerId;
  readonly name: string;
  readonly connected: boolean;
  readonly coins: number;
  readonly influences: readonly [Influence, Influence];
};

export type ActionKind =
  | "income"
  | "foreign_aid"
  | "coup"
  | "tax"
  | "assassinate"
  | "steal"
  | "exchange";

export type DeclaredAction =
  | { readonly kind: "income" }
  | { readonly kind: "foreign_aid" }
  | { readonly kind: "coup"; readonly targetId: PlayerId }
  | { readonly kind: "tax" }
  | { readonly kind: "assassinate"; readonly targetId: PlayerId }
  | { readonly kind: "steal"; readonly targetId: PlayerId }
  | { readonly kind: "exchange" };

export type BlockKind = "duke" | "contessa" | "captain" | "ambassador";

export type InfluenceLossReason =
  | "coup"
  | "assassinate"
  | "failed_challenge"
  | "lost_challenge";

export type Continuation =
  | { readonly type: "end_turn"; readonly actorId: PlayerId }
  | {
      readonly type: "open_block_window";
      readonly actorId: PlayerId;
      readonly action: DeclaredAction;
      readonly coinsPaid: number;
    }
  | {
      readonly type: "resolve_action";
      readonly actorId: PlayerId;
      readonly action: DeclaredAction;
      readonly coinsPaid: number;
    }
  | {
      readonly type: "after_successful_block";
      readonly actorId: PlayerId;
    };

export type ChallengeSubject =
  | {
      readonly kind: "action";
      readonly claimantId: PlayerId;
      readonly claimed: Character;
      readonly actorId: PlayerId;
      readonly action: DeclaredAction;
      readonly coinsPaid: number;
    }
  | {
      readonly kind: "block";
      readonly claimantId: PlayerId;
      readonly claimed: Character;
      readonly actorId: PlayerId;
      readonly action: DeclaredAction;
      readonly coinsPaid: number;
      readonly blockKind: BlockKind;
    };

export type Phase =
  | { readonly type: "lobby" }
  | { readonly type: "awaiting_action"; readonly actorId: PlayerId }
  | {
      readonly type: "challenge_window";
      readonly subject: ChallengeSubject;
      readonly pendingPlayerIds: readonly PlayerId[];
      readonly passedPlayerIds: readonly PlayerId[];
    }
  | {
      readonly type: "block_window";
      readonly actorId: PlayerId;
      readonly action: DeclaredAction;
      readonly coinsPaid: number;
      readonly eligibleBlockerIds: readonly PlayerId[];
      readonly allowedBlocks: readonly BlockKind[];
      readonly pendingPlayerIds: readonly PlayerId[];
      readonly passedPlayerIds: readonly PlayerId[];
    }
  | {
      readonly type: "awaiting_influence_loss";
      readonly playerId: PlayerId;
      readonly reason: InfluenceLossReason;
      readonly continuation: Continuation;
    }
  | {
      readonly type: "awaiting_exchange";
      readonly playerId: PlayerId;
      readonly drawn: readonly [Card, Card];
      readonly keepCount: 1 | 2;
    }
  | { readonly type: "game_over"; readonly winnerId: PlayerId };

export type LobbyState = {
  readonly status: "lobby";
  readonly gameId: string;
  readonly version: number;
  readonly hostId: PlayerId | null;
  readonly players: readonly LobbyPlayer[];
  readonly log: readonly PublicLogEntry[];
};

export type ActiveState = {
  readonly status: "playing" | "finished";
  readonly gameId: string;
  readonly version: number;
  readonly hostId: PlayerId;
  readonly rng: number;
  readonly seed: number;
  readonly players: readonly SeatedPlayer[];
  readonly seating: readonly PlayerId[];
  readonly deck: readonly Card[];
  readonly phase: Exclude<Phase, { type: "lobby" }>;
  readonly turnNumber: number;
  readonly log: readonly PublicLogEntry[];
};

export type GameState = LobbyState | ActiveState;

export type PublicLogEntry = {
  readonly version: number;
  readonly text: string;
};

export type RejectionCode =
  | "invalid_command"
  | "wrong_phase"
  | "not_host"
  | "not_enough_players"
  | "too_many_players"
  | "duplicate_player"
  | "unknown_player"
  | "game_in_progress"
  | "not_your_turn"
  | "must_coup"
  | "cannot_afford"
  | "invalid_target"
  | "not_eligible"
  | "already_passed"
  | "invalid_block"
  | "invalid_card"
  | "invalid_exchange"
  | "name_taken"
  | "invalid_name";

export type Rejection = {
  readonly code: RejectionCode;
  readonly message: string;
};

export type ApplySuccess = {
  readonly ok: true;
  readonly state: GameState;
  readonly events: readonly DomainEvent[];
};

export type ApplyFailure = {
  readonly ok: false;
  readonly rejection: Rejection;
};

export type ApplyResult = ApplySuccess | ApplyFailure;

export type DomainEvent =
  | {
      readonly type: "player_joined";
      readonly playerId: PlayerId;
      readonly name: string;
    }
  | {
      readonly type: "player_connection_changed";
      readonly playerId: PlayerId;
      readonly connected: boolean;
    }
  | { readonly type: "host_changed"; readonly hostId: PlayerId }
  | {
      readonly type: "game_started";
      readonly seed: number;
      readonly rng: number;
      readonly seating: readonly PlayerId[];
      readonly players: readonly SeatedPlayer[];
      readonly deck: readonly Card[];
      readonly firstActorId: PlayerId;
    }
  | {
      readonly type: "action_declared";
      readonly actorId: PlayerId;
      readonly action: DeclaredAction;
      readonly claimed: Character | null;
      readonly coinsPaid: number;
    }
  | {
      readonly type: "coins_changed";
      readonly playerId: PlayerId;
      readonly delta: number;
      readonly coins: number;
    }
  | {
      readonly type: "challenge_window_opened";
      readonly subject: ChallengeSubject;
      readonly pendingPlayerIds: readonly PlayerId[];
    }
  | {
      readonly type: "block_window_opened";
      readonly actorId: PlayerId;
      readonly action: DeclaredAction;
      readonly coinsPaid: number;
      readonly eligibleBlockerIds: readonly PlayerId[];
      readonly allowedBlocks: readonly BlockKind[];
      readonly pendingPlayerIds: readonly PlayerId[];
    }
  | {
      readonly type: "player_passed";
      readonly playerId: PlayerId;
      readonly window: "challenge" | "block";
    }
  | {
      readonly type: "challenge_declared";
      readonly challengerId: PlayerId;
      readonly claimantId: PlayerId;
      readonly claimed: Character;
    }
  | {
      readonly type: "challenge_won_by_claimant";
      readonly claimantId: PlayerId;
      readonly challengerId: PlayerId;
      readonly claimed: Character;
      readonly returnedCardId: CardId;
      readonly drawnCard: Card;
      readonly rng: number;
      readonly deck: readonly Card[];
    }
  | {
      readonly type: "challenge_won_by_challenger";
      readonly claimantId: PlayerId;
      readonly challengerId: PlayerId;
      readonly claimed: Character;
    }
  | {
      readonly type: "block_declared";
      readonly blockerId: PlayerId;
      readonly blockKind: BlockKind;
      readonly claimed: Character;
    }
  | { readonly type: "action_blocked"; readonly actorId: PlayerId }
  | {
      readonly type: "action_resolved";
      readonly actorId: PlayerId;
      readonly action: DeclaredAction;
    }
  | {
      readonly type: "coins_stolen";
      readonly actorId: PlayerId;
      readonly targetId: PlayerId;
      readonly amount: number;
    }
  | {
      readonly type: "exchange_drawn";
      readonly playerId: PlayerId;
      readonly drawn: readonly [Card, Card];
      readonly deck: readonly Card[];
    }
  | {
      readonly type: "exchange_completed";
      readonly playerId: PlayerId;
      readonly kept: readonly Card[];
      readonly returned: readonly Card[];
      readonly deck: readonly Card[];
      readonly rng: number;
    }
  | {
      readonly type: "influence_loss_required";
      readonly playerId: PlayerId;
      readonly reason: InfluenceLossReason;
      readonly continuation: Continuation;
    }
  | {
      readonly type: "influence_revealed";
      readonly playerId: PlayerId;
      readonly cardId: CardId;
      readonly character: Character;
      readonly reason: InfluenceLossReason;
    }
  | {
      readonly type: "player_eliminated";
      readonly playerId: PlayerId;
      readonly coinsReturned: number;
    }
  | {
      readonly type: "turn_advanced";
      readonly actorId: PlayerId;
      readonly turnNumber: number;
    }
  | { readonly type: "game_over"; readonly winnerId: PlayerId }
  | {
      readonly type: "rematch_started";
      readonly seed: number;
      readonly rng: number;
      readonly seating: readonly PlayerId[];
      readonly players: readonly SeatedPlayer[];
      readonly deck: readonly Card[];
      readonly firstActorId: PlayerId;
    }
  | { readonly type: "log"; readonly text: string };
