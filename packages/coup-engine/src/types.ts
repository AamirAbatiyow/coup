export type PlayerId = string & { readonly __brand: "PlayerId" };
export type CardId = string & { readonly __brand: "CardId" };

export const ROLES = [
  "duke",
  "assassin",
  "captain",
  "ambassador",
  "contessa",
] as const;

export type Role = (typeof ROLES)[number];

export const COPIES_PER_ROLE = 3;
export const CARD_COUNT = ROLES.length * COPIES_PER_ROLE;
export const DEFAULT_BANK = 50;
export const STARTING_INFLUENCE = 2;
export const COUP_COST = 7;
export const ASSASSINATE_COST = 3;
export const MUST_COUP_COINS = 10;

export type Card = {
  readonly id: CardId;
  readonly role: Role;
};

export type PlayerState = {
  readonly id: PlayerId;
  readonly coins: number;
  readonly influences: readonly Card[];
  readonly revealed: readonly Card[];
};

export type Action =
  | { readonly kind: "income" }
  | { readonly kind: "foreignAid" }
  | { readonly kind: "coup"; readonly target: PlayerId }
  | { readonly kind: "tax" }
  | { readonly kind: "assassinate"; readonly target: PlayerId }
  | { readonly kind: "steal"; readonly target: PlayerId }
  | { readonly kind: "exchange" };

export type ActionKind = Action["kind"];

export type ChallengeSource = "action" | "block";

export type Continuation =
  | { readonly kind: "endTurn" }
  | { readonly kind: "openBlockOrResolve"; readonly action: Action; readonly actor: PlayerId }
  | { readonly kind: "resolveAction"; readonly action: Action; readonly actor: PlayerId }
  | { readonly kind: "cancelAction"; readonly action: Action; readonly actor: PlayerId }
  | { readonly kind: "blockSucceeded" }
  | {
      readonly kind: "afterFailedBlockChallenge";
      readonly action: Action;
      readonly actor: PlayerId;
    };

export type Phase =
  | { readonly kind: "awaitAction"; readonly actor: PlayerId }
  | {
      readonly kind: "awaitActionChallenge";
      readonly actor: PlayerId;
      readonly action: Action;
      readonly claimedRole: Role;
      readonly pending: readonly PlayerId[];
    }
  | {
      readonly kind: "awaitProve";
      readonly claimant: PlayerId;
      readonly challenger: PlayerId;
      readonly claimedRole: Role;
      readonly source: ChallengeSource;
      readonly action: Action;
      readonly actor: PlayerId;
    }
  | {
      readonly kind: "awaitBlock";
      readonly actor: PlayerId;
      readonly action: Action;
      readonly pending: readonly PlayerId[];
    }
  | {
      readonly kind: "awaitBlockChallenge";
      readonly actor: PlayerId;
      readonly action: Action;
      readonly blocker: PlayerId;
      readonly claimedRole: Role;
      readonly pending: readonly PlayerId[];
    }
  | {
      readonly kind: "awaitLoseInfluence";
      readonly actor: PlayerId;
      readonly player: PlayerId;
      readonly then: Continuation;
    }
  | {
      readonly kind: "awaitExchange";
      readonly actor: PlayerId;
      readonly drawn: readonly Card[];
    }
  | { readonly kind: "gameOver"; readonly winner: PlayerId };

export type GameState = {
  readonly players: readonly PlayerState[];
  readonly deck: readonly Card[];
  readonly treasury: number;
  readonly bank: number;
  readonly phase: Phase;
  readonly actor: PlayerId;
  readonly turn: number;
};

export type Command =
  | { readonly kind: "income" }
  | { readonly kind: "foreignAid" }
  | { readonly kind: "coup"; readonly target: PlayerId }
  | { readonly kind: "tax" }
  | { readonly kind: "assassinate"; readonly target: PlayerId }
  | { readonly kind: "steal"; readonly target: PlayerId }
  | { readonly kind: "exchange" }
  | { readonly kind: "challenge" }
  | { readonly kind: "pass" }
  | { readonly kind: "block"; readonly role: Role }
  | { readonly kind: "prove"; readonly influenceIndex: number }
  | { readonly kind: "concede" }
  | { readonly kind: "reveal"; readonly influenceIndex: number }
  | { readonly kind: "returnCards"; readonly cardIds: readonly [CardId, CardId] };

export type ErrorCode =
  | "gameOver"
  | "unknownPlayer"
  | "eliminated"
  | "wrongPhase"
  | "notActor"
  | "mustCoup"
  | "insufficientCoins"
  | "invalidTarget"
  | "cannotTargetSelf"
  | "alreadyResponded"
  | "cannotChallengeSelf"
  | "invalidBlockRole"
  | "notEligibleToBlock"
  | "cannotProve"
  | "invalidInfluenceIndex"
  | "invalidReturnCards"
  | "invalidSetup";

export type EngineError = {
  readonly code: ErrorCode;
  readonly message: string;
};

export type ApplyOk = { readonly ok: true; readonly state: GameState };
export type ApplyErr = { readonly ok: false; readonly error: EngineError };
export type ApplyResult = ApplyOk | ApplyErr;

export type Rng = {
  next(): number;
};

export type LegalMove = {
  readonly playerId: PlayerId;
  readonly command: Command;
};

export type ProjectedCard =
  | { readonly visibility: "visible"; readonly id: CardId; readonly role: Role }
  | { readonly visibility: "hidden" };

export type ProjectedPlayer = {
  readonly id: PlayerId;
  readonly coins: number;
  readonly influenceCount: number;
  readonly influences: readonly ProjectedCard[];
  readonly revealed: readonly Card[];
  readonly eliminated: boolean;
};

export type ProjectedPhase =
  | Phase
  | {
      readonly kind: "awaitExchange";
      readonly actor: PlayerId;
      readonly drawn: readonly ProjectedCard[];
      readonly drawnCount: number;
    };

export type ProjectedState = {
  readonly players: readonly ProjectedPlayer[];
  readonly deckCount: number;
  readonly treasury: number;
  readonly bank: number;
  readonly phase: ProjectedPhase;
  readonly actor: PlayerId;
  readonly turn: number;
};

export type GameSetupPlayer = {
  readonly id: string;
  readonly coins: number;
  readonly influences: readonly Role[];
  readonly revealed?: readonly Role[];
};

export type GameSetup = {
  readonly players: readonly GameSetupPlayer[];
  readonly deck: readonly Role[];
  readonly treasury: number;
  readonly actor: string;
  readonly bank?: number;
};

export function isPlayerId(value: string): value is PlayerId {
  return value.length > 0;
}

export function isCardId(value: string): value is CardId {
  return value.length > 0;
}

export function isRole(value: string): value is Role {
  return (ROLES as readonly string[]).includes(value);
}

export function isAlive(player: PlayerState): boolean {
  return player.influences.length > 0;
}
