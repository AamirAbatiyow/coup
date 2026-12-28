import {
  collectAllCards,
  hiddenCardIdsForViewer,
  projectStateForPlayer,
  type GameState,
  type PlayerId,
  type Role,
} from "@coup/engine";

export type CanonicalPlayer = {
  id: string;
  coins: number;
  hiddenRoles: Role[];
  revealedRoles: Role[];
  influenceCount: number;
  alive: boolean;
};

export type CanonicalPhase = {
  kind: string;
  actor?: string;
  actionKind?: string;
  target?: string;
  claimedRole?: string;
  pending?: string[];
  claimant?: string;
  challenger?: string;
  source?: string;
  blocker?: string;
  player?: string;
  winner?: string;
  drawnRoles?: Role[];
  drawnCount?: number;
};

export type CanonicalState = {
  players: CanonicalPlayer[];
  deckRoles: Role[];
  deckCount: number;
  treasury: number;
  bank: number;
  turn: number;
  actor: string;
  phase: CanonicalPhase;
  cardCount: number;
  roleCounts: Record<Role, number>;
};

function roleCounts(state: GameState): Record<Role, number> {
  const counts: Record<Role, number> = {
    duke: 0,
    assassin: 0,
    captain: 0,
    ambassador: 0,
    contessa: 0,
  };
  for (const card of collectAllCards(state)) {
    counts[card.role] += 1;
  }
  return counts;
}

export function canonicalize(state: GameState): CanonicalState {
  const phase = state.phase;
  const canonicalPhase: CanonicalPhase = { kind: phase.kind };
  switch (phase.kind) {
    case "awaitAction":
      canonicalPhase.actor = phase.actor;
      break;
    case "awaitActionChallenge":
      canonicalPhase.actor = phase.actor;
      canonicalPhase.actionKind = phase.action.kind;
      if ("target" in phase.action) {
        canonicalPhase.target = phase.action.target;
      }
      canonicalPhase.claimedRole = phase.claimedRole;
      canonicalPhase.pending = [...phase.pending];
      break;
    case "awaitProve":
      canonicalPhase.actor = phase.actor;
      canonicalPhase.actionKind = phase.action.kind;
      if ("target" in phase.action) {
        canonicalPhase.target = phase.action.target;
      }
      canonicalPhase.claimant = phase.claimant;
      canonicalPhase.challenger = phase.challenger;
      canonicalPhase.claimedRole = phase.claimedRole;
      canonicalPhase.source = phase.source;
      break;
    case "awaitBlock":
      canonicalPhase.actor = phase.actor;
      canonicalPhase.actionKind = phase.action.kind;
      if ("target" in phase.action) {
        canonicalPhase.target = phase.action.target;
      }
      canonicalPhase.pending = [...phase.pending];
      break;
    case "awaitBlockChallenge":
      canonicalPhase.actor = phase.actor;
      canonicalPhase.actionKind = phase.action.kind;
      if ("target" in phase.action) {
        canonicalPhase.target = phase.action.target;
      }
      canonicalPhase.blocker = phase.blocker;
      canonicalPhase.claimedRole = phase.claimedRole;
      canonicalPhase.pending = [...phase.pending];
      break;
    case "awaitLoseInfluence":
      canonicalPhase.actor = phase.actor;
      canonicalPhase.player = phase.player;
      break;
    case "awaitExchange":
      canonicalPhase.actor = phase.actor;
      canonicalPhase.drawnRoles = phase.drawn.map((card) => card.role);
      canonicalPhase.drawnCount = phase.drawn.length;
      break;
    case "gameOver":
      canonicalPhase.winner = phase.winner;
      break;
  }
  return {
    players: state.players.map((player) => ({
      id: player.id,
      coins: player.coins,
      hiddenRoles: player.influences.map((card) => card.role),
      revealedRoles: player.revealed.map((card) => card.role),
      influenceCount: player.influences.length,
      alive: player.influences.length > 0,
    })),
    deckRoles: state.deck.map((card) => card.role),
    deckCount: state.deck.length,
    treasury: state.treasury,
    bank: state.bank,
    turn: state.turn,
    actor: state.actor,
    phase: canonicalPhase,
    cardCount: collectAllCards(state).length,
    roleCounts: roleCounts(state),
  };
}

export function publicCanonical(state: CanonicalState): unknown {
  return {
    players: state.players.map((player) => ({
      id: player.id,
      coins: player.coins,
      revealedRoles: player.revealedRoles,
      influenceCount: player.influenceCount,
      alive: player.alive,
    })),
    deckCount: state.deckCount,
    treasury: state.treasury,
    bank: state.bank,
    turn: state.turn,
    actor: state.actor,
    phase: {
      ...state.phase,
      drawnRoles: undefined,
    },
    cardCount: state.cardCount,
    roleCounts: state.roleCounts,
  };
}

export function projectionLeaks(state: GameState): string[] {
  const leaks: string[] = [];
  for (const player of state.players) {
    const projected = projectStateForPlayer(state, player.id as PlayerId);
    const json = JSON.stringify(projected);
    for (const hiddenId of hiddenCardIdsForViewer(state, player.id as PlayerId)) {
      if (json.includes(`"${hiddenId}"`)) {
        leaks.push(`${player.id}:${hiddenId}`);
      }
    }
  }
  const spectatorHidden = [
    ...state.deck.map((card) => card.id),
    ...state.players.flatMap((player) => player.influences.map((card) => card.id)),
    ...(state.phase.kind === "awaitExchange" ? state.phase.drawn.map((card) => card.id) : []),
  ];
  const publicView = JSON.stringify({
    players: state.players.map((player) => ({
      id: player.id,
      coins: player.coins,
      influenceCount: player.influences.length,
      revealed: player.revealed,
    })),
    deckCount: state.deck.length,
    treasury: state.treasury,
    phaseKind: state.phase.kind,
  });
  for (const hiddenId of spectatorHidden) {
    if (publicView.includes(`"${hiddenId}"`)) {
      leaks.push(`spectator:${hiddenId}`);
    }
  }
  return leaks;
}

export function stableStringify(value: unknown): string {
  return JSON.stringify(value);
}
