import type { EngineSut, SutState } from "./engine-sut.ts";
import {
  oracleCheckInvariants,
  oracleHiddenIdsForViewer,
  oracleLegalMoves,
  oracleMustCoupHolds,
  oracleProject,
  oracleSpectatorHiddenIds,
  oracleStatesEqual,
} from "./oracle/observe.ts";
import {
  ORACLE_CARD_COUNT,
  ORACLE_COPIES_PER_ROLE,
  ORACLE_MUST_COUP_COINS,
  ORACLE_ROLES,
  type OracleState,
} from "./oracle/types.ts";

export function fail(message: string): never {
  throw new Error(message);
}

function collectRealCards(state: SutState): Array<{ id: string; role: string }> {
  const pending =
    state.phase.kind === "awaitExchange" && Array.isArray(state.phase.drawn)
      ? (state.phase.drawn as Array<{ id: string; role: string }>)
      : [];
  return [
    ...state.players.flatMap((player) => [...player.influences, ...player.revealed]),
    ...state.deck,
    ...pending,
  ];
}

export function assertCardConservation(state: SutState, label: string): void {
  const cards = collectRealCards(state);
  if (cards.length !== ORACLE_CARD_COUNT) {
    fail(`${label}: expected ${ORACLE_CARD_COUNT} cards, found ${cards.length}`);
  }
  const ids = new Set(cards.map((card) => card.id));
  if (ids.size !== cards.length) {
    fail(`${label}: duplicate card id in play`);
  }
  for (const role of ORACLE_ROLES) {
    const count = cards.filter((card) => card.role === role).length;
    if (count !== ORACLE_COPIES_PER_ROLE) {
      fail(`${label}: expected ${ORACLE_COPIES_PER_ROLE} ${role}, found ${count}`);
    }
  }
}

export function assertCoins(state: SutState, label: string): void {
  for (const player of state.players) {
    if (!Number.isInteger(player.coins) || player.coins < 0) {
      fail(`${label}: player ${player.id} has invalid coins ${player.coins}`);
    }
  }
  if (!Number.isInteger(state.treasury) || state.treasury < 0) {
    fail(`${label}: treasury has invalid coins ${state.treasury}`);
  }
  const playerCoins = state.players.reduce((sum, player) => sum + player.coins, 0);
  if (playerCoins + state.treasury !== state.bank) {
    fail(
      `${label}: coins ${playerCoins} + treasury ${state.treasury} != bank ${state.bank}`,
    );
  }
}

export function assertExactCoinDelta(
  before: SutState,
  after: SutState,
  oracleBefore: OracleState,
  oracleAfter: OracleState,
  label: string,
): void {
  const realBefore = coinVector(before);
  const realAfter = coinVector(after);
  const oraclePrev = coinVector(oracleBefore);
  const oracleNext = coinVector(oracleAfter);
  if (!oracleStatesEqual(realBefore, oraclePrev) || !oracleStatesEqual(realAfter, oracleNext)) {
    fail(
      `${label}: coin delta mismatch\nreal ${JSON.stringify(realBefore)} -> ${JSON.stringify(realAfter)}\noracle ${JSON.stringify(oraclePrev)} -> ${JSON.stringify(oracleNext)}`,
    );
  }
  for (const [id, coins] of Object.entries(realAfter.players)) {
    const prev = realBefore.players[id];
    if (prev === undefined) {
      fail(`${label}: unknown player ${id} after transition`);
    }
    if (!Number.isInteger(coins) || coins < 0) {
      fail(`${label}: player ${id} coins ${coins} after delta from ${prev}`);
    }
  }
}

function coinVector(state: { players: readonly { id: string; coins: number }[]; treasury: number }): {
  players: Record<string, number>;
  treasury: number;
} {
  const players: Record<string, number> = {};
  for (const player of state.players) {
    players[player.id] = player.coins;
  }
  return { players, treasury: state.treasury };
}

export function assertMustCoup(engine: EngineSut, state: SutState, oracle: OracleState, label: string): void {
  if (!oracleMustCoupHolds(oracle)) {
    fail(`${label}: oracle itself violated mandatory Coup`);
  }
  if (state.phase.kind !== "awaitAction") {
    return;
  }
  const actor = state.players.find((player) => player.id === state.phase.actor);
  if (actor === undefined || actor.coins < ORACLE_MUST_COUP_COINS) {
    return;
  }
  const moves = engine.legalMoves(state);
  if (moves.length === 0 || moves.some((move) => move.command.kind !== "coup")) {
    fail(`${label}: actor with ${actor.coins} coins still has non-Coup legal moves`);
  }
  const probe = engine.apply(state, actor.id, { kind: "income" }, engine.createRng(1));
  if (probe.ok) {
    fail(`${label}: Income succeeded for actor with ${actor.coins} coins`);
  }
  if (probe.error.code !== "mustCoup") {
    fail(`${label}: expected mustCoup, got ${probe.error.code}`);
  }
}

function leakedIds(frame: unknown, hiddenIds: readonly string[]): string[] {
  const raw = JSON.stringify(frame);
  return hiddenIds.filter((id) => raw.includes(`"${id}"`));
}

export function assertHiddenInfo(
  engine: EngineSut,
  state: SutState,
  oracle: OracleState,
  label: string,
): void {
  for (const player of state.players) {
    const projected = engine.projectStateForPlayer(state, player.id);
    const oracleView = oracleProject(oracle, player.id);
    if (!oracleStatesEqual(projected, oracleView)) {
      fail(
        `${label}: projection mismatch for ${player.id}\nreal ${JSON.stringify(projected)}\noracle ${JSON.stringify(oracleView)}`,
      );
    }
    const hidden = oracleHiddenIdsForViewer(oracle, player.id);
    const leaked = leakedIds(projected, hidden);
    if (leaked.length > 0) {
      fail(`${label}: player ${player.id} projection leaked ${leaked.join(",")}`);
    }
    const own = player.influences;
    const json = JSON.stringify(projected);
    for (const card of own) {
      if (!json.includes(`"${card.id}"`)) {
        fail(`${label}: player ${player.id} cannot see own card ${card.id}`);
      }
    }
  }

  const spectatorView = {
    players: state.players.map((player) => ({
      id: player.id,
      coins: player.coins,
      influenceCount: player.influences.length,
      revealed: player.revealed,
      influences: player.influences.map(() => ({ visibility: "hidden" })),
    })),
    deckCount: state.deck.length,
    treasury: state.treasury,
    phaseKind: state.phase.kind,
  };
  const spectatorLeak = leakedIds(spectatorView, oracleSpectatorHiddenIds(oracle));
  if (spectatorLeak.length > 0) {
    fail(`${label}: spectator public view leaked ${spectatorLeak.join(",")}`);
  }
}

export function assertOracleEquivalence(
  real: SutState,
  oracle: OracleState,
  label: string,
): void {
  if (!oracleStatesEqual(real, oracle)) {
    fail(
      `${label}: engine state diverged from oracle\nreal ${JSON.stringify(real)}\noracle ${JSON.stringify(oracle)}`,
    );
  }
}

export function assertLegalMovesMatch(
  engine: EngineSut,
  state: SutState,
  oracle: OracleState,
  label: string,
): void {
  const realMoves = engine.legalMoves(state);
  const oracleMoves = oracleLegalMoves(oracle);
  if (!oracleStatesEqual(realMoves, oracleMoves)) {
    fail(
      `${label}: legalMoves mismatch\nreal ${JSON.stringify(realMoves)}\noracle ${JSON.stringify(oracleMoves)}`,
    );
  }
}

export function assertEveryStep(
  engine: EngineSut,
  real: SutState,
  oracle: OracleState,
  label: string,
  before?: { real: SutState; oracle: OracleState },
): void {
  assertCardConservation(real, label);
  assertCoins(real, label);
  const oracleFailure = oracleCheckInvariants(oracle);
  if (oracleFailure !== undefined) {
    fail(`${label}: oracle invariant ${oracleFailure.code}: ${oracleFailure.message}`);
  }
  const realFailure = engine.checkInvariants(real);
  if (realFailure !== undefined) {
    fail(`${label}: engine invariant ${realFailure.code}: ${realFailure.message}`);
  }
  assertOracleEquivalence(real, oracle, label);
  assertMustCoup(engine, real, oracle, label);
  assertHiddenInfo(engine, real, oracle, label);
  assertLegalMovesMatch(engine, real, oracle, label);
  if (before !== undefined) {
    assertExactCoinDelta(before.real, real, before.oracle, oracle, label);
  }
}
