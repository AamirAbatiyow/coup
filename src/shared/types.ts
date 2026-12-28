export const CHARACTERS = [
  "duke",
  "assassin",
  "captain",
  "ambassador",
  "contessa",
] as const;

export type Character = (typeof CHARACTERS)[number];

export const ACTION_KINDS = [
  "income",
  "foreign_aid",
  "coup",
  "tax",
  "assassinate",
  "steal",
  "exchange",
] as const;

export type ActionKind = (typeof ACTION_KINDS)[number];

export type Card = {
  id: string;
  character: Character;
};

export type Player = {
  id: string;
  name: string;
  coins: number;
  hand: Card[];
  revealed: Card[];
};

export type PendingAction = {
  actorId: string;
  kind: ActionKind;
  targetId: string | null;
  claim: Character | null;
  paid: number;
};

export type PendingBlock = {
  blockerId: string;
  claim: Character;
};

export type Resume =
  | { kind: "end_turn" }
  | { kind: "continue_after_action_challenge_won"; action: PendingAction }
  | { kind: "resolve_action"; action: PendingAction };

export type Phase =
  | { kind: "lobby" }
  | { kind: "awaiting_action"; actorId: string }
  | {
      kind: "awaiting_response";
      window: "action" | "block";
      action: PendingAction;
      block: PendingBlock | null;
      pendingBlock: PendingBlock | null;
      responded: string[];
      challengeOpen: boolean;
    }
  | { kind: "awaiting_influence_loss"; playerId: string; resume: Resume }
  | { kind: "awaiting_exchange"; playerId: string; pool: Card[] }
  | { kind: "game_over"; winnerId: string };

export type GameState = {
  players: Player[];
  deck: Card[];
  turnIndex: number;
  phase: Phase;
  log: string[];
  rngState: number;
};

export type GameCommand =
  | { type: "action"; action: ActionKind; targetId?: string }
  | { type: "challenge" }
  | { type: "block"; character: Character }
  | { type: "pass" }
  | { type: "lose_influence"; cardId: string }
  | { type: "exchange"; keepIds: [string, string] };

export type ApplyErrorCode =
  | "unknown_player"
  | "wrong_phase"
  | "not_your_turn"
  | "illegal_action"
  | "invalid_target"
  | "invalid_card"
  | "game_over";

export type ApplyResult =
  | { ok: true; state: GameState }
  | { ok: false; code: ApplyErrorCode; message: string };

export type Seat = {
  id: string;
  name: string;
};

export function isAlive(player: Player): boolean {
  return player.hand.length > 0;
}

export function phaseName(phase: Phase): string {
  switch (phase.kind) {
    case "lobby":
      return "Lobby";
    case "awaiting_action":
      return "AwaitingAction";
    case "awaiting_response":
      return "AwaitingResponse";
    case "awaiting_influence_loss":
      return "AwaitingInfluenceLoss";
    case "awaiting_exchange":
      return "AwaitingExchange";
    case "game_over":
      return "GameOver";
  }
}
