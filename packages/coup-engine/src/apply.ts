import { drawCards, shuffle } from "./rng.js";
import {
  claimedRoleForAction,
  cloneState,
  getPlayer,
  isBlockable,
  legalBlockRoles,
  livingPlayers,
  nextLivingActor,
  otherLivingIds,
  replacePlayer,
  requirePlayer,
} from "./query.js";
import {
  ASSASSINATE_COST,
  COUP_COST,
  MUST_COUP_COINS,
  isAlive,
  type Action,
  type ApplyResult,
  type Card,
  type Command,
  type Continuation,
  type EngineError,
  type ErrorCode,
  type GameState,
  type PlayerId,
  type PlayerState,
  type Rng,
  type Role,
} from "./types.js";

function error(code: ErrorCode, message: string): ApplyResult {
  const engineError: EngineError = { code, message };
  return { ok: false, error: engineError };
}

function ok(state: GameState): ApplyResult {
  return { ok: true, state };
}

function takeTreasury(state: GameState, amount: number): { state: GameState; taken: number } {
  const taken = Math.min(amount, state.treasury);
  return { state: { ...state, treasury: state.treasury - taken }, taken };
}

function addCoins(state: GameState, playerId: PlayerId, amount: number): GameState {
  const player = requirePlayer(state, playerId);
  return replacePlayer(state, { ...player, coins: player.coins + amount });
}

function payToTreasury(state: GameState, playerId: PlayerId, amount: number): GameState {
  const player = requirePlayer(state, playerId);
  return {
    ...replacePlayer(state, { ...player, coins: player.coins - amount }),
    treasury: state.treasury + amount,
  };
}

function livingWinner(state: GameState): PlayerId | undefined {
  const living = livingPlayers(state);
  if (living.length === 1) {
    return living[0]?.id;
  }
  return undefined;
}

function endTurn(state: GameState): GameState {
  const winner = livingWinner(state);
  if (winner !== undefined) {
    return { ...state, phase: { kind: "gameOver", winner } };
  }
  if (state.phase.kind === "gameOver") {
    return state;
  }
  const actor = nextLivingActor(state, state.actor);
  return {
    ...state,
    actor,
    turn: state.turn + 1,
    phase: { kind: "awaitAction", actor },
  };
}

function eliminateIfDead(state: GameState, playerId: PlayerId): GameState {
  const player = requirePlayer(state, playerId);
  if (player.influences.length > 0) {
    return state;
  }
  if (player.coins === 0) {
    return state;
  }
  return {
    ...replacePlayer(state, { ...player, coins: 0 }),
    treasury: state.treasury + player.coins,
  };
}

function revealInfluence(
  state: GameState,
  playerId: PlayerId,
  influenceIndex: number,
): GameState {
  const player = requirePlayer(state, playerId);
  const card = player.influences[influenceIndex];
  if (card === undefined) {
    throw new Error("invalid influence index");
  }
  const influences = player.influences.filter((_, index) => index !== influenceIndex);
  const nextPlayer: PlayerState = {
    ...player,
    influences,
    revealed: [...player.revealed, card],
  };
  return eliminateIfDead(replacePlayer(state, nextPlayer), playerId);
}

function loseInfluence(
  state: GameState,
  playerId: PlayerId,
  then: Continuation,
): GameState {
  const winner = livingWinner(state);
  if (winner !== undefined) {
    return { ...state, phase: { kind: "gameOver", winner } };
  }
  const player = getPlayer(state, playerId);
  if (player === undefined || player.influences.length === 0) {
    return runContinuation(state, then);
  }
  if (player.influences.length === 1) {
    const next = revealInfluence(state, playerId, 0);
    const afterWin = livingWinner(next);
    if (afterWin !== undefined) {
      return { ...next, phase: { kind: "gameOver", winner: afterWin } };
    }
    return runContinuation(next, then);
  }
  return {
    ...state,
    phase: {
      kind: "awaitLoseInfluence",
      actor: state.actor,
      player: playerId,
      then,
    },
  };
}

function proveClaim(
  state: GameState,
  claimant: PlayerId,
  influenceIndex: number,
  rng: Rng,
): GameState {
  const player = requirePlayer(state, claimant);
  const card = player.influences[influenceIndex];
  if (card === undefined) {
    throw new Error("invalid influence index");
  }
  const influences = player.influences.filter((_, index) => index !== influenceIndex);
  const returned = shuffle([...state.deck, card], rng);
  const drawn = drawCards(returned, 1);
  return {
    ...replacePlayer(state, {
      ...player,
      influences: [...influences, ...drawn.drawn],
    }),
    deck: drawn.deck,
  };
}

function openChallengeOrContinue(
  state: GameState,
  actor: PlayerId,
  action: Action,
): GameState {
  const claimedRole = claimedRoleForAction(action);
  if (claimedRole === undefined) {
    return openBlockOrResolve(state, actor, action);
  }
  const pending = otherLivingIds(state, actor);
  if (pending.length === 0) {
    return openBlockOrResolve(state, actor, action);
  }
  return {
    ...state,
    phase: {
      kind: "awaitActionChallenge",
      actor,
      action,
      claimedRole,
      pending,
    },
  };
}

function eligibleBlockers(state: GameState, actor: PlayerId, action: Action): PlayerId[] {
  if (action.kind === "foreignAid") {
    return otherLivingIds(state, actor);
  }
  if (action.kind === "steal" || action.kind === "assassinate") {
    const target = getPlayer(state, action.target);
    if (target !== undefined && isAlive(target)) {
      return [action.target];
    }
  }
  return [];
}

function openBlockOrResolve(
  state: GameState,
  actor: PlayerId,
  action: Action,
): GameState {
  const winner = livingWinner(state);
  if (winner !== undefined) {
    return { ...state, phase: { kind: "gameOver", winner } };
  }
  if (!isBlockable(action.kind)) {
    return resolveAction(state, actor, action);
  }
  const pending = eligibleBlockers(state, actor, action);
  if (pending.length === 0) {
    return resolveAction(state, actor, action);
  }
  return {
    ...state,
    phase: { kind: "awaitBlock", actor, action, pending },
  };
}

function resolveAction(state: GameState, actor: PlayerId, action: Action): GameState {
  const winner = livingWinner(state);
  if (winner !== undefined) {
    return { ...state, phase: { kind: "gameOver", winner } };
  }
  switch (action.kind) {
    case "income": {
      const taken = takeTreasury(state, 1);
      return endTurn(addCoins(taken.state, actor, taken.taken));
    }
    case "foreignAid": {
      const taken = takeTreasury(state, 2);
      return endTurn(addCoins(taken.state, actor, taken.taken));
    }
    case "tax": {
      const taken = takeTreasury(state, 3);
      return endTurn(addCoins(taken.state, actor, taken.taken));
    }
    case "coup": {
      const target = getPlayer(state, action.target);
      if (target === undefined || !isAlive(target)) {
        return endTurn(state);
      }
      return loseInfluence(state, action.target, { kind: "endTurn" });
    }
    case "assassinate": {
      const target = getPlayer(state, action.target);
      if (target === undefined || !isAlive(target)) {
        return endTurn(state);
      }
      return loseInfluence(state, action.target, { kind: "endTurn" });
    }
    case "steal": {
      const thief = requirePlayer(state, actor);
      const target = getPlayer(state, action.target);
      if (target === undefined || !isAlive(target)) {
        return endTurn(state);
      }
      const amount = Math.min(2, target.coins);
      const afterTarget = replacePlayer(state, {
        ...target,
        coins: target.coins - amount,
      });
      return endTurn(
        replacePlayer(afterTarget, { ...thief, coins: thief.coins + amount }),
      );
    }
    case "exchange": {
      if (state.deck.length < 2) {
        return endTurn(state);
      }
      const drawn = drawCards(state.deck, 2);
      return {
        ...state,
        deck: drawn.deck,
        phase: { kind: "awaitExchange", actor, drawn: drawn.drawn },
      };
    }
    default: {
      const exhaustive: never = action;
      throw new Error(`unhandled action ${JSON.stringify(exhaustive)}`);
    }
  }
}

function refundAssassinate(state: GameState, actor: PlayerId, action: Action): GameState {
  if (action.kind !== "assassinate") {
    return state;
  }
  return {
    ...addCoins(state, actor, ASSASSINATE_COST),
    treasury: state.treasury - ASSASSINATE_COST,
  };
}

function cancelAction(state: GameState, actor: PlayerId, action: Action): GameState {
  return endTurn(refundAssassinate(state, actor, action));
}

function runContinuation(state: GameState, then: Continuation): GameState {
  const winner = livingWinner(state);
  if (winner !== undefined) {
    return { ...state, phase: { kind: "gameOver", winner } };
  }
  switch (then.kind) {
    case "endTurn":
      return endTurn(state);
    case "openBlockOrResolve":
      return openBlockOrResolve(state, then.actor, then.action);
    case "resolveAction":
      return resolveAction(state, then.actor, then.action);
    case "cancelAction":
      return cancelAction(state, then.actor, then.action);
    case "blockSucceeded":
      return endTurn(state);
    case "afterFailedBlockChallenge":
      return resolveAction(state, then.actor, then.action);
    default: {
      const exhaustive: never = then;
      throw new Error(`unhandled continuation ${JSON.stringify(exhaustive)}`);
    }
  }
}

function requireLivingActor(
  state: GameState,
  playerId: PlayerId,
): ApplyResult | undefined {
  const player = getPlayer(state, playerId);
  if (player === undefined) {
    return error("unknownPlayer", "player is not in this game");
  }
  if (!isAlive(player)) {
    return error("eliminated", "eliminated players cannot act");
  }
  return undefined;
}

function targetError(
  state: GameState,
  actor: PlayerId,
  target: PlayerId,
): ApplyResult | undefined {
  if (target === actor) {
    return error("cannotTargetSelf", "cannot target yourself");
  }
  const player = getPlayer(state, target);
  if (player === undefined) {
    return error("invalidTarget", "target is not in this game");
  }
  if (!isAlive(player)) {
    return error("invalidTarget", "cannot target an eliminated player");
  }
  return undefined;
}

function applyAction(
  state: GameState,
  playerId: PlayerId,
  command: Action,
): ApplyResult {
  if (state.phase.kind !== "awaitAction") {
    return error("wrongPhase", "an action can only start on your turn");
  }
  if (state.phase.actor !== playerId) {
    return error("notActor", "only the current player may act");
  }
  const actor = requirePlayer(state, playerId);
  if (actor.coins >= MUST_COUP_COINS && command.kind !== "coup") {
    return error("mustCoup", "a player with 10 or more coins must Coup");
  }
  if (command.kind === "coup" || command.kind === "assassinate" || command.kind === "steal") {
    const badTarget = targetError(state, playerId, command.target);
    if (badTarget !== undefined) {
      return badTarget;
    }
  }
  if (command.kind === "coup" && actor.coins < COUP_COST) {
    return error("insufficientCoins", "Coup costs 7 coins");
  }
  if (command.kind === "assassinate" && actor.coins < ASSASSINATE_COST) {
    return error("insufficientCoins", "Assassinate costs 3 coins");
  }

  let next = state;
  if (command.kind === "coup") {
    next = payToTreasury(next, playerId, COUP_COST);
    next = resolveAction(next, playerId, command);
    return ok(next);
  }
  if (command.kind === "assassinate") {
    next = payToTreasury(next, playerId, ASSASSINATE_COST);
    next = openChallengeOrContinue(next, playerId, command);
    return ok(next);
  }
  if (command.kind === "income") {
    return ok(resolveAction(next, playerId, command));
  }
  if (command.kind === "foreignAid") {
    return ok(openBlockOrResolve(next, playerId, command));
  }
  return ok(openChallengeOrContinue(next, playerId, command));
}

function removePending(
  pending: readonly PlayerId[],
  playerId: PlayerId,
): PlayerId[] {
  return pending.filter((id) => id !== playerId);
}

function applyPass(state: GameState, playerId: PlayerId): ApplyResult {
  const phase = state.phase;
  if (phase.kind === "awaitActionChallenge") {
    if (phase.actor === playerId) {
      return error("cannotChallengeSelf", "the actor cannot pass their own claim window");
    }
    if (!phase.pending.includes(playerId)) {
      return error("alreadyResponded", "player has already responded or cannot respond");
    }
    const pending = removePending(phase.pending, playerId);
    if (pending.length > 0) {
      return ok({ ...state, phase: { ...phase, pending } });
    }
    return ok(openBlockOrResolve(state, phase.actor, phase.action));
  }
  if (phase.kind === "awaitBlock") {
    if (!phase.pending.includes(playerId)) {
      return error("alreadyResponded", "player has already responded or cannot block");
    }
    const pending = removePending(phase.pending, playerId);
    if (pending.length > 0) {
      return ok({ ...state, phase: { ...phase, pending } });
    }
    return ok(resolveAction(state, phase.actor, phase.action));
  }
  if (phase.kind === "awaitBlockChallenge") {
    if (phase.blocker === playerId) {
      return error("cannotChallengeSelf", "the blocker cannot pass their own claim window");
    }
    if (!phase.pending.includes(playerId)) {
      return error("alreadyResponded", "player has already responded or cannot respond");
    }
    const pending = removePending(phase.pending, playerId);
    if (pending.length > 0) {
      return ok({ ...state, phase: { ...phase, pending } });
    }
    return ok(endTurn(state));
  }
  return error("wrongPhase", "pass is only legal in a challenge or block window");
}

function applyChallenge(state: GameState, playerId: PlayerId): ApplyResult {
  const phase = state.phase;
  if (phase.kind === "awaitActionChallenge") {
    if (phase.actor === playerId) {
      return error("cannotChallengeSelf", "the actor cannot challenge their own claim");
    }
    if (!phase.pending.includes(playerId)) {
      return error("alreadyResponded", "challenge window is closed for this player");
    }
    return ok({
      ...state,
      phase: {
        kind: "awaitProve",
        claimant: phase.actor,
        challenger: playerId,
        claimedRole: phase.claimedRole,
        source: "action",
        action: phase.action,
        actor: phase.actor,
      },
    });
  }
  if (phase.kind === "awaitBlockChallenge") {
    if (phase.blocker === playerId) {
      return error("cannotChallengeSelf", "the blocker cannot challenge their own claim");
    }
    if (!phase.pending.includes(playerId)) {
      return error("alreadyResponded", "challenge window is closed for this player");
    }
    return ok({
      ...state,
      phase: {
        kind: "awaitProve",
        claimant: phase.blocker,
        challenger: playerId,
        claimedRole: phase.claimedRole,
        source: "block",
        action: phase.action,
        actor: phase.actor,
      },
    });
  }
  return error("wrongPhase", "challenge is only legal in a challenge window");
}

function applyBlock(state: GameState, playerId: PlayerId, role: Role): ApplyResult {
  const phase = state.phase;
  if (phase.kind !== "awaitBlock") {
    return error("wrongPhase", "block is only legal in a block window");
  }
  if (!phase.pending.includes(playerId)) {
    return error("notEligibleToBlock", "player cannot block this action");
  }
  const allowed = legalBlockRoles(phase.action.kind);
  if (!allowed.includes(role)) {
    return error("invalidBlockRole", "that role cannot block this action");
  }
  const pending = otherLivingIds(state, playerId);
  if (pending.length === 0) {
    return ok(endTurn(state));
  }
  return ok({
    ...state,
    phase: {
      kind: "awaitBlockChallenge",
      actor: phase.actor,
      action: phase.action,
      blocker: playerId,
      claimedRole: role,
      pending,
    },
  });
}

function applyProve(
  state: GameState,
  playerId: PlayerId,
  influenceIndex: number,
  rng: Rng,
): ApplyResult {
  const phase = state.phase;
  if (phase.kind !== "awaitProve") {
    return error("wrongPhase", "prove is only legal after a challenge");
  }
  if (phase.claimant !== playerId) {
    return error("notActor", "only the challenged player may prove");
  }
  const player = requirePlayer(state, playerId);
  const card = player.influences[influenceIndex];
  if (card === undefined) {
    return error("invalidInfluenceIndex", "influence index is out of range");
  }
  if (card.role !== phase.claimedRole) {
    return error("cannotProve", "that card does not match the claimed role");
  }
  const proved = proveClaim(state, playerId, influenceIndex, rng);
  const then: Continuation =
    phase.source === "action"
      ? { kind: "openBlockOrResolve", action: phase.action, actor: phase.actor }
      : { kind: "blockSucceeded" };
  return ok(loseInfluence(proved, phase.challenger, then));
}

function applyConcede(state: GameState, playerId: PlayerId): ApplyResult {
  const phase = state.phase;
  if (phase.kind !== "awaitProve") {
    return error("wrongPhase", "concede is only legal after a challenge");
  }
  if (phase.claimant !== playerId) {
    return error("notActor", "only the challenged player may concede");
  }
  if (phase.source === "action") {
    const refunded = refundAssassinate(state, phase.actor, phase.action);
    return ok(loseInfluence(refunded, phase.claimant, { kind: "endTurn" }));
  }
  return ok(
    loseInfluence(state, phase.claimant, {
      kind: "afterFailedBlockChallenge",
      action: phase.action,
      actor: phase.actor,
    }),
  );
}

function applyReveal(
  state: GameState,
  playerId: PlayerId,
  influenceIndex: number,
): ApplyResult {
  const phase = state.phase;
  if (phase.kind !== "awaitLoseInfluence") {
    return error("wrongPhase", "reveal is only legal when losing influence");
  }
  if (phase.player !== playerId) {
    return error("notActor", "only the losing player may reveal");
  }
  const player = requirePlayer(state, playerId);
  if (player.influences[influenceIndex] === undefined) {
    return error("invalidInfluenceIndex", "influence index is out of range");
  }
  const next = revealInfluence(state, playerId, influenceIndex);
  return ok(runContinuation(next, phase.then));
}

function applyReturnCards(
  state: GameState,
  playerId: PlayerId,
  cardIds: readonly [string, string],
  rng: Rng,
): ApplyResult {
  const phase = state.phase;
  if (phase.kind !== "awaitExchange") {
    return error("wrongPhase", "returnCards is only legal during Exchange");
  }
  if (phase.actor !== playerId) {
    return error("notActor", "only the exchanging player may return cards");
  }
  if (cardIds[0] === cardIds[1]) {
    return error("invalidReturnCards", "must return two distinct cards");
  }
  const player = requirePlayer(state, playerId);
  const pool: Card[] = [...player.influences, ...phase.drawn];
  const first = pool.find((card) => card.id === cardIds[0]);
  const second = pool.find((card) => card.id === cardIds[1]);
  if (first === undefined || second === undefined) {
    return error("invalidReturnCards", "returned cards must come from the exchange pool");
  }
  const keep = pool.filter(
    (card) => card.id !== cardIds[0] && card.id !== cardIds[1],
  );
  if (keep.length !== player.influences.length) {
    return error("invalidReturnCards", "exchange must keep the same influence count");
  }
  const deck = shuffle([...state.deck, first, second], rng);
  const next = replacePlayer(
    { ...state, deck, phase: { kind: "awaitAction", actor: playerId } },
    { ...player, influences: keep },
  );
  return ok(endTurn(next));
}

export function apply(
  state: GameState,
  playerId: PlayerId,
  command: Command,
  rng: Rng,
): ApplyResult {
  const snapshot = cloneState(state);
  if (snapshot.phase.kind === "gameOver") {
    return error("gameOver", "the game is over");
  }
  const livingError = requireLivingActor(snapshot, playerId);
  if (livingError !== undefined) {
    return livingError;
  }

  switch (command.kind) {
    case "income":
    case "foreignAid":
    case "tax":
    case "exchange":
      return applyAction(snapshot, playerId, { kind: command.kind });
    case "coup":
    case "assassinate":
    case "steal":
      return applyAction(snapshot, playerId, {
        kind: command.kind,
        target: command.target,
      });
    case "pass":
      return applyPass(snapshot, playerId);
    case "challenge":
      return applyChallenge(snapshot, playerId);
    case "block":
      return applyBlock(snapshot, playerId, command.role);
    case "prove":
      return applyProve(snapshot, playerId, command.influenceIndex, rng);
    case "concede":
      return applyConcede(snapshot, playerId);
    case "reveal":
      return applyReveal(snapshot, playerId, command.influenceIndex);
    case "returnCards":
      return applyReturnCards(snapshot, playerId, command.cardIds, rng);
    default: {
      const exhaustive: never = command;
      return error("wrongPhase", `unhandled command ${JSON.stringify(exhaustive)}`);
    }
  }
}

export function currentActor(state: GameState): PlayerId | undefined {
  if (state.phase.kind === "gameOver") {
    return undefined;
  }
  return state.actor;
}
