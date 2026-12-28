import {
  isAlive,
  type Card,
  type GameState,
  type PlayerId,
  type PlayerState,
  type Role,
} from "./types.js";

export function cloneState(state: GameState): GameState {
  return structuredClone(state);
}

export function getPlayer(state: GameState, id: PlayerId): PlayerState | undefined {
  return state.players.find((player) => player.id === id);
}

export function requirePlayer(state: GameState, id: PlayerId): PlayerState {
  const player = getPlayer(state, id);
  if (player === undefined) {
    throw new Error(`missing player ${id}`);
  }
  return player;
}

export function replacePlayer(state: GameState, next: PlayerState): GameState {
  return {
    ...state,
    players: state.players.map((player) => (player.id === next.id ? next : player)),
  };
}

export function livingPlayers(state: GameState): PlayerState[] {
  return state.players.filter(isAlive);
}

export function livingIds(state: GameState): PlayerId[] {
  return livingPlayers(state).map((player) => player.id);
}

export function otherLivingIds(state: GameState, except: PlayerId): PlayerId[] {
  return livingIds(state).filter((id) => id !== except);
}

export function nextLivingActor(state: GameState, from: PlayerId): PlayerId {
  const ids = state.players.map((player) => player.id);
  const start = ids.indexOf(from);
  if (start < 0) {
    throw new Error(`missing actor ${from}`);
  }
  for (let step = 1; step <= ids.length; step += 1) {
    const id = ids[(start + step) % ids.length];
    if (id === undefined) {
      continue;
    }
    const player = getPlayer(state, id);
    if (player !== undefined && isAlive(player)) {
      return id;
    }
  }
  throw new Error("no living actor");
}

export function pendingExchangeCards(state: GameState): readonly Card[] {
  return state.phase.kind === "awaitExchange" ? state.phase.drawn : [];
}

export function collectAllCards(state: GameState): Card[] {
  const influences = state.players.flatMap((player) => player.influences);
  const revealed = state.players.flatMap((player) => player.revealed);
  return [...influences, ...revealed, ...state.deck, ...pendingExchangeCards(state)];
}

export function playerCoins(state: GameState): number {
  return state.players.reduce((sum, player) => sum + player.coins, 0);
}

export function matchingInfluenceIndexes(
  player: PlayerState,
  role: Role,
): number[] {
  const indexes: number[] = [];
  player.influences.forEach((card, index) => {
    if (card.role === role) {
      indexes.push(index);
    }
  });
  return indexes;
}

export function claimedRoleForAction(action: {
  kind: string;
}): Role | undefined {
  switch (action.kind) {
    case "tax":
      return "duke";
    case "assassinate":
      return "assassin";
    case "steal":
      return "captain";
    case "exchange":
      return "ambassador";
    default:
      return undefined;
  }
}

export function legalBlockRoles(actionKind: string): readonly Role[] {
  switch (actionKind) {
    case "foreignAid":
      return ["duke"];
    case "steal":
      return ["captain", "ambassador"];
    case "assassinate":
      return ["contessa"];
    default:
      return [];
  }
}

export function isBlockable(actionKind: string): boolean {
  return legalBlockRoles(actionKind).length > 0;
}
