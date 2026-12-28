import { isBlockClaim } from "../game/characters.js";
import { isCardId, isPlayerId, type CardId, type PlayerId } from "../game/ids.js";
import type { GameCommand, GameView } from "../game/types.js";

export type ClientMessage =
  | { type: "create"; name: string }
  | { type: "join"; code: string; name: string; token?: string }
  | { type: "start" }
  | { type: "command"; command: GameCommand }
  | { type: "rematch" };

export type LobbyPlayerView = {
  id: PlayerId;
  name: string;
  connected: boolean;
  host: boolean;
};

export type RoomView =
  | {
      kind: "lobby";
      code: string;
      you: PlayerId;
      hostId: PlayerId;
      players: LobbyPlayerView[];
      canStart: boolean;
    }
  | {
      kind: "play";
      code: string;
      you: PlayerId;
      hostId: PlayerId;
      players: LobbyPlayerView[];
      game: GameView;
      canRematch: boolean;
    };

export type ServerMessage =
  | { type: "welcome"; token: string; playerId: PlayerId; code: string }
  | { type: "state"; view: RoomView }
  | { type: "error"; error: string };

export function parseClientMessage(raw: unknown): ClientMessage | { error: string } {
  if (!isRecord(raw) || typeof raw.type !== "string") {
    return { error: "Invalid message" };
  }
  switch (raw.type) {
    case "create": {
      const name = parseName(raw.name);
      return name ? { type: "create", name } : { error: "Enter a display name" };
    }
    case "join": {
      const name = parseName(raw.name);
      const code = parseCode(raw.code);
      if (!name) {
        return { error: "Enter a display name" };
      }
      if (!code) {
        return { error: "Enter a room code" };
      }
      if (raw.token === undefined) {
        return { type: "join", code, name };
      }
      if (typeof raw.token !== "string" || raw.token.length === 0) {
        return { error: "Invalid reconnect token" };
      }
      return { type: "join", code, name, token: raw.token };
    }
    case "start":
      return { type: "start" };
    case "rematch":
      return { type: "rematch" };
    case "command": {
      const command = parseCommand(raw.command);
      return command ? { type: "command", command } : { error: "Invalid command" };
    }
    default:
      return { error: "Unknown message" };
  }
}

export function parseCommand(raw: unknown): GameCommand | null {
  if (!isRecord(raw) || typeof raw.kind !== "string") {
    return null;
  }
  switch (raw.kind) {
    case "income":
    case "foreignAid":
    case "tax":
    case "exchange":
    case "pass":
    case "challenge":
    case "concede":
      return { kind: raw.kind };
    case "coup":
    case "assassinate":
    case "steal": {
      if (typeof raw.targetId !== "string" || !isPlayerId(raw.targetId)) {
        return null;
      }
      return { kind: raw.kind, targetId: raw.targetId };
    }
    case "block": {
      if (typeof raw.claim !== "string" || !isBlockClaim(raw.claim)) {
        return null;
      }
      return { kind: "block", claim: raw.claim };
    }
    case "prove":
    case "loseInfluence": {
      if (typeof raw.cardId !== "string" || !isCardId(raw.cardId)) {
        return null;
      }
      return { kind: raw.kind, cardId: raw.cardId };
    }
    case "exchangeReturn": {
      if (!Array.isArray(raw.cardIds) || raw.cardIds.some((id) => typeof id !== "string" || !isCardId(id))) {
        return null;
      }
      return {
        kind: "exchangeReturn",
        cardIds: raw.cardIds.filter((id): id is CardId => typeof id === "string" && isCardId(id)),
      };
    }
    default:
      return null;
  }
}

function parseName(value: unknown): string | null {
  if (typeof value !== "string") {
    return null;
  }
  const name = value.trim();
  if (name.length < 1 || name.length > 24) {
    return null;
  }
  return name;
}

function parseCode(value: unknown): string | null {
  if (typeof value !== "string") {
    return null;
  }
  const code = value.trim().toUpperCase();
  if (!/^[A-Z0-9]{4,6}$/.test(code)) {
    return null;
  }
  return code;
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null;
}
