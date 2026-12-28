import { legalCommands, waitingOn } from "./engine.ts";
import {
  type Card,
  type GameCommand,
  type GameState,
  type Player,
  isAlive,
  phaseName,
} from "./types.ts";

export type PublicCard = {
  id: string;
  character: Card["character"];
};

export type SnapshotPlayer = {
  id: string;
  name: string;
  coins: number;
  influence: number;
  revealed: PublicCard[];
  alive: boolean;
  connected: boolean;
  host: boolean;
};

export type PlayerSnapshot = {
  roomCode: string;
  joinPath: string;
  phase: string;
  hostId: string;
  you: {
    id: string;
    role: "player" | "spectator";
    cards: PublicCard[];
    exchangePool: PublicCard[] | null;
  } | null;
  players: SnapshotPlayer[];
  currentActorId: string | null;
  pending: {
    window: "action" | "block" | null;
    actorId: string;
    action: string;
    targetId: string | null;
    claim: string | null;
    blockerId: string | null;
    blockClaim: string | null;
    waitingOn: string[];
    challengeOpen: boolean;
  } | null;
  influenceLossPlayerId: string | null;
  exchangePlayerId: string | null;
  winnerId: string | null;
  log: string[];
  legal: GameCommand[];
  started: boolean;
};

export type RoomView = {
  code: string;
  hostId: string;
  started: boolean;
  seats: Array<{
    id: string;
    name: string;
    connected: boolean;
  }>;
  game: GameState | null;
};

function publicCards(cards: Card[]): PublicCard[] {
  return cards.map((card) => ({ id: card.id, character: card.character }));
}

function currentActorId(game: GameState | null): string | null {
  if (!game) {
    return null;
  }
  if (game.phase.kind === "awaiting_action") {
    return game.phase.actorId;
  }
  if (game.phase.kind === "awaiting_response") {
    return game.phase.action.actorId;
  }
  return null;
}

export function buildSnapshot(
  room: RoomView,
  viewerId: string | null,
  role: "player" | "spectator",
): PlayerSnapshot {
  const game = room.game;
  const youPlayer =
    role === "player" && viewerId && game
      ? game.players.find((player) => player.id === viewerId)
      : undefined;
  const lobbyPlayer =
    role === "player" && viewerId
      ? room.seats.find((seat) => seat.id === viewerId)
      : undefined;

  const players: SnapshotPlayer[] = room.seats.map((seat) => {
    const seated = game?.players.find((player) => player.id === seat.id);
    return {
      id: seat.id,
      name: seat.name,
      coins: seated?.coins ?? 0,
      influence: seated ? seated.hand.length : 0,
      revealed: seated ? publicCards(seated.revealed) : [],
      alive: seated ? isAlive(seated) : true,
      connected: seat.connected,
      host: seat.id === room.hostId,
    };
  });

  let pending: PlayerSnapshot["pending"] = null;
  if (game?.phase.kind === "awaiting_response") {
    pending = {
      window: game.phase.window,
      actorId: game.phase.action.actorId,
      action: game.phase.action.kind,
      targetId: game.phase.action.targetId,
      claim: game.phase.action.claim,
      blockerId: game.phase.block?.blockerId ?? game.phase.pendingBlock?.blockerId ?? null,
      blockClaim: game.phase.block?.claim ?? game.phase.pendingBlock?.claim ?? null,
      waitingOn: waitingOn(game),
      challengeOpen: game.phase.challengeOpen,
    };
  } else if (game && game.phase.kind !== "lobby" && game.phase.kind !== "awaiting_action" && game.phase.kind !== "game_over") {
    const action =
      game.phase.kind === "awaiting_influence_loss"
        ? resumeAction(game.phase.resume)
        : null;
    if (action) {
      pending = {
        window: null,
        actorId: action.actorId,
        action: action.kind,
        targetId: action.targetId,
        claim: action.claim,
        blockerId: null,
        blockClaim: null,
        waitingOn: [],
        challengeOpen: false,
      };
    }
  }

  const exchangePool =
    youPlayer && game?.phase.kind === "awaiting_exchange" && game.phase.playerId === youPlayer.id
      ? publicCards(game.phase.pool)
      : null;

  return {
    roomCode: room.code,
    joinPath: `/r/${room.code}`,
    phase: game ? phaseName(game.phase) : "Lobby",
    hostId: room.hostId,
    you:
      role === "spectator"
        ? viewerId
          ? { id: viewerId, role: "spectator", cards: [], exchangePool: null }
          : null
        : lobbyPlayer
          ? {
              id: lobbyPlayer.id,
              role: "player",
              cards: youPlayer ? publicCards(youPlayer.hand) : [],
              exchangePool,
            }
          : null,
    players,
    currentActorId: currentActorId(game),
    pending,
    influenceLossPlayerId:
      game?.phase.kind === "awaiting_influence_loss" ? game.phase.playerId : null,
    exchangePlayerId:
      game?.phase.kind === "awaiting_exchange" ? game.phase.playerId : null,
    winnerId: game?.phase.kind === "game_over" ? game.phase.winnerId : null,
    log: game ? [...game.log] : ["Waiting in lobby."],
    legal:
      role === "player" && viewerId && game
        ? legalCommands(game, viewerId)
        : [],
    started: room.started,
  };
}

function resumeAction(
  resume: { kind: string; action?: { actorId: string; kind: string; targetId: string | null; claim: string | null } },
): { actorId: string; kind: string; targetId: string | null; claim: string | null } | null {
  return resume.action ?? null;
}

export function hiddenCardIdsForViewer(
  game: GameState,
  viewerId: string | null,
): string[] {
  const ids: string[] = [];
  for (const card of game.deck) {
    ids.push(card.id);
  }
  for (const player of game.players) {
    const exchanging =
      game.phase.kind === "awaiting_exchange" && game.phase.playerId === player.id;
    if (player.id === viewerId) {
      continue;
    }
    for (const card of player.hand) {
      ids.push(card.id);
    }
    if (exchanging && game.phase.kind === "awaiting_exchange") {
      for (const card of game.phase.pool) {
        ids.push(card.id);
      }
    }
  }
  if (
    game.phase.kind === "awaiting_exchange" &&
    viewerId === game.phase.playerId
  ) {
    const poolIds = new Set(game.phase.pool.map((card) => card.id));
    return ids.filter((id) => !poolIds.has(id));
  }
  return [...new Set(ids)];
}

export function findLeakedCardIds(frame: unknown, hiddenIds: string[]): string[] {
  const raw = JSON.stringify(frame);
  return hiddenIds.filter((id) => raw.includes(id));
}

export function assertNoHiddenLeak(
  frame: unknown,
  game: GameState,
  viewerId: string | null,
): void {
  const leaked = findLeakedCardIds(frame, hiddenCardIdsForViewer(game, viewerId));
  if (leaked.length > 0) {
    throw new Error(
      `hidden card leak for viewer ${viewerId ?? "spectator"}: ${leaked.join(",")}`,
    );
  }
}

export function playerById(game: GameState, id: string): Player | undefined {
  return game.players.find((player) => player.id === id);
}
