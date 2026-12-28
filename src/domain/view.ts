import {
  hiddenInfluences,
  isEliminated,
  livingPlayers,
} from "./helpers.js";
import type {
  ActiveState,
  BlockKind,
  Card,
  Character,
  DeclaredAction,
  GameState,
  Phase,
  PlayerId,
  PublicLogEntry,
  SeatedPlayer,
} from "./types.js";

export type PublicInfluence = {
  readonly revealed: boolean;
  readonly character: Character | null;
};

export type PublicPlayer = {
  readonly id: PlayerId;
  readonly name: string;
  readonly connected: boolean;
  readonly coins: number | null;
  readonly influences: readonly PublicInfluence[];
  readonly eliminated: boolean;
  readonly cardCount: number;
};

export type OwnCard = {
  readonly id: string;
  readonly character: Character;
  readonly revealed: boolean;
};

export type Prompt =
  | { readonly type: "wait"; readonly text: string }
  | { readonly type: "lobby_wait"; readonly text: string }
  | { readonly type: "start_game"; readonly text: string }
  | { readonly type: "declare_action"; readonly text: string; readonly mustCoup: boolean }
  | {
      readonly type: "challenge_or_pass";
      readonly text: string;
      readonly claimed: Character;
    }
  | {
      readonly type: "block_or_pass";
      readonly text: string;
      readonly allowedBlocks: readonly BlockKind[];
      readonly canBlock: boolean;
    }
  | { readonly type: "pass_only"; readonly text: string }
  | { readonly type: "reveal_influence"; readonly text: string }
  | {
      readonly type: "complete_exchange";
      readonly text: string;
      readonly keepCount: 1 | 2;
    }
  | { readonly type: "game_over"; readonly text: string; readonly canRematch: boolean }
  | { readonly type: "spectator"; readonly text: string };

export type PlayerView = {
  readonly gameId: string;
  readonly version: number;
  readonly status: GameState["status"];
  readonly you: {
    readonly id: PlayerId;
    readonly name: string;
    readonly coins: number | null;
    readonly cards: readonly OwnCard[];
    readonly eliminated: boolean;
    readonly spectator: boolean;
    readonly host: boolean;
  } | null;
  readonly hostId: PlayerId | null;
  readonly players: readonly PublicPlayer[];
  readonly phase: PublicPhase;
  readonly turnNumber: number | null;
  readonly log: readonly PublicLogEntry[];
  readonly prompt: Prompt;
  readonly legal: LegalHints;
};

export type PublicPhase =
  | { readonly type: "lobby" }
  | { readonly type: "awaiting_action"; readonly actorId: PlayerId }
  | {
      readonly type: "challenge_window";
      readonly claimantId: PlayerId;
      readonly claimed: Character;
      readonly actorId: PlayerId;
      readonly action: DeclaredAction;
      readonly pendingPlayerIds: readonly PlayerId[];
    }
  | {
      readonly type: "block_window";
      readonly actorId: PlayerId;
      readonly action: DeclaredAction;
      readonly eligibleBlockerIds: readonly PlayerId[];
      readonly allowedBlocks: readonly BlockKind[];
      readonly pendingPlayerIds: readonly PlayerId[];
    }
  | {
      readonly type: "awaiting_influence_loss";
      readonly playerId: PlayerId;
      readonly reason: string;
    }
  | { readonly type: "awaiting_exchange"; readonly playerId: PlayerId }
  | { readonly type: "game_over"; readonly winnerId: PlayerId };

export type LegalHints = {
  readonly actions: readonly DeclaredAction["kind"][];
  readonly targets: readonly PlayerId[];
  readonly canPass: boolean;
  readonly canChallenge: boolean;
  readonly blocks: readonly BlockKind[];
  readonly revealCardIds: readonly string[];
  readonly exchangePool: readonly OwnCard[];
};

function publicInfluences(
  player: SeatedPlayer,
  viewerId: PlayerId | null,
): PublicInfluence[] {
  return player.influences.map((influence) => {
    if (influence.revealed || player.id === viewerId) {
      return { revealed: influence.revealed, character: influence.card.character };
    }
    return { revealed: false, character: null };
  });
}

function publicPlayers(
  state: ActiveState,
  viewerId: PlayerId | null,
): PublicPlayer[] {
  return state.players.map((player) => ({
    id: player.id,
    name: player.name,
    connected: player.connected,
    coins: player.coins,
    influences: publicInfluences(player, viewerId),
    eliminated: isEliminated(player),
    cardCount: hiddenInfluences(player).length,
  }));
}

function publicPhase(phase: ActiveState["phase"]): PublicPhase {
  switch (phase.type) {
    case "awaiting_action":
      return { type: "awaiting_action", actorId: phase.actorId };
    case "challenge_window":
      return {
        type: "challenge_window",
        claimantId: phase.subject.claimantId,
        claimed: phase.subject.claimed,
        actorId: phase.subject.actorId,
        action: phase.subject.action,
        pendingPlayerIds: phase.pendingPlayerIds,
      };
    case "block_window":
      return {
        type: "block_window",
        actorId: phase.actorId,
        action: phase.action,
        eligibleBlockerIds: phase.eligibleBlockerIds,
        allowedBlocks: phase.allowedBlocks,
        pendingPlayerIds: phase.pendingPlayerIds,
      };
    case "awaiting_influence_loss":
      return {
        type: "awaiting_influence_loss",
        playerId: phase.playerId,
        reason: phase.reason,
      };
    case "awaiting_exchange":
      return { type: "awaiting_exchange", playerId: phase.playerId };
    case "game_over":
      return { type: "game_over", winnerId: phase.winnerId };
  }
}

function nameOf(state: GameState, playerId: PlayerId): string {
  return state.players.find((player) => player.id === playerId)?.name ?? playerId;
}

function actionText(action: DeclaredAction, state: GameState): string {
  switch (action.kind) {
    case "income":
      return "Income";
    case "foreign_aid":
      return "Foreign Aid";
    case "coup":
      return `Coup on ${nameOf(state, action.targetId)}`;
    case "tax":
      return "Tax";
    case "assassinate":
      return `Assassinate ${nameOf(state, action.targetId)}`;
    case "steal":
      return `Steal from ${nameOf(state, action.targetId)}`;
    case "exchange":
      return "Exchange";
  }
}

function emptyLegal(): LegalHints {
  return {
    actions: [],
    targets: [],
    canPass: false,
    canChallenge: false,
    blocks: [],
    revealCardIds: [],
    exchangePool: [],
  };
}

function livingTargets(state: ActiveState, actorId: PlayerId): PlayerId[] {
  return livingPlayers(state)
    .map((player) => player.id)
    .filter((id) => id !== actorId);
}

function legalActions(state: ActiveState, actor: SeatedPlayer): DeclaredAction["kind"][] {
  if (actor.coins >= 10) {
    return ["coup"];
  }
  const actions: DeclaredAction["kind"][] = ["income", "foreign_aid", "tax", "steal", "exchange"];
  if (actor.coins >= 7) {
    actions.push("coup");
  }
  if (actor.coins >= 3) {
    actions.push("assassinate");
  }
  return actions;
}

function exchangePool(state: ActiveState, player: SeatedPlayer, drawn: readonly [Card, Card]): OwnCard[] {
  return [
    ...hiddenInfluences(player).map((influence) => ({
      id: influence.card.id,
      character: influence.card.character,
      revealed: false,
    })),
    ...drawn.map((card) => ({
      id: card.id,
      character: card.character,
      revealed: false,
    })),
  ];
}

export function projectView(
  state: GameState,
  viewerId: PlayerId | null,
): PlayerView {
  if (state.status === "lobby") {
    const youPlayer = viewerId
      ? state.players.find((player) => player.id === viewerId)
      : undefined;
    const isHost = Boolean(viewerId && state.hostId === viewerId);
    const canStart = isHost && state.players.length >= 2;
    return {
      gameId: state.gameId,
      version: state.version,
      status: "lobby",
      you: youPlayer
        ? {
            id: youPlayer.id,
            name: youPlayer.name,
            coins: null,
            cards: [],
            eliminated: false,
            spectator: false,
            host: isHost,
          }
        : null,
      hostId: state.hostId,
      players: state.players.map((player) => ({
        id: player.id,
        name: player.name,
        connected: player.connected,
        coins: null,
        influences: [],
        eliminated: false,
        cardCount: 0,
      })),
      phase: { type: "lobby" },
      turnNumber: null,
      log: state.log,
      prompt: canStart
        ? { type: "start_game", text: "You are host. Start when everyone is in." }
        : {
            type: "lobby_wait",
            text: isHost
              ? "Waiting for at least one more player."
              : "Waiting for the host to start.",
          },
      legal: emptyLegal(),
    };
  }

  const viewer = viewerId
    ? state.players.find((player) => player.id === viewerId)
    : undefined;
  const spectator = !viewer || isEliminated(viewer);
  const you = viewer
    ? {
        id: viewer.id,
        name: viewer.name,
        coins: viewer.coins,
        cards: viewer.influences.map((influence) => ({
          id: influence.card.id,
          character: influence.card.character,
          revealed: influence.revealed,
        })),
        eliminated: isEliminated(viewer),
        spectator,
        host: state.hostId === viewer.id,
      }
    : null;

  const promptAndLegal = buildPrompt(state, viewer ?? null);
  return {
    gameId: state.gameId,
    version: state.version,
    status: state.status,
    you,
    hostId: state.hostId,
    players: publicPlayers(state, viewerId),
    phase: publicPhase(state.phase),
    turnNumber: state.turnNumber,
    log: state.log,
    prompt: promptAndLegal.prompt,
    legal: promptAndLegal.legal,
  };
}

function buildPrompt(
  state: ActiveState,
  viewer: SeatedPlayer | null,
): { prompt: Prompt; legal: LegalHints } {
  const phase: Phase = state.phase;
  if (phase.type === "game_over") {
    const winner = nameOf(state, phase.winnerId);
    const canRematch = Boolean(
      viewer &&
        (state.hostId === viewer.id ||
          !state.players.find((player) => player.id === state.hostId)?.connected),
    );
    return {
      prompt: {
        type: "game_over",
        text: `${winner} wins.`,
        canRematch,
      },
      legal: emptyLegal(),
    };
  }

  if (!viewer) {
    return {
      prompt: { type: "spectator", text: "Spectating." },
      legal: emptyLegal(),
    };
  }

  if (isEliminated(viewer) && phase.type !== "awaiting_influence_loss") {
    return {
      prompt: {
        type: "spectator",
        text: "You are eliminated. Spectating.",
      },
      legal: emptyLegal(),
    };
  }

  switch (phase.type) {
    case "awaiting_action": {
      if (phase.actorId !== viewer.id) {
        return {
          prompt: {
            type: "wait",
            text: `Waiting for ${nameOf(state, phase.actorId)} to act.`,
          },
          legal: emptyLegal(),
        };
      }
      const mustCoup = viewer.coins >= 10;
      return {
        prompt: {
          type: "declare_action",
          text: mustCoup
            ? "You have 10+ coins. You must Coup."
            : "Your turn. Choose an action.",
          mustCoup,
        },
        legal: {
          ...emptyLegal(),
          actions: legalActions(state, viewer),
          targets: livingTargets(state, viewer.id),
        },
      };
    }
    case "challenge_window": {
      const pending = phase.pendingPlayerIds.includes(viewer.id);
      const passed = phase.passedPlayerIds.includes(viewer.id);
      if (phase.subject.claimantId === viewer.id) {
        return {
          prompt: {
            type: "wait",
            text: `Waiting for challenges to your ${phase.subject.claimed}.`,
          },
          legal: emptyLegal(),
        };
      }
      if (pending || passed) {
        return {
          prompt: {
            type: "challenge_or_pass",
            text: `${nameOf(state, phase.subject.claimantId)} claims ${phase.subject.claimed} for ${actionText(phase.subject.action, state)}. Challenge or pass.`,
            claimed: phase.subject.claimed,
          },
          legal: {
            ...emptyLegal(),
            canPass: pending,
            canChallenge: true,
          },
        };
      }
      return {
        prompt: { type: "wait", text: "Waiting for challenge window." },
        legal: emptyLegal(),
      };
    }
    case "block_window": {
      const canBlock = phase.eligibleBlockerIds.includes(viewer.id);
      const pending = phase.pendingPlayerIds.includes(viewer.id);
      if (canBlock && pending) {
        return {
          prompt: {
            type: "block_or_pass",
            text: `${nameOf(state, phase.actorId)} used ${actionText(phase.action, state)}. Block or pass.`,
            allowedBlocks: phase.allowedBlocks,
            canBlock: true,
          },
          legal: {
            ...emptyLegal(),
            canPass: true,
            blocks: phase.allowedBlocks,
          },
        };
      }
      if (pending) {
        return {
          prompt: {
            type: "pass_only",
            text: `${nameOf(state, phase.actorId)} used ${actionText(phase.action, state)}. Pass if you do not block.`,
          },
          legal: { ...emptyLegal(), canPass: true },
        };
      }
      return {
        prompt: {
          type: "wait",
          text: `Waiting for blocks against ${actionText(phase.action, state)}.`,
        },
        legal: emptyLegal(),
      };
    }
    case "awaiting_influence_loss": {
      if (phase.playerId !== viewer.id) {
        return {
          prompt: {
            type: "wait",
            text: `Waiting for ${nameOf(state, phase.playerId)} to lose an influence.`,
          },
          legal: emptyLegal(),
        };
      }
      return {
        prompt: {
          type: "reveal_influence",
          text: "Choose a face-down card to reveal.",
        },
        legal: {
          ...emptyLegal(),
          revealCardIds: hiddenInfluences(viewer).map((influence) => influence.card.id),
        },
      };
    }
    case "awaiting_exchange": {
      if (phase.playerId !== viewer.id) {
        return {
          prompt: {
            type: "wait",
            text: `Waiting for ${nameOf(state, phase.playerId)} to finish Exchange.`,
          },
          legal: emptyLegal(),
        };
      }
      return {
        prompt: {
          type: "complete_exchange",
          text: `Choose ${phase.keepCount} card${phase.keepCount === 1 ? "" : "s"} to keep, then return 2.`,
          keepCount: phase.keepCount,
        },
        legal: {
          ...emptyLegal(),
          exchangePool: exchangePool(state, viewer, phase.drawn),
        },
      };
    }
    default:
      return {
        prompt: { type: "wait", text: "Waiting." },
        legal: emptyLegal(),
      };
  }
}

export function viewContainsHiddenLeak(
  view: PlayerView,
  state: GameState,
  viewerId: PlayerId | null,
): string | null {
  const serialized = JSON.stringify(view);
  if (state.status === "lobby") {
    return null;
  }
  if (serialized.includes('"deck"')) {
    return "view contains deck";
  }
  for (const player of state.players) {
    if (player.id === viewerId) {
      continue;
    }
    for (const influence of player.influences) {
      if (!influence.revealed && serialized.includes(influence.card.id)) {
        return `leaked hidden card id ${influence.card.id}`;
      }
    }
  }
  if (state.phase.type === "awaiting_exchange" && state.phase.playerId !== viewerId) {
    for (const card of state.phase.drawn) {
      if (serialized.includes(`"${card.id}"`)) {
        return `leaked exchange card ${card.id}`;
      }
    }
  }
  for (const card of state.deck) {
    if (serialized.includes(`"${card.id}"`)) {
      const owned = viewerId
        ? state.players
            .find((player) => player.id === viewerId)
            ?.influences.some((influence) => influence.card.id === card.id)
        : false;
      if (!owned) {
        return `leaked deck card ${card.id}`;
      }
    }
  }
  return null;
}
