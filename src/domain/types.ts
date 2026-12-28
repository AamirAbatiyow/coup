export const CHARACTERS = [
  "Duke",
  "Assassin",
  "Captain",
  "Ambassador",
  "Contessa",
] as const;

export type Character = (typeof CHARACTERS)[number];

export const ACTION_TYPES = [
  "Income",
  "ForeignAid",
  "Coup",
  "Tax",
  "Assassinate",
  "Steal",
  "Exchange",
] as const;

export type ActionType = (typeof ACTION_TYPES)[number];

export type Card = {
  id: string;
  character: Character;
};

export type PlayerState = {
  id: string;
  name: string;
  coins: number;
  /** Face-down influence. Hidden from other players. */
  influence: Card[];
  /** Face-up lost influence. Public. */
  revealed: Card[];
  alive: boolean;
};

export type DeclaredAction =
  | { type: "Income" }
  | { type: "ForeignAid" }
  | { type: "Coup"; targetId: string }
  | { type: "Tax" }
  | { type: "Assassinate"; targetId: string }
  | { type: "Steal"; targetId: string }
  | { type: "Exchange" };

export type ResponseWindow = "challenge" | "block";

export type Resume =
  | { type: "NextTurn" }
  | { type: "ContinueAction" }
  | { type: "ActionSucceeds" }
  | { type: "ChallengedActionFails" }
  | { type: "BlockedActionFails" };

export type Phase =
  | { type: "AwaitingAction"; playerId: string }
  | {
      type: "AwaitingActionResponse";
      actorId: string;
      action: DeclaredAction;
      window: ResponseWindow;
      waitingOn: string[];
      passed: string[];
    }
  | {
      type: "AwaitingBlockResponse";
      actorId: string;
      action: DeclaredAction;
      blockerId: string;
      claim: Character;
      waitingOn: string[];
      passed: string[];
    }
  | {
      type: "AwaitingInfluenceLoss";
      playerId: string;
      remaining: number;
      reason: string;
      resume: Resume;
    }
  | {
      type: "AwaitingExchangeSelection";
      playerId: string;
      drawn: Card[];
    }
  | { type: "GameOver"; winnerId: string };

export type Command =
  | { type: "DeclareAction"; action: DeclaredAction }
  | { type: "Challenge" }
  | { type: "Pass" }
  | { type: "Block"; claim: Character }
  | { type: "LoseInfluence"; cardIndex: number }
  | { type: "Exchange"; keepIndices: number[] };

export type LoggedCommand = {
  playerId: string;
  command: Command;
};

export type GameEvent = {
  t: number;
  text: string;
};

export type RngState = {
  s: number;
};

export type GameState = {
  seed: number;
  rng: RngState;
  players: PlayerState[];
  deck: Card[];
  treasury: number;
  startingCoinsTotal: number;
  phase: Phase;
  turn: number;
  log: LoggedCommand[];
  events: GameEvent[];
  eventSeq: number;
};

export type PlayerSetup = {
  id: string;
  name: string;
};

export type PublicCard = {
  character: Character;
};

export type ProjectedPlayer = {
  id: string;
  name: string;
  coins: number;
  alive: boolean;
  faceDownCount: number;
  revealed: Character[];
  /** Present only for the viewing player. */
  influence?: Character[];
};

export type LegalChoice =
  | { type: "DeclareAction"; action: DeclaredAction; label: string }
  | { type: "Challenge"; label: string }
  | { type: "Pass"; label: string }
  | { type: "Block"; claim: Character; label: string }
  | { type: "LoseInfluence"; cardIndex: number; character: Character; label: string }
  | {
      type: "Exchange";
      keepIndices: number[];
      label: string;
    };

export type ProjectedPhase =
  | { type: "AwaitingAction"; playerId: string }
  | {
      type: "AwaitingActionResponse";
      actorId: string;
      action: DeclaredAction;
      window: ResponseWindow;
      waitingOn: string[];
      passed: string[];
    }
  | {
      type: "AwaitingBlockResponse";
      actorId: string;
      action: DeclaredAction;
      blockerId: string;
      claim: Character;
      waitingOn: string[];
      passed: string[];
    }
  | {
      type: "AwaitingInfluenceLoss";
      playerId: string;
      remaining: number;
      reason: string;
    }
  | {
      type: "AwaitingExchangeSelection";
      playerId: string;
      /** Visible only to the exchanging player. */
      pool?: Character[];
      keepCount?: number;
    }
  | { type: "GameOver"; winnerId: string };

export type BluffVia = "action" | "block";

export type BluffOutcome = "stood" | "caught" | "proved";

export type KeyBluff = {
  turn: number;
  playerId: string;
  playerName: string;
  claim: Character;
  via: BluffVia;
  actionType: ActionType;
  heldClaim: boolean;
  challengedById: string | null;
  challengedByName: string | null;
  outcome: BluffOutcome;
  headline: string;
};

export type PostGameSeat = {
  id: string;
  name: string;
  alive: boolean;
  coins: number;
  remaining: Character[];
  lost: Character[];
};

export type PostGameReveal = {
  winnerId: string;
  winnerName: string;
  seats: PostGameSeat[];
  bluffs: KeyBluff[];
};

export type ProjectedGame = {
  youId: string;
  seed: number | null;
  turn: number;
  treasury: number;
  deckCount: number;
  phase: ProjectedPhase;
  players: ProjectedPlayer[];
  events: GameEvent[];
  legal: LegalChoice[];
  twoPlayerStartingCoinRule: boolean;
  /** Present only after the game ends. Hidden cards stay hidden until then. */
  postGame: PostGameReveal | null;
};

export class GameError extends Error {
  constructor(message: string) {
    super(message);
    this.name = "GameError";
  }
}

export function assertNever(value: never, message?: string): never {
  throw new Error(message ?? `Unhandled variant: ${JSON.stringify(value)}`);
}
