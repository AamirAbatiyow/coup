import { randomInt, randomUUID } from "node:crypto";
import { applyCommand, createLobby } from "../domain/engine.js";
import { checkInvariants } from "../domain/invariants.js";
import { projectView } from "../domain/view.js";
import type { Command } from "../domain/commands.js";
import type { GameState } from "../domain/types.js";
import type { PlayerView } from "../domain/view.js";
import type { ClientCommand } from "./protocol.js";

const CODE_ALPHABET = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

export type Session = {
  readonly token: string;
  readonly playerId: string;
  readonly code: string;
};

type Seat = {
  playerId: string;
  name: string;
  token: string;
};

type Processed = {
  readonly ok: boolean;
  readonly code?: string;
  readonly message?: string;
};

export type RoomSnapshot = {
  readonly code: string;
  readonly state: GameState;
};

export class Room {
  readonly code: string;
  state: GameState;
  readonly seats = new Map<string, Seat>();
  readonly tokens = new Map<string, string>();
  readonly processed = new Map<string, Processed>();

  constructor(code: string) {
    this.code = code;
    this.state = createLobby(code);
  }

  viewFor(playerId: string | null): PlayerView {
    return projectView(this.state, playerId);
  }

  join(name: string, existingToken?: string): Session {
    if (existingToken) {
      const playerId = this.tokens.get(existingToken);
      if (playerId) {
        this.setConnected(playerId, true);
        return { token: existingToken, playerId, code: this.code };
      }
    }
    if (this.state.status !== "lobby") {
      throw Object.assign(new Error("Game already started. Rejoin with your session token."), {
        code: "game_in_progress",
      });
    }
    const playerId = randomUUID();
    const token = randomUUID();
    const result = applyCommand(this.state, {
      type: "join",
      commandId: randomUUID(),
      playerId,
      name,
    });
    if (!result.ok) {
      throw Object.assign(new Error(result.rejection.message), {
        code: result.rejection.code,
      });
    }
    this.commit(result.state);
    this.seats.set(playerId, { playerId, name, token });
    this.tokens.set(token, playerId);
    return { token, playerId, code: this.code };
  }

  reconnect(token: string): Session {
    const playerId = this.tokens.get(token);
    if (!playerId) {
      throw Object.assign(new Error("Unknown session token."), {
        code: "unknown_session",
      });
    }
    this.setConnected(playerId, true);
    return { token, playerId, code: this.code };
  }

  disconnect(playerId: string): void {
    this.setConnected(playerId, false);
  }

  applyClientCommand(
    playerId: string,
    commandId: string,
    command: ClientCommand,
  ): { view: PlayerView; error?: { code: string; message: string } } {
    const key = `${playerId}:${commandId}`;
    const prior = this.processed.get(key);
    if (prior) {
      return prior.ok
        ? { view: this.viewFor(playerId) }
        : {
            view: this.viewFor(playerId),
            error: {
              code: prior.code ?? "rejected",
              message: prior.message ?? "Command rejected.",
            },
          };
    }

    const domain = this.toDomainCommand(playerId, commandId, command);
    const result = applyCommand(this.state, domain);
    if (!result.ok) {
      this.processed.set(key, {
        ok: false,
        code: result.rejection.code,
        message: result.rejection.message,
      });
      return {
        view: this.viewFor(playerId),
        error: { code: result.rejection.code, message: result.rejection.message },
      };
    }
    this.commit(result.state);
    this.processed.set(key, { ok: true });
    return { view: this.viewFor(playerId) };
  }

  private toDomainCommand(
    playerId: string,
    commandId: string,
    command: ClientCommand,
  ): Command {
    switch (command.type) {
      case "start_game":
        return {
          type: "start_game",
          commandId,
          actorId: playerId,
          seed: randomInt(1, 2 ** 31 - 1),
        };
      case "declare_action":
        return {
          type: "declare_action",
          commandId,
          actorId: playerId,
          action: command.action,
        };
      case "pass":
        return { type: "pass", commandId, actorId: playerId };
      case "challenge":
        return { type: "challenge", commandId, actorId: playerId };
      case "block":
        return {
          type: "block",
          commandId,
          actorId: playerId,
          blockKind: command.blockKind,
        };
      case "reveal_influence":
        return {
          type: "reveal_influence",
          commandId,
          actorId: playerId,
          cardId: command.cardId,
        };
      case "complete_exchange":
        return {
          type: "complete_exchange",
          commandId,
          actorId: playerId,
          returnCardIds: command.returnCardIds,
        };
      case "rematch":
        return {
          type: "rematch",
          commandId,
          actorId: playerId,
          seed: randomInt(1, 2 ** 31 - 1),
        };
    }
  }

  private setConnected(playerId: string, connected: boolean): void {
    const result = applyCommand(this.state, {
      type: "set_connected",
      commandId: randomUUID(),
      playerId,
      connected,
    });
    if (result.ok) {
      this.commit(result.state);
    }
  }

  private commit(state: GameState): void {
    const errors = checkInvariants(state);
    if (errors.length > 0) {
      throw new Error(`Invariant failure: ${errors.join("; ")}`);
    }
    this.state = state;
  }
}

export class RoomManager {
  readonly rooms = new Map<string, Room>();
  readonly tokens = new Map<string, { code: string; playerId: string }>();

  createRoom(): Room {
    let code = makeCode();
    while (this.rooms.has(code)) {
      code = makeCode();
    }
    const room = new Room(code);
    this.rooms.set(code, room);
    return room;
  }

  get(code: string): Room | undefined {
    return this.rooms.get(code.trim().toUpperCase());
  }

  remember(session: Session): void {
    this.tokens.set(session.token, {
      code: session.code,
      playerId: session.playerId,
    });
  }

  lookup(token: string): { room: Room; playerId: string } | undefined {
    const entry = this.tokens.get(token);
    if (!entry) {
      return undefined;
    }
    const room = this.rooms.get(entry.code);
    if (!room) {
      return undefined;
    }
    return { room, playerId: entry.playerId };
  }
}

function makeCode(): string {
  let code = "";
  for (let i = 0; i < 6; i += 1) {
    code += CODE_ALPHABET[randomInt(0, CODE_ALPHABET.length)]!;
  }
  return code;
}
