import type { Command, ProjectedGame } from "../domain/types.js";

export type ClientMessage =
  | { type: "create"; name: string }
  | { type: "join"; room: string; name: string }
  | { type: "reconnect"; room: string; token: string }
  | { type: "addBot" }
  | { type: "removeBot"; botId: string }
  | { type: "start" }
  | { type: "command"; command: Command }
  | { type: "rematch" }
  | { type: "leave" };

export type LobbySeat = {
  id: string;
  name: string;
  bot: boolean;
  connected: boolean;
  host: boolean;
};

export type LobbyView = {
  room: string;
  youId: string;
  hostId: string;
  seats: LobbySeat[];
  canStart: boolean;
  invitePath: string;
  twoPlayerNote: string;
};

export type ServerMessage =
  | {
      type: "welcome";
      room: string;
      playerId: string;
      token: string;
      name: string;
    }
  | { type: "lobby"; lobby: LobbyView }
  | { type: "state"; game: ProjectedGame; lobby: LobbyView }
  | { type: "error"; message: string }
  | { type: "left" };

export function parseClientMessage(raw: string): ClientMessage {
  const data = JSON.parse(raw) as ClientMessage;
  if (!data || typeof data !== "object" || typeof data.type !== "string") {
    throw new Error("Invalid message");
  }
  return data;
}
