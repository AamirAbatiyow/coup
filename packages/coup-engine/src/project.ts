import { getPlayer } from "./query.js";
import {
  isAlive,
  type Card,
  type GameState,
  type PlayerId,
  type ProjectedCard,
  type ProjectedPhase,
  type ProjectedPlayer,
  type ProjectedState,
} from "./types.js";

function visibleCard(card: Card): ProjectedCard {
  return { visibility: "visible", id: card.id, role: card.role };
}

function hiddenCard(): ProjectedCard {
  return { visibility: "hidden" };
}

function projectPlayer(
  state: GameState,
  viewer: PlayerId,
  playerId: PlayerId,
): ProjectedPlayer {
  const player = getPlayer(state, playerId);
  if (player === undefined) {
    throw new Error("unknown player");
  }
  const own = player.id === viewer;
  return {
    id: player.id,
    coins: player.coins,
    influenceCount: player.influences.length,
    influences: player.influences.map((card) => (own ? visibleCard(card) : hiddenCard())),
    revealed: player.revealed,
    eliminated: !isAlive(player),
  };
}

function projectPhase(state: GameState, viewer: PlayerId): ProjectedPhase {
  const phase = state.phase;
  if (phase.kind !== "awaitExchange") {
    return phase;
  }
  if (phase.actor === viewer) {
    return {
      kind: "awaitExchange",
      actor: phase.actor,
      drawn: phase.drawn.map(visibleCard),
      drawnCount: phase.drawn.length,
    };
  }
  return {
    kind: "awaitExchange",
    actor: phase.actor,
    drawn: phase.drawn.map(() => hiddenCard()),
    drawnCount: phase.drawn.length,
  };
}

export function projectStateForPlayer(
  state: GameState,
  playerId: PlayerId,
): ProjectedState {
  return {
    players: state.players.map((player) => projectPlayer(state, playerId, player.id)),
    deckCount: state.deck.length,
    treasury: state.treasury,
    bank: state.bank,
    phase: projectPhase(state, playerId),
    actor: state.actor,
    turn: state.turn,
  };
}

export function hiddenCardIdsForViewer(
  state: GameState,
  viewer: PlayerId,
): string[] {
  const hidden: string[] = [];
  for (const card of state.deck) {
    hidden.push(card.id);
  }
  for (const player of state.players) {
    if (player.id === viewer) {
      continue;
    }
    for (const card of player.influences) {
      hidden.push(card.id);
    }
  }
  if (state.phase.kind === "awaitExchange" && state.phase.actor !== viewer) {
    for (const card of state.phase.drawn) {
      hidden.push(card.id);
    }
  }
  return hidden;
}
