import type { BlockKind, DeclaredAction } from "../domain/types.js";
import type { PlayerView } from "../domain/view.js";

export type ClientMessage =
  | { readonly type: "create"; readonly name: string }
  | {
      readonly type: "join";
      readonly code: string;
      readonly name: string;
      readonly token?: string;
    }
  | { readonly type: "reconnect"; readonly token: string }
  | {
      readonly type: "command";
      readonly commandId: string;
      readonly command: ClientCommand;
    }
  | { readonly type: "ping" };

export type ClientCommand =
  | { readonly type: "start_game" }
  | { readonly type: "declare_action"; readonly action: DeclaredAction }
  | { readonly type: "pass" }
  | { readonly type: "challenge" }
  | { readonly type: "block"; readonly blockKind: BlockKind }
  | { readonly type: "reveal_influence"; readonly cardId: string }
  | {
      readonly type: "complete_exchange";
      readonly returnCardIds: readonly string[];
    }
  | { readonly type: "rematch" };

export type ServerMessage =
  | {
      readonly type: "joined";
      readonly token: string;
      readonly playerId: string;
      readonly code: string;
      readonly view: PlayerView;
    }
  | { readonly type: "view"; readonly view: PlayerView }
  | {
      readonly type: "error";
      readonly code: string;
      readonly message: string;
    }
  | { readonly type: "pong" };

export function parseClientMessage(raw: string): ClientMessage | null {
  try {
    const value = JSON.parse(raw) as ClientMessage;
    if (!value || typeof value !== "object" || typeof value.type !== "string") {
      return null;
    }
    return value;
  } catch {
    return null;
  }
}
