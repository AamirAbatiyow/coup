import { randomBytes } from "node:crypto";
import { applyCommand, createGame } from "../domain/engine.js";
import { chooseBotCommand } from "../domain/bot.js";
import { actingPlayerIds } from "../domain/legal.js";
import { projectGame } from "../domain/project.js";
import {
  MAX_PLAYERS,
  MIN_PLAYERS,
  getPlayer,
  mustCoup,
  othersLiving,
} from "../domain/rules.js";
import {
  GameError,
  type Command,
  type GameState,
  type PlayerSetup,
} from "../domain/types.js";
import type { LobbyView } from "./protocol.js";

const CODE_ALPHABET = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
const RESPONSE_TIMEOUT_MS = 90_000;
const BOT_DELAY_MS = 350;

export type Seat = {
  id: string;
  name: string;
  token: string;
  bot: boolean;
  connected: boolean;
};

export type Room = {
  code: string;
  hostId: string;
  seats: Seat[];
  game: GameState | null;
  lastWinnerId: string | null;
  botTimer: NodeJS.Timeout | null;
  responseTimer: NodeJS.Timeout | null;
};

export class RoomError extends Error {
  constructor(message: string) {
    super(message);
    this.name = "RoomError";
  }
}

function makeCode(existing: Set<string>): string {
  for (let attempt = 0; attempt < 50; attempt++) {
    let code = "";
    const bytes = randomBytes(4);
    for (let i = 0; i < 4; i++) {
      code += CODE_ALPHABET[bytes[i]! % CODE_ALPHABET.length];
    }
    if (!existing.has(code)) {
      return code;
    }
  }
  throw new RoomError("Could not allocate a room code");
}

function makeId(prefix: string): string {
  return `${prefix}_${randomBytes(6).toString("hex")}`;
}

function makeToken(): string {
  return randomBytes(16).toString("hex");
}

function cleanName(name: string): string {
  const trimmed = name.trim().replace(/\s+/g, " ");
  if (trimmed.length < 1 || trimmed.length > 20) {
    throw new RoomError("Display name must be 1-20 characters");
  }
  return trimmed;
}

function nameTaken(room: Room, name: string, exceptId?: string): boolean {
  const needle = name.toLowerCase();
  return room.seats.some(
    (s) => s.id !== exceptId && s.name.toLowerCase() === needle,
  );
}

export class RoomManager {
  readonly rooms = new Map<string, Room>();
  readonly botDelayMs: number;
  readonly responseTimeoutMs: number;

  constructor(options?: { botDelayMs?: number; responseTimeoutMs?: number }) {
    this.botDelayMs = options?.botDelayMs ?? BOT_DELAY_MS;
    this.responseTimeoutMs = options?.responseTimeoutMs ?? RESPONSE_TIMEOUT_MS;
  }

  createRoom(name: string): { room: Room; seat: Seat } {
    const display = cleanName(name);
    const code = makeCode(new Set(this.rooms.keys()));
    const seat: Seat = {
      id: makeId("p"),
      name: display,
      token: makeToken(),
      bot: false,
      connected: true,
    };
    const room: Room = {
      code,
      hostId: seat.id,
      seats: [seat],
      game: null,
      lastWinnerId: null,
      botTimer: null,
      responseTimer: null,
    };
    this.rooms.set(code, room);
    return { room, seat };
  }

  getRoom(code: string): Room {
    const room = this.rooms.get(code.trim().toUpperCase());
    if (!room) {
      throw new RoomError("Room not found");
    }
    return room;
  }

  joinRoom(code: string, name: string): { room: Room; seat: Seat } {
    const room = this.getRoom(code);
    if (room.game && room.game.phase.type !== "GameOver") {
      throw new RoomError("Game already started. Reconnect with your session.");
    }
    if (room.seats.length >= MAX_PLAYERS) {
      throw new RoomError("Room is full");
    }
    const display = cleanName(name);
    if (nameTaken(room, display)) {
      throw new RoomError("That display name is taken");
    }
    const seat: Seat = {
      id: makeId("p"),
      name: display,
      token: makeToken(),
      bot: false,
      connected: true,
    };
    room.seats.push(seat);
    return { room, seat };
  }

  reconnect(code: string, token: string): { room: Room; seat: Seat } {
    const room = this.getRoom(code);
    const seat = room.seats.find((s) => s.token === token && !s.bot);
    if (!seat) {
      throw new RoomError("Session not found");
    }
    seat.connected = true;
    return { room, seat };
  }

  addBot(room: Room, requesterId: string): Seat {
    this.requireHost(room, requesterId);
    if (room.game && room.game.phase.type !== "GameOver") {
      throw new RoomError("Cannot add a bot after the game starts");
    }
    if (room.seats.length >= MAX_PLAYERS) {
      throw new RoomError("Room is full");
    }
    const n = room.seats.filter((s) => s.bot).length + 1;
    let name = `Bot ${n}`;
    let i = n;
    while (nameTaken(room, name)) {
      i += 1;
      name = `Bot ${i}`;
    }
    const seat: Seat = {
      id: makeId("bot"),
      name,
      token: makeToken(),
      bot: true,
      connected: true,
    };
    room.seats.push(seat);
    return seat;
  }

  removeBot(room: Room, requesterId: string, botId: string): void {
    this.requireHost(room, requesterId);
    if (room.game && room.game.phase.type !== "GameOver") {
      throw new RoomError("Cannot remove a bot after the game starts");
    }
    const index = room.seats.findIndex((s) => s.id === botId && s.bot);
    if (index < 0) {
      throw new RoomError("Bot not found");
    }
    room.seats.splice(index, 1);
  }

  startGame(room: Room, requesterId: string): void {
    this.requireHost(room, requesterId);
    if (room.game && room.game.phase.type !== "GameOver") {
      throw new RoomError("Game already in progress");
    }
    if (room.seats.length < MIN_PLAYERS) {
      throw new RoomError("Need at least 2 players");
    }
    const ordered = this.seatingForNewGame(room);
    const players: PlayerSetup[] = ordered.map((s) => ({
      id: s.id,
      name: s.name,
    }));
    const seed = randomBytes(4).readUInt32BE(0);
    room.game = createGame({ seed, players });
  }

  rematch(room: Room, requesterId: string): void {
    if (!room.seats.some((s) => s.id === requesterId)) {
      throw new RoomError("Not in this room");
    }
    if (!room.game || room.game.phase.type !== "GameOver") {
      throw new RoomError("Rematch is only available after a game ends");
    }
    this.startGame(room, room.hostId);
  }

  applyPlayerCommand(room: Room, playerId: string, command: Command): void {
    if (!room.game) {
      throw new RoomError("Game has not started");
    }
    const seat = room.seats.find((s) => s.id === playerId);
    if (!seat || seat.bot) {
      throw new RoomError("Only seated humans can send commands");
    }
    try {
      room.game = applyCommand(room.game, playerId, command);
    } catch (error) {
      if (error instanceof GameError) {
        throw new RoomError(error.message);
      }
      throw error;
    }
    if (room.game.phase.type === "GameOver") {
      room.lastWinnerId = room.game.phase.winnerId;
    }
  }

  markDisconnected(room: Room, playerId: string): void {
    const seat = room.seats.find((s) => s.id === playerId);
    if (seat && !seat.bot) {
      seat.connected = false;
    }
    if (
      !room.game &&
      room.seats.every((s) => s.bot || !s.connected)
    ) {
      this.destroyRoom(room);
    }
  }

  leave(room: Room, playerId: string): void {
    if (room.game && room.game.phase.type !== "GameOver") {
      this.markDisconnected(room, playerId);
      return;
    }
    room.seats = room.seats.filter((s) => s.id !== playerId);
    if (room.hostId === playerId) {
      const nextHost = room.seats.find((s) => !s.bot);
      if (nextHost) {
        room.hostId = nextHost.id;
      }
    }
    if (room.seats.every((s) => s.bot) || room.seats.length === 0) {
      this.destroyRoom(room);
    }
  }

  lobbyView(room: Room, youId: string): LobbyView {
    return {
      room: room.code,
      youId,
      hostId: room.hostId,
      seats: room.seats.map((s) => ({
        id: s.id,
        name: s.name,
        bot: s.bot,
        connected: s.connected,
        host: s.id === room.hostId,
      })),
      canStart:
        youId === room.hostId &&
        room.seats.length >= MIN_PLAYERS &&
        (!room.game || room.game.phase.type === "GameOver"),
      invitePath: `/?room=${room.code}`,
      twoPlayerNote:
        "Official 2-player rule: the starting player begins with 1 coin; the other player begins with 2.",
    };
  }

  projectFor(room: Room, playerId: string) {
    if (!room.game) {
      return null;
    }
    return projectGame(room.game, playerId);
  }

  scheduleBots(room: Room, onChange: () => void): void {
    if (room.botTimer) {
      clearTimeout(room.botTimer);
      room.botTimer = null;
    }
    if (!room.game || room.game.phase.type === "GameOver") {
      return;
    }
    const actors = actingPlayerIds(room.game);
    const botActor = actors.find((id) =>
      room.seats.some((s) => s.id === id && s.bot),
    );
    if (!botActor) {
      return;
    }
    room.botTimer = setTimeout(() => {
      room.botTimer = null;
      if (!room.game || room.game.phase.type === "GameOver") {
        return;
      }
      const command = chooseBotCommand(
        room.game,
        botActor,
        (room.game.seed + room.game.log.length * 997) >>> 0,
      );
      if (!command) {
        return;
      }
      room.game = applyCommand(room.game, botActor, command);
      if (room.game.phase.type === "GameOver") {
        room.lastWinnerId = room.game.phase.winnerId;
      }
      onChange();
    }, this.botDelayMs);
  }

  scheduleResponseTimeout(room: Room, onChange: () => void): void {
    if (room.responseTimer) {
      clearTimeout(room.responseTimer);
      room.responseTimer = null;
    }
    if (!room.game || room.game.phase.type === "GameOver") {
      return;
    }
    const actors = actingPlayerIds(room.game).filter((id) =>
      room.seats.some((s) => s.id === id && !s.bot),
    );
    if (actors.length === 0) {
      return;
    }
    room.responseTimer = setTimeout(() => {
      room.responseTimer = null;
      if (!room.game || room.game.phase.type === "GameOver") {
        return;
      }
      for (const actorId of actingPlayerIds(room.game)) {
        const seat = room.seats.find((s) => s.id === actorId);
        if (!seat || seat.bot) {
          continue;
        }
        const command = timeoutCommand(room.game, actorId);
        if (command) {
          room.game = applyCommand(room.game, actorId, command);
        }
      }
      if (room.game.phase.type === "GameOver") {
        room.lastWinnerId = room.game.phase.winnerId;
      }
      onChange();
    }, this.responseTimeoutMs);
  }

  destroyRoom(room: Room): void {
    if (room.botTimer) clearTimeout(room.botTimer);
    if (room.responseTimer) clearTimeout(room.responseTimer);
    this.rooms.delete(room.code);
  }

  private requireHost(room: Room, requesterId: string): void {
    if (room.hostId !== requesterId) {
      throw new RoomError("Only the host can do that");
    }
  }

  private seatingForNewGame(room: Room): Seat[] {
    if (!room.lastWinnerId) {
      return [...room.seats];
    }
    const winnerIndex = room.seats.findIndex((s) => s.id === room.lastWinnerId);
    if (winnerIndex <= 0) {
      return [...room.seats];
    }
    return [
      ...room.seats.slice(winnerIndex),
      ...room.seats.slice(0, winnerIndex),
    ];
  }
}

function timeoutCommand(game: GameState, playerId: string): Command | null {
  const phase = game.phase;
  switch (phase.type) {
    case "AwaitingActionResponse":
    case "AwaitingBlockResponse":
      return phase.waitingOn.includes(playerId) ? { type: "Pass" } : null;
    case "AwaitingInfluenceLoss":
      return phase.playerId === playerId
        ? { type: "LoseInfluence", cardIndex: 0 }
        : null;
    case "AwaitingExchangeSelection": {
      if (phase.playerId !== playerId) {
        return null;
      }
      const player = game.players.find((p) => p.id === playerId);
      const keep = player ? player.influence.map((_, i) => i) : [0];
      return { type: "Exchange", keepIndices: keep };
    }
    case "AwaitingAction": {
      if (phase.playerId !== playerId) {
        return null;
      }
      const player = getPlayer(game, playerId);
      if (mustCoup(player)) {
        const target = othersLiving(game, playerId)[0];
        if (!target) {
          return null;
        }
        return {
          type: "DeclareAction",
          action: { type: "Coup", targetId: target.id },
        };
      }
      return { type: "DeclareAction", action: { type: "Income" } };
    }
    case "GameOver":
      return null;
    default: {
      const _exhaustive: never = phase;
      return _exhaustive;
    }
  }
}
