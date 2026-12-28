import {
  ORACLE_ASSASSINATE_COST,
  ORACLE_CARD_COUNT,
  ORACLE_COPIES_PER_ROLE,
  ORACLE_COUP_COST,
  ORACLE_MUST_COUP_COINS,
  ORACLE_ROLES,
  oracleAlive,
  type OracleCard,
  type OracleCommand,
  type OracleLegalMove,
  type OraclePlayer,
  type OracleProjectedCard,
  type OracleProjectedPhase,
  type OracleProjectedPlayer,
  type OracleProjectedState,
  type OracleRole,
  type OracleState,
} from "./types.ts";

function getPlayer(state: OracleState, id: string): OraclePlayer | undefined {
  return state.players.find((player) => player.id === id);
}

function otherLivingIds(state: OracleState, except: string): string[] {
  return state.players
    .filter((player) => oracleAlive(player) && player.id !== except)
    .map((player) => player.id);
}

function legalBlockRoles(actionKind: string): readonly OracleRole[] {
  switch (actionKind) {
    case "foreignAid":
      return ["duke"];
    case "steal":
      return ["captain", "ambassador"];
    case "assassinate":
      return ["contessa"];
    default:
      return [];
  }
}

function matchingInfluenceIndexes(player: OraclePlayer, role: OracleRole): number[] {
  const indexes: number[] = [];
  player.influences.forEach((card, index) => {
    if (card.role === role) {
      indexes.push(index);
    }
  });
  return indexes;
}

function movesFor(playerId: string, commands: readonly OracleCommand[]): OracleLegalMove[] {
  return commands.map((command) => ({ playerId, command }));
}

function actionCommands(state: OracleState, actorId: string): OracleCommand[] {
  const actor = getPlayer(state, actorId);
  if (actor === undefined || !oracleAlive(actor)) {
    return [];
  }
  const opponents = otherLivingIds(state, actorId);
  const coups: OracleCommand[] = [];
  if (actor.coins >= ORACLE_COUP_COST) {
    for (const target of opponents) {
      coups.push({ kind: "coup", target });
    }
  }
  if (actor.coins >= ORACLE_MUST_COUP_COINS) {
    return coups;
  }
  const commands: OracleCommand[] = [
    { kind: "income" },
    { kind: "foreignAid" },
    { kind: "tax" },
    { kind: "exchange" },
    ...coups,
  ];
  if (actor.coins >= ORACLE_ASSASSINATE_COST) {
    for (const target of opponents) {
      commands.push({ kind: "assassinate", target });
    }
  }
  for (const target of opponents) {
    commands.push({ kind: "steal", target });
  }
  return commands;
}

function pairReturns(cards: readonly OracleCard[]): OracleCommand[] {
  const commands: OracleCommand[] = [];
  for (let i = 0; i < cards.length; i += 1) {
    for (let j = i + 1; j < cards.length; j += 1) {
      const left = cards[i];
      const right = cards[j];
      if (left === undefined || right === undefined) {
        continue;
      }
      commands.push({ kind: "returnCards", cardIds: [left.id, right.id] });
    }
  }
  return commands;
}

export function oracleLegalMoves(state: OracleState): OracleLegalMove[] {
  const phase = state.phase;
  switch (phase.kind) {
    case "gameOver":
      return [];
    case "awaitAction":
      return movesFor(phase.actor, actionCommands(state, phase.actor));
    case "awaitActionChallenge": {
      const commands: OracleCommand[] = [{ kind: "challenge" }, { kind: "pass" }];
      return phase.pending.flatMap((playerId) => movesFor(playerId, commands));
    }
    case "awaitBlockChallenge": {
      const commands: OracleCommand[] = [{ kind: "challenge" }, { kind: "pass" }];
      return phase.pending.flatMap((playerId) => movesFor(playerId, commands));
    }
    case "awaitBlock": {
      const roles = legalBlockRoles(phase.action.kind);
      return phase.pending.flatMap((playerId) => {
        const commands: OracleCommand[] = [{ kind: "pass" }];
        for (const role of roles) {
          commands.push({ kind: "block", role });
        }
        return movesFor(playerId, commands);
      });
    }
    case "awaitProve": {
      const player = getPlayer(state, phase.claimant);
      if (player === undefined) {
        return [];
      }
      const commands: OracleCommand[] = [{ kind: "concede" }];
      for (const influenceIndex of matchingInfluenceIndexes(player, phase.claimedRole)) {
        commands.push({ kind: "prove", influenceIndex });
      }
      return movesFor(phase.claimant, commands);
    }
    case "awaitLoseInfluence": {
      const player = getPlayer(state, phase.player);
      if (player === undefined) {
        return [];
      }
      const commands: OracleCommand[] = player.influences.map((_, influenceIndex) => ({
        kind: "reveal",
        influenceIndex,
      }));
      return movesFor(phase.player, commands);
    }
    case "awaitExchange": {
      const player = getPlayer(state, phase.actor);
      if (player === undefined) {
        return [];
      }
      return movesFor(phase.actor, pairReturns([...player.influences, ...phase.drawn]));
    }
    default: {
      const exhaustive: never = phase;
      throw new Error(`oracle unhandled phase ${JSON.stringify(exhaustive)}`);
    }
  }
}

function visibleCard(card: OracleCard): OracleProjectedCard {
  return { visibility: "visible", id: card.id, role: card.role };
}

function hiddenCard(): OracleProjectedCard {
  return { visibility: "hidden" };
}

function projectPlayer(
  state: OracleState,
  viewer: string,
  playerId: string,
): OracleProjectedPlayer {
  const player = getPlayer(state, playerId);
  if (player === undefined) {
    throw new Error("oracle unknown player");
  }
  const own = player.id === viewer;
  return {
    id: player.id,
    coins: player.coins,
    influenceCount: player.influences.length,
    influences: player.influences.map((card) => (own ? visibleCard(card) : hiddenCard())),
    revealed: player.revealed,
    eliminated: !oracleAlive(player),
  };
}

function projectPhase(state: OracleState, viewer: string): OracleProjectedPhase {
  const phase = state.phase;
  if (phase.kind !== "awaitExchange") {
    return phase;
  }
  if (phase.actor === viewer) {
    return {
      kind: "awaitExchange",
      actor: phase.actor,
      drawn: phase.drawn.map(visibleCard),
      drawnCount: phase.drawn.length,
    };
  }
  return {
    kind: "awaitExchange",
    actor: phase.actor,
    drawn: phase.drawn.map(() => hiddenCard()),
    drawnCount: phase.drawn.length,
  };
}

export function oracleProject(
  state: OracleState,
  viewerId: string,
): OracleProjectedState {
  return {
    players: state.players.map((player) => projectPlayer(state, viewerId, player.id)),
    deckCount: state.deck.length,
    treasury: state.treasury,
    bank: state.bank,
    phase: projectPhase(state, viewerId),
    actor: state.actor,
    turn: state.turn,
  };
}

export function oracleSpectatorHiddenIds(state: OracleState): string[] {
  const hidden: string[] = [];
  for (const card of state.deck) {
    hidden.push(card.id);
  }
  for (const player of state.players) {
    for (const card of player.influences) {
      hidden.push(card.id);
    }
  }
  if (state.phase.kind === "awaitExchange") {
    for (const card of state.phase.drawn) {
      hidden.push(card.id);
    }
  }
  return hidden;
}

export function oracleHiddenIdsForViewer(state: OracleState, viewerId: string): string[] {
  const hidden: string[] = [];
  for (const card of state.deck) {
    hidden.push(card.id);
  }
  for (const player of state.players) {
    if (player.id === viewerId) {
      continue;
    }
    for (const card of player.influences) {
      hidden.push(card.id);
    }
  }
  if (state.phase.kind === "awaitExchange" && state.phase.actor !== viewerId) {
    for (const card of state.phase.drawn) {
      hidden.push(card.id);
    }
  }
  return hidden;
}

export function oracleCollectCards(state: OracleState): OracleCard[] {
  const influences = state.players.flatMap((player) => player.influences);
  const revealed = state.players.flatMap((player) => player.revealed);
  const pending = state.phase.kind === "awaitExchange" ? state.phase.drawn : [];
  return [...influences, ...revealed, ...state.deck, ...pending];
}

export type OracleInvariantFailure = {
  readonly code: string;
  readonly message: string;
};

export function oracleCheckInvariants(
  state: OracleState,
): OracleInvariantFailure | undefined {
  const cards = oracleCollectCards(state);
  if (cards.length !== ORACLE_CARD_COUNT) {
    return {
      code: "cardCount",
      message: `expected ${ORACLE_CARD_COUNT} cards, found ${cards.length}`,
    };
  }
  const ids = new Set(cards.map((card) => card.id));
  if (ids.size !== cards.length) {
    return { code: "duplicateCard", message: "duplicate card id in play" };
  }
  for (const role of ORACLE_ROLES) {
    const count = cards.filter((card) => card.role === role).length;
    if (count !== ORACLE_COPIES_PER_ROLE) {
      return {
        code: "cardMultiset",
        message: `expected ${ORACLE_COPIES_PER_ROLE} ${role}, found ${count}`,
      };
    }
  }
  for (const player of state.players) {
    if (!Number.isInteger(player.coins) || player.coins < 0) {
      return {
        code: "negativeCoins",
        message: `player ${player.id} has invalid coins ${player.coins}`,
      };
    }
  }
  if (!Number.isInteger(state.treasury) || state.treasury < 0) {
    return {
      code: "negativeCoins",
      message: `treasury has invalid coins ${state.treasury}`,
    };
  }
  const playerCoins = state.players.reduce((sum, player) => sum + player.coins, 0);
  if (playerCoins + state.treasury !== state.bank) {
    return {
      code: "coinAccounting",
      message: `coins ${playerCoins} + treasury ${state.treasury} != bank ${state.bank}`,
    };
  }
  if (state.phase.kind === "gameOver") {
    const living = state.players.filter(oracleAlive);
    if (living.length !== 1 || living[0]?.id !== state.phase.winner) {
      return {
        code: "winner",
        message: "terminal state must have exactly one living winner",
      };
    }
    return undefined;
  }
  if (oracleLegalMoves(state).length === 0) {
    return { code: "deadlock", message: `no legal move in phase ${state.phase.kind}` };
  }
  const living = state.players.filter(oracleAlive);
  if (living.length <= 1) {
    return {
      code: "winner",
      message: "non-terminal state must have at least two living players",
    };
  }
  return undefined;
}

export function oracleMustCoupHolds(state: OracleState): boolean {
  if (state.phase.kind !== "awaitAction") {
    return true;
  }
  const actor = getPlayer(state, state.phase.actor);
  if (actor === undefined || actor.coins < ORACLE_MUST_COUP_COINS) {
    return true;
  }
  const moves = oracleLegalMoves(state);
  return moves.length > 0 && moves.every((move) => move.command.kind === "coup");
}

export function canonicalJson(value: unknown): string {
  return JSON.stringify(value);
}

export function oracleStatesEqual(left: unknown, right: unknown): boolean {
  return canonicalJson(left) === canonicalJson(right);
}
