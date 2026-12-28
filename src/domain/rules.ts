import {
  CHARACTERS,
  type ActionType,
  type Character,
  type DeclaredAction,
  type GameState,
  type PlayerState,
} from "./types.js";

export const MIN_PLAYERS = 2;
export const MAX_PLAYERS = 6;
export const STARTING_COINS = 2;
export const TWO_PLAYER_STARTING_PLAYER_COINS = 1;
export const TREASURY_SIZE = 50;
export const COUP_COST = 7;
export const ASSASSINATE_COST = 3;
export const FORCED_COUP_COINS = 10;
export const COPIES_PER_CHARACTER = 3;

export const ACTION_CLAIM: Record<ActionType, Character | null> = {
  Income: null,
  ForeignAid: null,
  Coup: null,
  Tax: "Duke",
  Assassinate: "Assassin",
  Steal: "Captain",
  Exchange: "Ambassador",
};

export function actionClaim(action: DeclaredAction): Character | null {
  return ACTION_CLAIM[action.type];
}

export function actionTargetId(action: DeclaredAction): string | null {
  switch (action.type) {
    case "Coup":
    case "Assassinate":
    case "Steal":
      return action.targetId;
    case "Income":
    case "ForeignAid":
    case "Tax":
    case "Exchange":
      return null;
    default: {
      const _exhaustive: never = action;
      return _exhaustive;
    }
  }
}

export function isBlockable(action: DeclaredAction): boolean {
  switch (action.type) {
    case "ForeignAid":
    case "Assassinate":
    case "Steal":
      return true;
    case "Income":
    case "Coup":
    case "Tax":
    case "Exchange":
      return false;
    default: {
      const _exhaustive: never = action;
      return _exhaustive;
    }
  }
}

export function blockClaimsFor(
  action: DeclaredAction,
  blockerId: string,
): Character[] {
  switch (action.type) {
    case "ForeignAid":
      return ["Duke"];
    case "Assassinate":
      return blockerId === action.targetId ? ["Contessa"] : [];
    case "Steal":
      return blockerId === action.targetId ? ["Captain", "Ambassador"] : [];
    case "Income":
    case "Coup":
    case "Tax":
    case "Exchange":
      return [];
    default: {
      const _exhaustive: never = action;
      return _exhaustive;
    }
  }
}

export function livingPlayers(state: GameState): PlayerState[] {
  return state.players.filter((p) => p.alive);
}

export function getPlayer(state: GameState, playerId: string): PlayerState {
  const player = state.players.find((p) => p.id === playerId);
  if (!player) {
    throw new Error(`Unknown player ${playerId}`);
  }
  return player;
}

export function othersLiving(state: GameState, playerId: string): PlayerState[] {
  return livingPlayers(state).filter((p) => p.id !== playerId);
}

export function nextLivingPlayerId(state: GameState, fromId: string): string {
  const ids = state.players.map((p) => p.id);
  const start = ids.indexOf(fromId);
  if (start < 0) {
    throw new Error(`Unknown player ${fromId}`);
  }
  for (let step = 1; step <= ids.length; step++) {
    const candidate = state.players[(start + step) % ids.length]!;
    if (candidate.alive) {
      return candidate.id;
    }
  }
  throw new Error("No living players remain");
}

export function mustCoup(player: PlayerState): boolean {
  return player.coins >= FORCED_COUP_COINS;
}

export function canAfford(player: PlayerState, action: DeclaredAction): boolean {
  switch (action.type) {
    case "Coup":
      return player.coins >= COUP_COST;
    case "Assassinate":
      return player.coins >= ASSASSINATE_COST;
    case "Income":
    case "ForeignAid":
    case "Tax":
    case "Steal":
    case "Exchange":
      return true;
    default: {
      const _exhaustive: never = action;
      return _exhaustive;
    }
  }
}

export function startingCoinsForSeat(
  playerCount: number,
  seatIndex: number,
): number {
  if (playerCount === 2 && seatIndex === 0) {
    return TWO_PLAYER_STARTING_PLAYER_COINS;
  }
  return STARTING_COINS;
}

export function makeDeck(): { id: string; character: Character }[] {
  const deck: { id: string; character: Character }[] = [];
  let n = 0;
  for (const character of CHARACTERS) {
    for (let i = 0; i < COPIES_PER_CHARACTER; i++) {
      deck.push({ id: `card-${n}`, character });
      n += 1;
    }
  }
  return deck;
}

export function actionLabel(
  action: DeclaredAction,
  players: PlayerState[],
): string {
  const nameOf = (id: string) =>
    players.find((p) => p.id === id)?.name ?? id;
  switch (action.type) {
    case "Income":
      return "Income (+1)";
    case "ForeignAid":
      return "Foreign Aid (+2)";
    case "Coup":
      return `Coup ${nameOf(action.targetId)} (7)`;
    case "Tax":
      return "Tax as Duke (+3)";
    case "Assassinate":
      return `Assassinate ${nameOf(action.targetId)} (3)`;
    case "Steal":
      return `Steal from ${nameOf(action.targetId)}`;
    case "Exchange":
      return "Exchange as Ambassador";
    default: {
      const _exhaustive: never = action;
      return _exhaustive;
    }
  }
}

export function describeAction(
  actorName: string,
  action: DeclaredAction,
  players: PlayerState[],
): string {
  const nameOf = (id: string) =>
    players.find((p) => p.id === id)?.name ?? id;
  switch (action.type) {
    case "Income":
      return `${actorName} takes Income.`;
    case "ForeignAid":
      return `${actorName} takes Foreign Aid.`;
    case "Coup":
      return `${actorName} launches a Coup against ${nameOf(action.targetId)}.`;
    case "Tax":
      return `${actorName} claims Duke and takes Tax.`;
    case "Assassinate":
      return `${actorName} claims Assassin and assassinates ${nameOf(action.targetId)}.`;
    case "Steal":
      return `${actorName} claims Captain and steals from ${nameOf(action.targetId)}.`;
    case "Exchange":
      return `${actorName} claims Ambassador and exchanges with the Court.`;
    default: {
      const _exhaustive: never = action;
      return _exhaustive;
    }
  }
}
