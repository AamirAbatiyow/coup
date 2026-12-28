import { oracleDraw, oracleShuffle } from "./rng.ts";
import {
  ORACLE_ASSASSINATE_COST,
  ORACLE_COUP_COST,
  ORACLE_MUST_COUP_COINS,
  oracleAlive,
  type OracleAction,
  type OracleApplyResult,
  type OracleCard,
  type OracleCommand,
  type OracleContinuation,
  type OraclePlayer,
  type OracleRng,
  type OracleRole,
  type OracleState,
} from "./types.ts";

function err(code: string, message: string): OracleApplyResult {
  return { ok: false, code, message };
}

function ok(state: OracleState): OracleApplyResult {
  return { ok: true, state };
}

function cloneState(state: OracleState): OracleState {
  return structuredClone(state);
}

function getPlayer(state: OracleState, id: string): OraclePlayer | undefined {
  return state.players.find((player) => player.id === id);
}

function requirePlayer(state: OracleState, id: string): OraclePlayer {
  const player = getPlayer(state, id);
  if (player === undefined) {
    throw new Error(`oracle missing player ${id}`);
  }
  return player;
}

function replacePlayer(state: OracleState, next: OraclePlayer): OracleState {
  return {
    ...state,
    players: state.players.map((player) => (player.id === next.id ? next : player)),
  };
}

function livingPlayers(state: OracleState): OraclePlayer[] {
  return state.players.filter(oracleAlive);
}

function livingIds(state: OracleState): string[] {
  return livingPlayers(state).map((player) => player.id);
}

function otherLivingIds(state: OracleState, except: string): string[] {
  return livingIds(state).filter((id) => id !== except);
}

function nextLivingActor(state: OracleState, from: string): string {
  const ids = state.players.map((player) => player.id);
  const start = ids.indexOf(from);
  if (start < 0) {
    throw new Error(`oracle missing actor ${from}`);
  }
  for (let step = 1; step <= ids.length; step += 1) {
    const id = ids[(start + step) % ids.length];
    if (id === undefined) {
      continue;
    }
    const player = getPlayer(state, id);
    if (player !== undefined && oracleAlive(player)) {
      return id;
    }
  }
  throw new Error("oracle has no living actor");
}

function claimedRoleForAction(action: OracleAction): OracleRole | undefined {
  switch (action.kind) {
    case "tax":
      return "duke";
    case "assassinate":
      return "assassin";
    case "steal":
      return "captain";
    case "exchange":
      return "ambassador";
    default:
      return undefined;
  }
}

function legalBlockRoles(actionKind: OracleAction["kind"]): readonly OracleRole[] {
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

function isBlockable(actionKind: OracleAction["kind"]): boolean {
  return legalBlockRoles(actionKind).length > 0;
}

function takeTreasury(
  state: OracleState,
  amount: number,
): { state: OracleState; taken: number } {
  const taken = Math.min(amount, state.treasury);
  return { state: { ...state, treasury: state.treasury - taken }, taken };
}

function addCoins(state: OracleState, playerId: string, amount: number): OracleState {
  const player = requirePlayer(state, playerId);
  return replacePlayer(state, { ...player, coins: player.coins + amount });
}

function payToTreasury(state: OracleState, playerId: string, amount: number): OracleState {
  const player = requirePlayer(state, playerId);
  return {
    ...replacePlayer(state, { ...player, coins: player.coins - amount }),
    treasury: state.treasury + amount,
  };
}

function livingWinner(state: OracleState): string | undefined {
  const living = livingPlayers(state);
  if (living.length === 1) {
    return living[0]?.id;
  }
  return undefined;
}

function endTurn(state: OracleState): OracleState {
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

function eliminateIfDead(state: OracleState, playerId: string): OracleState {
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
  state: OracleState,
  playerId: string,
  influenceIndex: number,
): OracleState {
  const player = requirePlayer(state, playerId);
  const card = player.influences[influenceIndex];
  if (card === undefined) {
    throw new Error("oracle invalid influence index");
  }
  const influences = player.influences.filter((_, index) => index !== influenceIndex);
  return eliminateIfDead(
    replacePlayer(state, {
      ...player,
      influences,
      revealed: [...player.revealed, card],
    }),
    playerId,
  );
}

function runContinuation(state: OracleState, then: OracleContinuation): OracleState {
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
      throw new Error(`oracle unhandled continuation ${JSON.stringify(exhaustive)}`);
    }
  }
}

function loseInfluence(
  state: OracleState,
  playerId: string,
  then: OracleContinuation,
): OracleState {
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
  state: OracleState,
  claimant: string,
  influenceIndex: number,
  rng: OracleRng,
): OracleState {
  const player = requirePlayer(state, claimant);
  const card = player.influences[influenceIndex];
  if (card === undefined) {
    throw new Error("oracle invalid influence index");
  }
  const influences = player.influences.filter((_, index) => index !== influenceIndex);
  const returned = oracleShuffle([...state.deck, card], rng);
  const drawn = oracleDraw(returned, 1);
  return {
    ...replacePlayer(state, {
      ...player,
      influences: [...influences, ...drawn.drawn],
    }),
    deck: drawn.deck,
  };
}

function eligibleBlockers(
  state: OracleState,
  actor: string,
  action: OracleAction,
): string[] {
  if (action.kind === "foreignAid") {
    return otherLivingIds(state, actor);
  }
  if (action.kind === "steal" || action.kind === "assassinate") {
    const target = getPlayer(state, action.target);
    if (target !== undefined && oracleAlive(target)) {
      return [action.target];
    }
  }
  return [];
}

function resolveAction(
  state: OracleState,
  actor: string,
  action: OracleAction,
): OracleState {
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
      if (target === undefined || !oracleAlive(target)) {
        return endTurn(state);
      }
      return loseInfluence(state, action.target, { kind: "endTurn" });
    }
    case "assassinate": {
      const target = getPlayer(state, action.target);
      if (target === undefined || !oracleAlive(target)) {
        return endTurn(state);
      }
      return loseInfluence(state, action.target, { kind: "endTurn" });
    }
    case "steal": {
      const thief = requirePlayer(state, actor);
      const target = getPlayer(state, action.target);
      if (target === undefined || !oracleAlive(target)) {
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
      const drawn = oracleDraw(state.deck, 2);
      return {
        ...state,
        deck: drawn.deck,
        phase: { kind: "awaitExchange", actor, drawn: drawn.drawn },
      };
    }
    default: {
      const exhaustive: never = action;
      throw new Error(`oracle unhandled action ${JSON.stringify(exhaustive)}`);
    }
  }
}

function openBlockOrResolve(
  state: OracleState,
  actor: string,
  action: OracleAction,
): OracleState {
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

function openChallengeOrContinue(
  state: OracleState,
  actor: string,
  action: OracleAction,
): OracleState {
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

function refundAssassinate(
  state: OracleState,
  actor: string,
  action: OracleAction,
): OracleState {
  if (action.kind !== "assassinate") {
    return state;
  }
  return {
    ...addCoins(state, actor, ORACLE_ASSASSINATE_COST),
    treasury: state.treasury - ORACLE_ASSASSINATE_COST,
  };
}

function cancelAction(
  state: OracleState,
  actor: string,
  action: OracleAction,
): OracleState {
  return endTurn(refundAssassinate(state, actor, action));
}

function requireLivingActor(
  state: OracleState,
  playerId: string,
): OracleApplyResult | undefined {
  const player = getPlayer(state, playerId);
  if (player === undefined) {
    return err("unknownPlayer", "player is not in this game");
  }
  if (!oracleAlive(player)) {
    return err("eliminated", "eliminated players cannot act");
  }
  return undefined;
}

function targetError(
  state: OracleState,
  actor: string,
  target: string,
): OracleApplyResult | undefined {
  if (target === actor) {
    return err("cannotTargetSelf", "cannot target yourself");
  }
  const player = getPlayer(state, target);
  if (player === undefined) {
    return err("invalidTarget", "target is not in this game");
  }
  if (!oracleAlive(player)) {
    return err("invalidTarget", "cannot target an eliminated player");
  }
  return undefined;
}

function applyAction(
  state: OracleState,
  playerId: string,
  command: OracleAction,
): OracleApplyResult {
  if (state.phase.kind !== "awaitAction") {
    return err("wrongPhase", "an action can only start on your turn");
  }
  if (state.phase.actor !== playerId) {
    return err("notActor", "only the current player may act");
  }
  const actor = requirePlayer(state, playerId);
  if (actor.coins >= ORACLE_MUST_COUP_COINS && command.kind !== "coup") {
    return err("mustCoup", "a player with 10 or more coins must Coup");
  }
  if (
    command.kind === "coup" ||
    command.kind === "assassinate" ||
    command.kind === "steal"
  ) {
    const badTarget = targetError(state, playerId, command.target);
    if (badTarget !== undefined) {
      return badTarget;
    }
  }
  if (command.kind === "coup" && actor.coins < ORACLE_COUP_COST) {
    return err("insufficientCoins", "Coup costs 7 coins");
  }
  if (command.kind === "assassinate" && actor.coins < ORACLE_ASSASSINATE_COST) {
    return err("insufficientCoins", "Assassinate costs 3 coins");
  }

  if (command.kind === "coup") {
    let next = payToTreasury(state, playerId, ORACLE_COUP_COST);
    next = resolveAction(next, playerId, command);
    return ok(next);
  }
  if (command.kind === "assassinate") {
    let next = payToTreasury(state, playerId, ORACLE_ASSASSINATE_COST);
    next = openChallengeOrContinue(next, playerId, command);
    return ok(next);
  }
  if (command.kind === "income") {
    return ok(resolveAction(state, playerId, command));
  }
  if (command.kind === "foreignAid") {
    return ok(openBlockOrResolve(state, playerId, command));
  }
  return ok(openChallengeOrContinue(state, playerId, command));
}

function applyPass(state: OracleState, playerId: string): OracleApplyResult {
  const phase = state.phase;
  if (phase.kind === "awaitActionChallenge") {
    if (phase.actor === playerId) {
      return err("cannotChallengeSelf", "the actor cannot pass their own claim window");
    }
    if (!phase.pending.includes(playerId)) {
      return err("alreadyResponded", "player has already responded or cannot respond");
    }
    const pending = phase.pending.filter((id) => id !== playerId);
    if (pending.length > 0) {
      return ok({ ...state, phase: { ...phase, pending } });
    }
    return ok(openBlockOrResolve(state, phase.actor, phase.action));
  }
  if (phase.kind === "awaitBlock") {
    if (!phase.pending.includes(playerId)) {
      return err("alreadyResponded", "player has already responded or cannot block");
    }
    const pending = phase.pending.filter((id) => id !== playerId);
    if (pending.length > 0) {
      return ok({ ...state, phase: { ...phase, pending } });
    }
    return ok(resolveAction(state, phase.actor, phase.action));
  }
  if (phase.kind === "awaitBlockChallenge") {
    if (phase.blocker === playerId) {
      return err("cannotChallengeSelf", "the blocker cannot pass their own claim window");
    }
    if (!phase.pending.includes(playerId)) {
      return err("alreadyResponded", "player has already responded or cannot respond");
    }
    const pending = phase.pending.filter((id) => id !== playerId);
    if (pending.length > 0) {
      return ok({ ...state, phase: { ...phase, pending } });
    }
    return ok(endTurn(state));
  }
  return err("wrongPhase", "pass is only legal in a challenge or block window");
}

function applyChallenge(state: OracleState, playerId: string): OracleApplyResult {
  const phase = state.phase;
  if (phase.kind === "awaitActionChallenge") {
    if (phase.actor === playerId) {
      return err("cannotChallengeSelf", "the actor cannot challenge their own claim");
    }
    if (!phase.pending.includes(playerId)) {
      return err("alreadyResponded", "challenge window is closed for this player");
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
      return err("cannotChallengeSelf", "the blocker cannot challenge their own claim");
    }
    if (!phase.pending.includes(playerId)) {
      return err("alreadyResponded", "challenge window is closed for this player");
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
  return err("wrongPhase", "challenge is only legal in a challenge window");
}

function applyBlock(
  state: OracleState,
  playerId: string,
  role: OracleRole,
): OracleApplyResult {
  const phase = state.phase;
  if (phase.kind !== "awaitBlock") {
    return err("wrongPhase", "block is only legal in a block window");
  }
  if (!phase.pending.includes(playerId)) {
    return err("notEligibleToBlock", "player cannot block this action");
  }
  const allowed = legalBlockRoles(phase.action.kind);
  if (!allowed.includes(role)) {
    return err("invalidBlockRole", "that role cannot block this action");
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
  state: OracleState,
  playerId: string,
  influenceIndex: number,
  rng: OracleRng,
): OracleApplyResult {
  const phase = state.phase;
  if (phase.kind !== "awaitProve") {
    return err("wrongPhase", "prove is only legal after a challenge");
  }
  if (phase.claimant !== playerId) {
    return err("notActor", "only the challenged player may prove");
  }
  const player = requirePlayer(state, playerId);
  const card = player.influences[influenceIndex];
  if (card === undefined) {
    return err("invalidInfluenceIndex", "influence index is out of range");
  }
  if (card.role !== phase.claimedRole) {
    return err("cannotProve", "that card does not match the claimed role");
  }
  const proved = proveClaim(state, playerId, influenceIndex, rng);
  const then: OracleContinuation =
    phase.source === "action"
      ? { kind: "openBlockOrResolve", action: phase.action, actor: phase.actor }
      : { kind: "blockSucceeded" };
  return ok(loseInfluence(proved, phase.challenger, then));
}

function applyConcede(state: OracleState, playerId: string): OracleApplyResult {
  const phase = state.phase;
  if (phase.kind !== "awaitProve") {
    return err("wrongPhase", "concede is only legal after a challenge");
  }
  if (phase.claimant !== playerId) {
    return err("notActor", "only the challenged player may concede");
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
  state: OracleState,
  playerId: string,
  influenceIndex: number,
): OracleApplyResult {
  const phase = state.phase;
  if (phase.kind !== "awaitLoseInfluence") {
    return err("wrongPhase", "reveal is only legal when losing influence");
  }
  if (phase.player !== playerId) {
    return err("notActor", "only the losing player may reveal");
  }
  const player = requirePlayer(state, playerId);
  if (player.influences[influenceIndex] === undefined) {
    return err("invalidInfluenceIndex", "influence index is out of range");
  }
  const next = revealInfluence(state, playerId, influenceIndex);
  return ok(runContinuation(next, phase.then));
}

function applyReturnCards(
  state: OracleState,
  playerId: string,
  cardIds: readonly [string, string],
  rng: OracleRng,
): OracleApplyResult {
  const phase = state.phase;
  if (phase.kind !== "awaitExchange") {
    return err("wrongPhase", "returnCards is only legal during Exchange");
  }
  if (phase.actor !== playerId) {
    return err("notActor", "only the exchanging player may return cards");
  }
  if (cardIds[0] === cardIds[1]) {
    return err("invalidReturnCards", "must return two distinct cards");
  }
  const player = requirePlayer(state, playerId);
  const pool: OracleCard[] = [...player.influences, ...phase.drawn];
  const first = pool.find((card) => card.id === cardIds[0]);
  const second = pool.find((card) => card.id === cardIds[1]);
  if (first === undefined || second === undefined) {
    return err("invalidReturnCards", "returned cards must come from the exchange pool");
  }
  const keep = pool.filter(
    (card) => card.id !== cardIds[0] && card.id !== cardIds[1],
  );
  if (keep.length !== player.influences.length) {
    return err("invalidReturnCards", "exchange must keep the same influence count");
  }
  const deck = oracleShuffle([...state.deck, first, second], rng);
  const next = replacePlayer(
    { ...state, deck, phase: { kind: "awaitAction", actor: playerId } },
    { ...player, influences: keep },
  );
  return ok(endTurn(next));
}

export function oracleApply(
  state: OracleState,
  playerId: string,
  command: OracleCommand,
  rng: OracleRng,
): OracleApplyResult {
  const snapshot = cloneState(state);
  if (snapshot.phase.kind === "gameOver") {
    return err("gameOver", "the game is over");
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
      return err("wrongPhase", `unhandled command ${JSON.stringify(exhaustive)}`);
    }
  }
}
