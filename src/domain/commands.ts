import type {
  BlockKind,
  CardId,
  CommandId,
  DeclaredAction,
  PlayerId,
} from "./types.js";

export type Command =
  | {
      readonly type: "join";
      readonly commandId: CommandId;
      readonly playerId: PlayerId;
      readonly name: string;
    }
  | {
      readonly type: "set_connected";
      readonly commandId: CommandId;
      readonly playerId: PlayerId;
      readonly connected: boolean;
    }
  | {
      readonly type: "start_game";
      readonly commandId: CommandId;
      readonly actorId: PlayerId;
      readonly seed: number;
    }
  | {
      readonly type: "declare_action";
      readonly commandId: CommandId;
      readonly actorId: PlayerId;
      readonly action: DeclaredAction;
    }
  | {
      readonly type: "pass";
      readonly commandId: CommandId;
      readonly actorId: PlayerId;
    }
  | {
      readonly type: "challenge";
      readonly commandId: CommandId;
      readonly actorId: PlayerId;
    }
  | {
      readonly type: "block";
      readonly commandId: CommandId;
      readonly actorId: PlayerId;
      readonly blockKind: BlockKind;
    }
  | {
      readonly type: "reveal_influence";
      readonly commandId: CommandId;
      readonly actorId: PlayerId;
      readonly cardId: CardId;
    }
  | {
      readonly type: "complete_exchange";
      readonly commandId: CommandId;
      readonly actorId: PlayerId;
      readonly returnCardIds: readonly CardId[];
    }
  | {
      readonly type: "rematch";
      readonly commandId: CommandId;
      readonly actorId: PlayerId;
      readonly seed: number;
    };
