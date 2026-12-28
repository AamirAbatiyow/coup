import type { CardId, PlayerId } from "./ids.js";

export const CHARACTERS = [
  "duke",
  "assassin",
  "captain",
  "ambassador",
  "contessa",
] as const;

export type Character = (typeof CHARACTERS)[number];

export type Card = {
  id: CardId;
  character: Character;
  revealed: boolean;
};

export type Player = {
  id: PlayerId;
  name: string;
  coins: number;
  cards: Card[];
  alive: boolean;
};

export type CharacterAction =
  | { kind: "tax" }
  | { kind: "assassinate"; targetId: PlayerId }
  | { kind: "steal"; targetId: PlayerId }
  | { kind: "exchange" };

export type Action =
  | { kind: "income" }
  | { kind: "foreignAid" }
  | { kind: "coup"; targetId: PlayerId }
  | CharacterAction;

export type BlockClaim = "duke" | "captain" | "ambassador" | "contessa";

export type Block = {
  blockerId: PlayerId;
  claim: BlockClaim;
};

export type ChallengeSubject =
  | { kind: "action"; action: CharacterAction; actorId: PlayerId }
  | { kind: "block"; action: Action; block: Block };

export type Resume =
  | { kind: "endTurn" }
  | { kind: "succeedAction"; action: CharacterAction }
  | { kind: "openTargetBlock"; action: Extract<CharacterAction, { kind: "assassinate" | "steal" }> }
  | { kind: "blockHolds"; action: Action }
  | { kind: "blockFails"; action: Action }
  | { kind: "assassinateTarget"; targetId: PlayerId }
  | { kind: "afterFailedActionChallenge"; action: CharacterAction };

export type GamePhase =
  | { kind: "awaitingAction"; actorId: PlayerId }
  | {
      kind: "awaitingChallenge";
      action: CharacterAction;
      pendingPlayerIds: PlayerId[];
      passedPlayerIds: PlayerId[];
    }
  | {
      kind: "awaitingBlock";
      action: Extract<Action, { kind: "foreignAid" | "assassinate" | "steal" }>;
      pendingPlayerIds: PlayerId[];
      passedPlayerIds: PlayerId[];
    }
  | {
      kind: "awaitingBlockChallenge";
      action: Action;
      block: Block;
      pendingPlayerIds: PlayerId[];
      passedPlayerIds: PlayerId[];
    }
  | {
      kind: "awaitingProof";
      challengedId: PlayerId;
      matchingCardIds: CardId[];
      subject: ChallengeSubject;
      challengerId: PlayerId;
    }
  | {
      kind: "awaitingLoseInfluence";
      playerId: PlayerId;
      remainingLosses: number;
      resume: Resume;
    }
  | { kind: "awaitingExchange"; playerId: PlayerId; drawn: Card[] }
  | { kind: "gameOver"; winnerId: PlayerId };

export type GameCommand =
  | { kind: "income" }
  | { kind: "foreignAid" }
  | { kind: "coup"; targetId: PlayerId }
  | { kind: "tax" }
  | { kind: "assassinate"; targetId: PlayerId }
  | { kind: "steal"; targetId: PlayerId }
  | { kind: "exchange" }
  | { kind: "pass" }
  | { kind: "challenge" }
  | { kind: "block"; claim: BlockClaim }
  | { kind: "prove"; cardId: CardId }
  | { kind: "concede" }
  | { kind: "loseInfluence"; cardId: CardId }
  | { kind: "exchangeReturn"; cardIds: CardId[] };

export type LogEvent =
  | { kind: "gameStarted"; actorId: PlayerId }
  | { kind: "action"; actorId: PlayerId; action: Action }
  | { kind: "pass"; playerId: PlayerId }
  | { kind: "challenge"; challengerId: PlayerId; challengedId: PlayerId }
  | { kind: "block"; blockerId: PlayerId; claim: BlockClaim }
  | { kind: "prove"; playerId: PlayerId; character: Character }
  | { kind: "challengeFailed"; playerId: PlayerId }
  | { kind: "loseInfluence"; playerId: PlayerId; character: Character }
  | { kind: "eliminated"; playerId: PlayerId }
  | { kind: "coins"; playerId: PlayerId; coins: number }
  | { kind: "steal"; actorId: PlayerId; targetId: PlayerId; amount: number }
  | { kind: "exchange"; playerId: PlayerId }
  | { kind: "refund"; playerId: PlayerId; amount: number }
  | { kind: "turn"; actorId: PlayerId }
  | { kind: "winner"; winnerId: PlayerId };

export type Rng = () => number;

export type GameState = {
  players: Player[];
  court: Card[];
  phase: GamePhase;
  actorId: PlayerId;
  log: LogEvent[];
  rng: Rng;
};

export type ApplyResult =
  | { ok: true; state: GameState }
  | { ok: false; error: string };

export type PublicCard =
  | { visibility: "hidden" }
  | { visibility: "revealed"; id: CardId; character: Character };

export type OwnCard = {
  id: CardId;
  character: Character;
  revealed: boolean;
};

export type PlayerView = {
  id: PlayerId;
  name: string;
  coins: number;
  alive: boolean;
  cards: PublicCard[];
  hiddenCount: number;
};

export type SelfView = PlayerView & {
  hand: OwnCard[];
};

export type ExchangeView =
  | { visible: false; playerId: PlayerId; drawnCount: number }
  | { visible: true; playerId: PlayerId; drawn: OwnCard[]; options: OwnCard[] };

export type PhaseView =
  | { kind: "awaitingAction"; actorId: PlayerId }
  | {
      kind: "awaitingChallenge";
      action: CharacterAction;
      pendingPlayerIds: PlayerId[];
      passedPlayerIds: PlayerId[];
    }
  | {
      kind: "awaitingBlock";
      action: Extract<Action, { kind: "foreignAid" | "assassinate" | "steal" }>;
      pendingPlayerIds: PlayerId[];
      passedPlayerIds: PlayerId[];
    }
  | {
      kind: "awaitingBlockChallenge";
      action: Action;
      block: Block;
      pendingPlayerIds: PlayerId[];
      passedPlayerIds: PlayerId[];
    }
  | {
      kind: "awaitingProof";
      challengedId: PlayerId;
      matchingCount: number;
      subject: ChallengeSubject;
      challengerId: PlayerId;
    }
  | {
      kind: "awaitingLoseInfluence";
      playerId: PlayerId;
      remainingLosses: number;
    }
  | { kind: "awaitingExchange"; exchange: ExchangeView }
  | { kind: "gameOver"; winnerId: PlayerId };

export type GameView = {
  you: PlayerId;
  players: PlayerView[];
  self: SelfView;
  phase: PhaseView;
  actorId: PlayerId;
  courtCount: number;
  log: LogEvent[];
  legalCommands: GameCommand[];
};
