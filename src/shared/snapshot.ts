import {
  hiddenCardIdsForViewer,
  isPlayerId,
  legalMovesForPlayer,
  projectStateForPlayer,
  type Action,
  type Command,
  type GameState,
  type PlayerId,
  type ProjectedState,
  type Role,
} from "@coup/engine";
import { phaseLabel } from "./narrate.ts";

export type PublicCard = {
  id: string;
  role: Role;
};

export type SnapshotPlayer = {
  id: string;
  name: string;
  coins: number;
  influenceCount: number;
  revealed: PublicCard[];
  alive: boolean;
  connected: boolean;
  host: boolean;
  bot: boolean;
};

export type TableSnapshot = {
  roomCode: string;
  joinPath: string;
  hostId: string;
  started: boolean;
  phaseKind: string;
  phaseLabel: string;
  you: {
    id: string;
    role: "player" | "spectator";
    cards: PublicCard[];
    exchangeDrawn: PublicCard[] | null;
  } | null;
  players: SnapshotPlayer[];
  actorId: string | null;
  waitingOn: string[];
  influenceLossPlayerId: string | null;
  exchangePlayerId: string | null;
  proveClaimantId: string | null;
  winnerId: string | null;
  pending: {
    actionKind: Action["kind"];
    actorId: string;
    targetId: string | null;
    claimedRole: Role | null;
    blockerId: string | null;
    blockRole: Role | null;
  } | null;
  treasury: number;
  deckCount: number;
  turn: number;
  turnId: string | null;
  windowId: string | null;
  log: string[];
  legal: Command[];
};

export function turnIdOf(game: GameState): string {
  return String(game.turn);
}

export function windowIdOf(game: GameState): string {
  const phase = game.phase;
  switch (phase.kind) {
    case "awaitAction":
      return `${game.turn}:awaitAction:${phase.actor}`;
    case "awaitActionChallenge":
      return `${game.turn}:awaitActionChallenge:${phase.actor}:${phase.claimedRole}:${phase.pending.join(",")}`;
    case "awaitProve":
      return `${game.turn}:awaitProve:${phase.claimant}:${phase.challenger}:${phase.claimedRole}:${phase.source}`;
    case "awaitBlock":
      return `${game.turn}:awaitBlock:${phase.actor}:${phase.action.kind}:${phase.pending.join(",")}`;
    case "awaitBlockChallenge":
      return `${game.turn}:awaitBlockChallenge:${phase.blocker}:${phase.claimedRole}:${phase.pending.join(",")}`;
    case "awaitLoseInfluence":
      return `${game.turn}:awaitLoseInfluence:${phase.player}`;
    case "awaitExchange":
      return `${game.turn}:awaitExchange:${phase.actor}`;
    case "gameOver":
      return `${game.turn}:gameOver:${phase.winner}`;
  }
}

export type RoomView = {
  code: string;
  hostId: string;
  started: boolean;
  seats: Array<{
    id: string;
    name: string;
    connected: boolean;
    bot: boolean;
  }>;
  game: GameState | null;
  log: string[];
};

function namesOf(room: RoomView): Map<string, string> {
  return new Map(room.seats.map((seat) => [seat.id, seat.name]));
}

type ProjectedCard = ProjectedState["players"][number]["influences"][number];

function visibleCards(cards: readonly ProjectedCard[]): PublicCard[] {
  const visible: PublicCard[] = [];
  for (const card of cards) {
    if (card.visibility === "visible") {
      visible.push({ id: card.id, role: card.role });
    }
  }
  return visible;
}

function claimedRoleFor(action: Action): Role | null {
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
      return null;
  }
}

function pendingResolution(game: GameState | null): TableSnapshot["pending"] {
  if (!game) {
    return null;
  }
  const phase = game.phase;
  const fromAction = (action: Action, actorId: string) => ({
    actionKind: action.kind,
    actorId,
    targetId: "target" in action ? action.target : null,
    claimedRole: claimedRoleFor(action),
    blockerId: null,
    blockRole: null,
  });
  switch (phase.kind) {
    case "awaitActionChallenge":
      return {
        ...fromAction(phase.action, phase.actor),
        claimedRole: phase.claimedRole,
      };
    case "awaitBlock":
      return fromAction(phase.action, phase.actor);
    case "awaitBlockChallenge":
      return {
        ...fromAction(phase.action, phase.actor),
        blockerId: phase.blocker,
        blockRole: phase.claimedRole,
      };
    case "awaitProve":
      return {
        ...fromAction(phase.action, phase.actor),
        claimedRole: phase.source === "action" ? phase.claimedRole : claimedRoleFor(phase.action),
        blockerId: phase.source === "block" ? phase.claimant : null,
        blockRole: phase.source === "block" ? phase.claimedRole : null,
      };
    default:
      return null;
  }
}

function waitingOn(game: GameState): string[] {
  const phase = game.phase;
  switch (phase.kind) {
    case "awaitAction":
      return [phase.actor];
    case "awaitActionChallenge":
    case "awaitBlock":
    case "awaitBlockChallenge":
      return [...phase.pending];
    case "awaitProve":
      return [phase.claimant];
    case "awaitLoseInfluence":
      return [phase.player];
    case "awaitExchange":
      return [phase.actor];
    case "gameOver":
      return [];
  }
}

export function buildSnapshot(
  room: RoomView,
  viewerId: string | null,
  role: "player" | "spectator",
): TableSnapshot {
  const game = room.game;
  const names = namesOf(room);
  const projected =
    game && viewerId && role === "player" && isPlayerId(viewerId)
      ? projectStateForPlayer(game, viewerId)
      : null;

  const players: SnapshotPlayer[] = room.seats.map((seat) => {
    const seated = game?.players.find((player) => player.id === seat.id);
    const projectedPlayer = projected?.players.find((player) => player.id === seat.id);
    return {
      id: seat.id,
      name: seat.name,
      coins: seated?.coins ?? 0,
      influenceCount: projectedPlayer?.influenceCount ?? seated?.influences.length ?? 0,
      revealed: (seated?.revealed ?? []).map((card) => ({ id: card.id, role: card.role })),
      alive: seated ? seated.influences.length > 0 : true,
      connected: seat.connected,
      host: seat.id === room.hostId,
      bot: seat.bot,
    };
  });

  const youSeat =
    role === "player" && viewerId
      ? room.seats.find((seat) => seat.id === viewerId)
      : undefined;
  const ownProjected = projected?.players.find((player) => player.id === viewerId);
  const exchangeDrawn =
    projected?.phase.kind === "awaitExchange" && projected.phase.actor === viewerId
      ? visibleCards(
          projected.phase.drawn.map((card) =>
            "visibility" in card
              ? card
              : { visibility: "visible" as const, id: card.id, role: card.role },
          ),
        )
      : null;

  return {
    roomCode: room.code,
    joinPath: `/r/${room.code}`,
    hostId: room.hostId,
    started: room.started,
    phaseKind: game ? game.phase.kind : "lobby",
    phaseLabel: phaseLabel(game, names),
    you:
      role === "spectator"
        ? viewerId
          ? { id: viewerId, role: "spectator", cards: [], exchangeDrawn: null }
          : null
        : youSeat
          ? {
              id: youSeat.id,
              role: "player",
              cards: ownProjected ? visibleCards(ownProjected.influences) : [],
              exchangeDrawn,
            }
          : null,
    players,
    actorId: game && game.phase.kind !== "gameOver" ? game.actor : null,
    waitingOn: game ? waitingOn(game) : [],
    influenceLossPlayerId:
      game?.phase.kind === "awaitLoseInfluence" ? game.phase.player : null,
    exchangePlayerId: game?.phase.kind === "awaitExchange" ? game.phase.actor : null,
    proveClaimantId: game?.phase.kind === "awaitProve" ? game.phase.claimant : null,
    winnerId: game?.phase.kind === "gameOver" ? game.phase.winner : null,
    pending: pendingResolution(game),
    treasury: game?.treasury ?? 0,
    deckCount: game?.deck.length ?? 0,
    turn: game?.turn ?? 0,
    turnId: game ? turnIdOf(game) : null,
    windowId: game ? windowIdOf(game) : null,
    log: room.log.length > 0 ? [...room.log] : ["Waiting in lobby."],
    legal:
      role === "player" && viewerId && game && isPlayerId(viewerId)
        ? legalMovesForPlayer(game, viewerId)
        : [],
  };
}

export function hiddenIdsForViewer(game: GameState, viewerId: string | null): string[] {
  if (viewerId && isPlayerId(viewerId) && game.players.some((player) => player.id === viewerId)) {
    return hiddenCardIdsForViewer(game, viewerId);
  }
  const hidden: string[] = [];
  for (const card of game.deck) {
    hidden.push(card.id);
  }
  for (const player of game.players) {
    for (const card of player.influences) {
      hidden.push(card.id);
    }
  }
  if (game.phase.kind === "awaitExchange") {
    for (const card of game.phase.drawn) {
      hidden.push(card.id);
    }
  }
  return hidden;
}

export function findLeakedCardIds(frame: unknown, hiddenIds: string[]): string[] {
  const raw = JSON.stringify(frame);
  return hiddenIds.filter((id) => raw.includes(`"${id}"`));
}

export function assertNoHiddenLeak(
  frame: unknown,
  game: GameState,
  viewerId: string | null,
): void {
  const leaked = findLeakedCardIds(frame, hiddenIdsForViewer(game, viewerId));
  if (leaked.length > 0) {
    throw new Error(
      `hidden card leak for viewer ${viewerId ?? "spectator"}: ${leaked.join(",")}`,
    );
  }
}

export function asPlayerId(value: string): PlayerId {
  if (!isPlayerId(value)) {
    throw new Error("invalid player id");
  }
  return value;
}
