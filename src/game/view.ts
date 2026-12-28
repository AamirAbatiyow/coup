import type { PlayerId } from "./ids.js";
import { legalCommands } from "./engine.js";
import type {
  Card,
  ExchangeView,
  GameState,
  GameView,
  OwnCard,
  PhaseView,
  Player,
  PlayerView,
  SelfView,
} from "./types.js";

export function viewFor(state: GameState, viewerId: PlayerId): GameView {
  const selfPlayer = state.players.find((player) => player.id === viewerId);
  if (!selfPlayer) {
    throw new Error("Viewer is not in the game");
  }
  return {
    you: viewerId,
    players: state.players.map(publicPlayer),
    self: selfView(selfPlayer),
    phase: phaseView(state, viewerId),
    actorId: state.actorId,
    courtCount: state.court.length,
    log: state.log,
    legalCommands: legalCommands(state, viewerId),
  };
}

function publicPlayer(player: Player): PlayerView {
  return {
    id: player.id,
    name: player.name,
    coins: player.coins,
    alive: player.alive,
    cards: player.cards.map((card) =>
      card.revealed
        ? { visibility: "revealed", id: card.id, character: card.character }
        : { visibility: "hidden" },
    ),
    hiddenCount: player.cards.filter((card) => !card.revealed).length,
  };
}

function selfView(player: Player): SelfView {
  return {
    ...publicPlayer(player),
    hand: player.cards.map(ownCard),
  };
}

function phaseView(state: GameState, viewerId: PlayerId): PhaseView {
  const phase = state.phase;
  switch (phase.kind) {
    case "awaitingAction":
    case "awaitingChallenge":
    case "awaitingBlock":
    case "awaitingBlockChallenge":
    case "gameOver":
      return phase;
    case "awaitingProof":
      return {
        kind: "awaitingProof",
        challengedId: phase.challengedId,
        matchingCount: phase.challengedId === viewerId ? phase.matchingCardIds.length : 0,
        subject: phase.subject,
        challengerId: phase.challengerId,
      };
    case "awaitingLoseInfluence":
      return {
        kind: "awaitingLoseInfluence",
        playerId: phase.playerId,
        remainingLosses: phase.remainingLosses,
      };
    case "awaitingExchange":
      return {
        kind: "awaitingExchange",
        exchange: exchangeView(state, viewerId, phase.playerId, phase.drawn),
      };
    default: {
      const exhaustive: never = phase;
      return exhaustive;
    }
  }
}

function exchangeView(
  state: GameState,
  viewerId: PlayerId,
  playerId: PlayerId,
  drawn: Card[],
): ExchangeView {
  if (viewerId !== playerId) {
    return { visible: false, playerId, drawnCount: drawn.length };
  }
  const player = state.players.find((item) => item.id === playerId);
  if (!player) {
    throw new Error("Exchange player missing");
  }
  const hidden = player.cards.filter((card) => !card.revealed).map(ownCard);
  return {
    visible: true,
    playerId,
    drawn: drawn.map(ownCard),
    options: [...hidden, ...drawn.map(ownCard)],
  };
}

function ownCard(card: Card): OwnCard {
  return { id: card.id, character: card.character, revealed: card.revealed };
}
