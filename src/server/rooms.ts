import { randomBytes, randomUUID } from "node:crypto";
import { applyCommand, createGame } from "../game/engine.js";
import { parsePlayerId, type PlayerId } from "../game/ids.js";
import { mulberry32 } from "../game/rng.js";
import type { GameCommand, GameState } from "../game/types.js";
import { viewFor } from "../game/view.js";
import type { LobbyPlayerView, RoomView } from "../shared/protocol.js";

const CODE_ALPHABET = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

export type Seat = {
  id: PlayerId;
  name: string;
  token: string;
  connected: boolean;
};

export type Room = {
  code: string;
  hostId: PlayerId;
  seats: Seat[];
  game: GameState | null;
};

export class RoomStore {
  private readonly rooms = new Map<string, Room>();

  create(name: string): { room: Room; seat: Seat } {
    const code = this.allocateCode();
    const seat = makeSeat(name);
    const room: Room = {
      code,
      hostId: seat.id,
      seats: [seat],
      game: null,
    };
    this.rooms.set(code, room);
    return { room, seat };
  }

  get(code: string): Room | undefined {
    return this.rooms.get(code);
  }

  join(
    code: string,
    name: string,
    token?: string,
  ): { ok: true; room: Room; seat: Seat } | { ok: false; error: string } {
    const room = this.rooms.get(code);
    if (!room) {
      return { ok: false, error: "Room not found" };
    }
    if (token) {
      const existing = room.seats.find((seat) => seat.token === token);
      if (!existing) {
        return { ok: false, error: "Reconnect token is not valid for this room" };
      }
      existing.connected = true;
      existing.name = name;
      return { ok: true, room, seat: existing };
    }
    if (room.game) {
      return { ok: false, error: "Game already started" };
    }
    if (room.seats.length >= 6) {
      return { ok: false, error: "Room is full" };
    }
    if (room.seats.some((seat) => seat.name.toLowerCase() === name.toLowerCase())) {
      return { ok: false, error: "That name is taken" };
    }
    const seat = makeSeat(name);
    room.seats.push(seat);
    return { ok: true, room, seat };
  }

  disconnect(code: string, playerId: PlayerId): void {
    const room = this.rooms.get(code);
    const seat = room?.seats.find((item) => item.id === playerId);
    if (!room || !seat) {
      return;
    }
    seat.connected = false;
    if (room.hostId === playerId) {
      const nextHost = room.seats.find((item) => item.connected);
      if (nextHost) {
        room.hostId = nextHost.id;
      }
    }
  }

  start(code: string, playerId: PlayerId): { ok: true; room: Room } | { ok: false; error: string } {
    const room = this.rooms.get(code);
    if (!room) {
      return { ok: false, error: "Room not found" };
    }
    if (room.hostId !== playerId) {
      return { ok: false, error: "Only the host can start" };
    }
    if (room.game && room.game.phase.kind !== "gameOver") {
      return { ok: false, error: "Game already started" };
    }
    if (room.seats.length < 2) {
      return { ok: false, error: "Need at least 2 players" };
    }
    room.game = createGame({
      players: room.seats.map((seat) => ({ id: seat.id, name: seat.name })),
      rng: mulberry32(randomBytes(4).readUInt32LE(0)),
    });
    return { ok: true, room };
  }

  rematch(code: string, playerId: PlayerId): { ok: true; room: Room } | { ok: false; error: string } {
    const room = this.rooms.get(code);
    if (!room) {
      return { ok: false, error: "Room not found" };
    }
    if (room.hostId !== playerId) {
      return { ok: false, error: "Only the host can rematch" };
    }
    if (!room.game || room.game.phase.kind !== "gameOver") {
      return { ok: false, error: "Rematch is only available after a game ends" };
    }
    room.game = null;
    return { ok: true, room };
  }

  command(
    code: string,
    playerId: PlayerId,
    command: GameCommand,
  ): { ok: true; room: Room } | { ok: false; error: string } {
    const room = this.rooms.get(code);
    if (!room?.game) {
      return { ok: false, error: "No game in progress" };
    }
    const result = applyCommand(room.game, playerId, command);
    if (!result.ok) {
      return result;
    }
    room.game = result.state;
    return { ok: true, room };
  }

  viewFor(room: Room, playerId: PlayerId): RoomView {
    const players = lobbyPlayers(room);
    if (!room.game) {
      return {
        kind: "lobby",
        code: room.code,
        you: playerId,
        hostId: room.hostId,
        players,
        canStart: room.hostId === playerId && room.seats.length >= 2,
      };
    }
    return {
      kind: "play",
      code: room.code,
      you: playerId,
      hostId: room.hostId,
      players,
      game: viewFor(room.game, playerId),
      canRematch: room.hostId === playerId && room.game.phase.kind === "gameOver",
    };
  }

  private allocateCode(): string {
    for (let attempt = 0; attempt < 20; attempt += 1) {
      let code = "";
      const bytes = randomBytes(5);
      for (const byte of bytes) {
        code += CODE_ALPHABET[byte % CODE_ALPHABET.length];
      }
      if (!this.rooms.has(code)) {
        return code;
      }
    }
    throw new Error("Could not allocate a room code");
  }
}

function makeSeat(name: string): Seat {
  return {
    id: parsePlayerId(randomUUID()),
    name,
    token: randomUUID(),
    connected: true,
  };
}

function lobbyPlayers(room: Room): LobbyPlayerView[] {
  return room.seats.map((seat) => ({
    id: seat.id,
    name: seat.name,
    connected: seat.connected,
    host: seat.id === room.hostId,
  }));
}
