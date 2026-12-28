import { apply } from "./apply.js";
import { createGame } from "./createGame.js";
import { createStatefulRng, type StatefulRng } from "./rng.js";
import type {
  Action,
  Card,
  Command,
  Continuation,
  ErrorCode,
  GameState,
  Phase,
  PlayerId,
  PlayerState,
} from "./types.js";
import { isPlayerId } from "./types.js";

export type Envelope = {
  readonly commandId: string;
  readonly playerId: string;
  readonly command: Command;
};

export type Outcome =
  | { readonly kind: "accepted"; readonly event: Envelope }
  | { readonly kind: "duplicate" }
  | { readonly kind: "rejected"; readonly code: ErrorCode };

export type ReducerState = {
  readonly seed: number;
  readonly playerIds: readonly string[];
  readonly game: GameState;
  readonly rng: StatefulRng;
  readonly seen: readonly string[];
  readonly log: readonly Envelope[];
};

export type SeedConfig = {
  readonly seed: number;
  readonly playerIds: readonly string[];
  readonly startingPlayerId?: string;
  readonly bank?: number;
};

function toPlayerId(value: string): PlayerId {
  if (!isPlayerId(value)) {
    throw new Error("player id must be non-empty");
  }
  return value;
}

export function seed(cfg: SeedConfig): ReducerState {
  const rng = createStatefulRng(cfg.seed);
  const startingPlayerId = cfg.startingPlayerId ?? cfg.playerIds[0];
  const game = createGame({
    playerIds: cfg.playerIds,
    rng,
    ...(startingPlayerId !== undefined ? { startingPlayerId } : {}),
    ...(cfg.bank !== undefined ? { bank: cfg.bank } : {}),
  });
  return {
    seed: cfg.seed >>> 0,
    playerIds: [...cfg.playerIds],
    game,
    rng,
    seen: [],
    log: [],
  };
}

export function applyCommand(
  state: ReducerState,
  envelope: Envelope,
): { state: ReducerState; outcome: Outcome } {
  if (state.seen.includes(envelope.commandId)) {
    return { state, outcome: { kind: "duplicate" } };
  }
  const result = apply(
    state.game,
    toPlayerId(envelope.playerId),
    envelope.command,
    state.rng,
  );
  if (!result.ok) {
    return { state, outcome: { kind: "rejected", code: result.error.code } };
  }
  return {
    state: {
      ...state,
      game: result.state,
      seen: [...state.seen, envelope.commandId],
      log: [...state.log, envelope],
    },
    outcome: { kind: "accepted", event: envelope },
  };
}

export function replayLog(
  initial: ReducerState,
  events: readonly Envelope[],
): ReducerState {
  let next = initial;
  for (const event of events) {
    next = applyCommand(next, event).state;
  }
  return next;
}

export function replayFromSeed(
  cfg: SeedConfig,
  events: readonly Envelope[],
): ReducerState {
  return replayLog(seed(cfg), events);
}

function encodeCard(card: Card): string {
  return `{"id":${JSON.stringify(card.id)},"role":${JSON.stringify(card.role)}}`;
}

function encodePlayer(player: PlayerState): string {
  return `{"id":${JSON.stringify(player.id)},"coins":${player.coins},"influences":[${player.influences.map(encodeCard).join(",")}],"revealed":[${player.revealed.map(encodeCard).join(",")}]}`;
}

function encodeAction(action: Action): string {
  switch (action.kind) {
    case "income":
    case "foreignAid":
    case "tax":
    case "exchange":
      return `{"kind":${JSON.stringify(action.kind)}}`;
    case "coup":
    case "assassinate":
    case "steal":
      return `{"kind":${JSON.stringify(action.kind)},"target":${JSON.stringify(action.target)}}`;
  }
}

function encodeContinuation(then: Continuation): string {
  switch (then.kind) {
    case "endTurn":
    case "blockSucceeded":
      return `{"kind":${JSON.stringify(then.kind)}}`;
    case "openBlockOrResolve":
    case "resolveAction":
    case "cancelAction":
    case "afterFailedBlockChallenge":
      return `{"kind":${JSON.stringify(then.kind)},"action":${encodeAction(then.action)},"actor":${JSON.stringify(then.actor)}}`;
  }
}

function encodePhase(phase: Phase): string {
  switch (phase.kind) {
    case "awaitAction":
      return `{"kind":"awaitAction","actor":${JSON.stringify(phase.actor)}}`;
    case "awaitActionChallenge":
      return `{"kind":"awaitActionChallenge","actor":${JSON.stringify(phase.actor)},"action":${encodeAction(phase.action)},"claimedRole":${JSON.stringify(phase.claimedRole)},"pending":[${phase.pending.map((id) => JSON.stringify(id)).join(",")}]}`;
    case "awaitProve":
      return `{"kind":"awaitProve","claimant":${JSON.stringify(phase.claimant)},"challenger":${JSON.stringify(phase.challenger)},"claimedRole":${JSON.stringify(phase.claimedRole)},"source":${JSON.stringify(phase.source)},"action":${encodeAction(phase.action)},"actor":${JSON.stringify(phase.actor)}}`;
    case "awaitBlock":
      return `{"kind":"awaitBlock","actor":${JSON.stringify(phase.actor)},"action":${encodeAction(phase.action)},"pending":[${phase.pending.map((id) => JSON.stringify(id)).join(",")}]}`;
    case "awaitBlockChallenge":
      return `{"kind":"awaitBlockChallenge","actor":${JSON.stringify(phase.actor)},"action":${encodeAction(phase.action)},"blocker":${JSON.stringify(phase.blocker)},"claimedRole":${JSON.stringify(phase.claimedRole)},"pending":[${phase.pending.map((id) => JSON.stringify(id)).join(",")}]}`;
    case "awaitLoseInfluence":
      return `{"kind":"awaitLoseInfluence","actor":${JSON.stringify(phase.actor)},"player":${JSON.stringify(phase.player)},"then":${encodeContinuation(phase.then)}}`;
    case "awaitExchange":
      return `{"kind":"awaitExchange","actor":${JSON.stringify(phase.actor)},"drawn":[${phase.drawn.map(encodeCard).join(",")}]}`;
    case "gameOver":
      return `{"kind":"gameOver","winner":${JSON.stringify(phase.winner)}}`;
  }
}

export function encodeGame(state: GameState): string {
  return `{"players":[${state.players.map(encodePlayer).join(",")}],"deck":[${state.deck.map(encodeCard).join(",")}],"treasury":${state.treasury},"bank":${state.bank},"phase":${encodePhase(state.phase)},"actor":${JSON.stringify(state.actor)},"turn":${state.turn}}`;
}

export function encodeCommand(command: Command): string {
  switch (command.kind) {
    case "income":
    case "foreignAid":
    case "tax":
    case "exchange":
    case "challenge":
    case "pass":
    case "concede":
      return `{"kind":${JSON.stringify(command.kind)}}`;
    case "coup":
    case "assassinate":
    case "steal":
      return `{"kind":${JSON.stringify(command.kind)},"target":${JSON.stringify(command.target)}}`;
    case "block":
      return `{"kind":"block","role":${JSON.stringify(command.role)}}`;
    case "prove":
    case "reveal":
      return `{"kind":${JSON.stringify(command.kind)},"influenceIndex":${command.influenceIndex}}`;
    case "returnCards":
      return `{"kind":"returnCards","cardIds":[${JSON.stringify(command.cardIds[0])},${JSON.stringify(command.cardIds[1])}]}`;
  }
}

export function encodeEnvelope(envelope: Envelope): string {
  return `{"commandId":${JSON.stringify(envelope.commandId)},"playerId":${JSON.stringify(envelope.playerId)},"command":${encodeCommand(envelope.command)}}`;
}

export function encodeReducer(state: ReducerState): string {
  return `{"seed":${state.seed >>> 0},"playerIds":[${state.playerIds.map((id) => JSON.stringify(id)).join(",")}],"rng":${state.rng.state() >>> 0},"seen":[${state.seen.map((id) => JSON.stringify(id)).join(",")}],"log":[${state.log.map(encodeEnvelope).join(",")}],"game":${encodeGame(state.game)}}`;
}
