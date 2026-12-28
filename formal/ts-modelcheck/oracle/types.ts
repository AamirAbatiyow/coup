/** Independent Coup oracle types. These are not imported from @coup/engine. */

export const ORACLE_ROLES = [
  "duke",
  "assassin",
  "captain",
  "ambassador",
  "contessa",
] as const;

export type OracleRole = (typeof ORACLE_ROLES)[number];

export const ORACLE_COPIES_PER_ROLE = 3;
export const ORACLE_CARD_COUNT = ORACLE_ROLES.length * ORACLE_COPIES_PER_ROLE;
export const ORACLE_DEFAULT_BANK = 50;
export const ORACLE_COUP_COST = 7;
export const ORACLE_ASSASSINATE_COST = 3;
export const ORACLE_MUST_COUP_COINS = 10;
export const ORACLE_STARTING_INFLUENCE = 2;

export type OracleCard = {
  readonly id: string;
  readonly role: OracleRole;
};

export type OraclePlayer = {
  readonly id: string;
  readonly coins: number;
  readonly influences: readonly OracleCard[];
  readonly revealed: readonly OracleCard[];
};

export type OracleAction =
  | { readonly kind: "income" }
  | { readonly kind: "foreignAid" }
  | { readonly kind: "coup"; readonly target: string }
  | { readonly kind: "tax" }
  | { readonly kind: "assassinate"; readonly target: string }
  | { readonly kind: "steal"; readonly target: string }
  | { readonly kind: "exchange" };

export type OracleContinuation =
  | { readonly kind: "endTurn" }
  | {
      readonly kind: "openBlockOrResolve";
      readonly action: OracleAction;
      readonly actor: string;
    }
  | {
      readonly kind: "resolveAction";
      readonly action: OracleAction;
      readonly actor: string;
    }
  | {
      readonly kind: "cancelAction";
      readonly action: OracleAction;
      readonly actor: string;
    }
  | { readonly kind: "blockSucceeded" }
  | {
      readonly kind: "afterFailedBlockChallenge";
      readonly action: OracleAction;
      readonly actor: string;
    };

export type OraclePhase =
  | { readonly kind: "awaitAction"; readonly actor: string }
  | {
      readonly kind: "awaitActionChallenge";
      readonly actor: string;
      readonly action: OracleAction;
      readonly claimedRole: OracleRole;
      readonly pending: readonly string[];
    }
  | {
      readonly kind: "awaitProve";
      readonly claimant: string;
      readonly challenger: string;
      readonly claimedRole: OracleRole;
      readonly source: "action" | "block";
      readonly action: OracleAction;
      readonly actor: string;
    }
  | {
      readonly kind: "awaitBlock";
      readonly actor: string;
      readonly action: OracleAction;
      readonly pending: readonly string[];
    }
  | {
      readonly kind: "awaitBlockChallenge";
      readonly actor: string;
      readonly action: OracleAction;
      readonly blocker: string;
      readonly claimedRole: OracleRole;
      readonly pending: readonly string[];
    }
  | {
      readonly kind: "awaitLoseInfluence";
      readonly actor: string;
      readonly player: string;
      readonly then: OracleContinuation;
    }
  | {
      readonly kind: "awaitExchange";
      readonly actor: string;
      readonly drawn: readonly OracleCard[];
    }
  | { readonly kind: "gameOver"; readonly winner: string };

export type OracleState = {
  readonly players: readonly OraclePlayer[];
  readonly deck: readonly OracleCard[];
  readonly treasury: number;
  readonly bank: number;
  readonly phase: OraclePhase;
  readonly actor: string;
  readonly turn: number;
};

export type OracleCommand =
  | { readonly kind: "income" }
  | { readonly kind: "foreignAid" }
  | { readonly kind: "coup"; readonly target: string }
  | { readonly kind: "tax" }
  | { readonly kind: "assassinate"; readonly target: string }
  | { readonly kind: "steal"; readonly target: string }
  | { readonly kind: "exchange" }
  | { readonly kind: "challenge" }
  | { readonly kind: "pass" }
  | { readonly kind: "block"; readonly role: OracleRole }
  | { readonly kind: "prove"; readonly influenceIndex: number }
  | { readonly kind: "concede" }
  | { readonly kind: "reveal"; readonly influenceIndex: number }
  | { readonly kind: "returnCards"; readonly cardIds: readonly [string, string] };

export type OracleRng = {
  next(): number;
};

export type OracleApplyOk = { readonly ok: true; readonly state: OracleState };
export type OracleApplyErr = {
  readonly ok: false;
  readonly code: string;
  readonly message: string;
};
export type OracleApplyResult = OracleApplyOk | OracleApplyErr;

export type OracleLegalMove = {
  readonly playerId: string;
  readonly command: OracleCommand;
};

export type OracleProjectedCard =
  | { readonly visibility: "visible"; readonly id: string; readonly role: OracleRole }
  | { readonly visibility: "hidden" };

export type OracleProjectedPlayer = {
  readonly id: string;
  readonly coins: number;
  readonly influenceCount: number;
  readonly influences: readonly OracleProjectedCard[];
  readonly revealed: readonly OracleCard[];
  readonly eliminated: boolean;
};

export type OracleProjectedPhase =
  | OraclePhase
  | {
      readonly kind: "awaitExchange";
      readonly actor: string;
      readonly drawn: readonly OracleProjectedCard[];
      readonly drawnCount: number;
    };

export type OracleProjectedState = {
  readonly players: readonly OracleProjectedPlayer[];
  readonly deckCount: number;
  readonly treasury: number;
  readonly bank: number;
  readonly phase: OracleProjectedPhase;
  readonly actor: string;
  readonly turn: number;
};

export type OracleSetupPlayer = {
  readonly id: string;
  readonly coins: number;
  readonly influences: readonly OracleRole[];
  readonly revealed?: readonly OracleRole[];
};

export type OracleSetup = {
  readonly players: readonly OracleSetupPlayer[];
  readonly deck: readonly OracleRole[];
  readonly treasury: number;
  readonly actor: string;
  readonly bank?: number;
};

export function oracleIsRole(value: string): value is OracleRole {
  return (ORACLE_ROLES as readonly string[]).includes(value);
}

export function oracleAlive(player: OraclePlayer): boolean {
  return player.influences.length > 0;
}
