import { applyCommand, createLobby } from "../src/domain/engine.js";
import { checkInvariants } from "../src/domain/invariants.js";
import type { Command } from "../src/domain/commands.js";
import type {
  ActiveState,
  ApplyResult,
  BlockKind,
  DeclaredAction,
  GameState,
  PlayerId,
} from "../src/domain/types.js";

let seq = 0;

export function cid(): string {
  seq += 1;
  return `cmd-${seq}`;
}

export function resetIds(): void {
  seq = 0;
}

export function must(result: ApplyResult): GameState {
  if (!result.ok) {
    throw new Error(`${result.rejection.code}: ${result.rejection.message}`);
  }
  const errors = checkInvariants(result.state);
  if (errors.length > 0) {
    throw new Error(`Invariant failure: ${errors.join("; ")}`);
  }
  return result.state;
}

export function expectReject(result: ApplyResult, code: string): void {
  if (result.ok) {
    throw new Error(`Expected rejection ${code}, but command succeeded`);
  }
  if (result.rejection.code !== code) {
    throw new Error(
      `Expected rejection ${code}, got ${result.rejection.code}: ${result.rejection.message}`,
    );
  }
}

export function lobby(names: string[]): GameState {
  let state: GameState = createLobby("game-1");
  names.forEach((name, index) => {
    state = must(
      applyCommand(state, {
        type: "join",
        commandId: cid(),
        playerId: `p${index}`,
        name,
      }),
    );
  });
  return state;
}

export function startGame(names: string[], seed = 1): ActiveState {
  const started = must(
    applyCommand(lobby(names), {
      type: "start_game",
      commandId: cid(),
      actorId: "p0",
      seed,
    }),
  );
  if (started.status === "lobby") {
    throw new Error("Game did not start");
  }
  return started;
}

export function apply(state: GameState, command: Command): GameState {
  return must(applyCommand(state, command));
}

export function declare(
  state: GameState,
  actorId: PlayerId,
  action: DeclaredAction,
): GameState {
  return apply(state, {
    type: "declare_action",
    commandId: cid(),
    actorId,
    action,
  });
}

export function pass(state: GameState, actorId: PlayerId): GameState {
  return apply(state, { type: "pass", commandId: cid(), actorId });
}

export function challenge(state: GameState, actorId: PlayerId): GameState {
  return apply(state, { type: "challenge", commandId: cid(), actorId });
}

export function block(
  state: GameState,
  actorId: PlayerId,
  blockKind: BlockKind,
): GameState {
  return apply(state, {
    type: "block",
    commandId: cid(),
    actorId,
    blockKind,
  });
}

export function reveal(
  state: GameState,
  actorId: PlayerId,
  cardId: string,
): GameState {
  return apply(state, {
    type: "reveal_influence",
    commandId: cid(),
    actorId,
    cardId,
  });
}

export function passWindow(
  state: GameState,
  window: "challenge" | "block" | "any" = "any",
): GameState {
  let current = state;
  while (current.status === "playing") {
    const phase = current.phase;
    const isChallenge = phase.type === "challenge_window";
    const isBlock = phase.type === "block_window";
    if (window === "challenge" && !isChallenge) {
      break;
    }
    if (window === "block" && !isBlock) {
      break;
    }
    if (window === "any" && !isChallenge && !isBlock) {
      break;
    }
    if (!isChallenge && !isBlock) {
      break;
    }
    const pending = phase.pendingPlayerIds[0];
    if (!pending) {
      break;
    }
    current = pass(current, pending);
  }
  return current;
}

export function passChallenges(state: GameState): GameState {
  return passWindow(state, "challenge");
}

export function passBlocks(state: GameState): GameState {
  return passWindow(state, "block");
}

export function player(state: ActiveState, id: PlayerId) {
  const found = state.players.find((entry) => entry.id === id);
  if (!found) {
    throw new Error(`Missing player ${id}`);
  }
  return found;
}

export function hiddenCharacters(state: ActiveState, id: PlayerId): string[] {
  return player(state, id)
    .influences.filter((influence) => !influence.revealed)
    .map((influence) => influence.card.character);
}

export function firstHiddenId(state: ActiveState, id: PlayerId): string {
  const card = player(state, id).influences.find((influence) => !influence.revealed);
  if (!card) {
    throw new Error(`No hidden card for ${id}`);
  }
  return card.card.id;
}

export function asActive(state: GameState): ActiveState {
  if (state.status === "lobby") {
    throw new Error("Expected active state");
  }
  return state;
}
