import {
  CHARACTERS,
  type ActionKind,
  type ApplyErrorCode,
  type ApplyResult,
  type Card,
  type Character,
  type GameCommand,
  type GameState,
  type PendingAction,
  type PendingBlock,
  type Player,
  type Resume,
  type Seat,
  isAlive,
} from "./types.ts";
import { seedRng, shuffleInPlace } from "./rng.ts";

const ACTION_CLAIM: Record<ActionKind, Character | null> = {
  income: null,
  foreign_aid: null,
  coup: null,
  tax: "duke",
  assassinate: "assassin",
  steal: "captain",
  exchange: "ambassador",
};

const BLOCK_CLAIMS: Partial<Record<ActionKind, readonly Character[]>> = {
  foreign_aid: ["duke"],
  assassinate: ["contessa"],
  steal: ["captain", "ambassador"],
};

function cloneState(state: GameState): GameState {
  return structuredClone(state);
}

function fail(code: ApplyErrorCode, message: string): ApplyResult {
  return { ok: false, code, message };
}

function playerById(state: GameState, id: string): Player | undefined {
  return state.players.find((player) => player.id === id);
}

function living(state: GameState): Player[] {
  return state.players.filter(isAlive);
}

function log(state: GameState, line: string): void {
  state.log.push(line);
}

function makeDeck(rngState: number): { deck: Card[]; rngState: number } {
  const deck: Card[] = [];
  let n = 0;
  for (const character of CHARACTERS) {
    for (let copy = 0; copy < 3; copy += 1) {
      deck.push({ id: `card_${n}_${character}_${copy}`, character });
      n += 1;
    }
  }
  return { deck, rngState: shuffleInPlace(deck, rngState) };
}

function draw(state: GameState): Card {
  const card = state.deck.pop();
  if (!card) {
    throw new Error("court deck is empty");
  }
  return card;
}

function nextLivingIndex(state: GameState, fromIndex: number): number {
  const count = state.players.length;
  for (let step = 1; step <= count; step += 1) {
    const index = (fromIndex + step) % count;
    const player = state.players[index];
    if (player && isAlive(player)) {
      return index;
    }
  }
  return fromIndex;
}

function checkWinner(state: GameState): boolean {
  const alive = living(state);
  if (alive.length === 1 && state.phase.kind !== "lobby") {
    const winner = alive[0];
    if (!winner) {
      return false;
    }
    state.phase = { kind: "game_over", winnerId: winner.id };
    log(state, `${winner.name} wins.`);
    return true;
  }
  return false;
}

function beginTurn(state: GameState): void {
  if (checkWinner(state)) {
    return;
  }
  const actor = state.players[state.turnIndex];
  if (!actor || !isAlive(actor)) {
    state.turnIndex = nextLivingIndex(state, state.turnIndex);
  }
  const current = state.players[state.turnIndex];
  if (!current) {
    return;
  }
  state.phase = { kind: "awaiting_action", actorId: current.id };
  log(state, `${current.name}'s turn.`);
}

function endTurn(state: GameState): void {
  if (checkWinner(state)) {
    return;
  }
  state.turnIndex = nextLivingIndex(state, state.turnIndex);
  beginTurn(state);
}

function eligibleBlockers(state: GameState, action: PendingAction): string[] {
  if (action.kind === "foreign_aid") {
    return living(state)
      .filter((player) => player.id !== action.actorId)
      .map((player) => player.id);
  }
  if (
    (action.kind === "steal" || action.kind === "assassinate") &&
    action.targetId
  ) {
    const target = playerById(state, action.targetId);
    if (target && isAlive(target)) {
      return [target.id];
    }
  }
  return [];
}

function respondersFor(
  state: GameState,
  window: "action" | "block",
  action: PendingAction,
  block: PendingBlock | null,
): string[] {
  return living(state)
    .filter((player) => {
      if (window === "action") {
        return player.id !== action.actorId;
      }
      return block !== null && player.id !== block.blockerId;
    })
    .map((player) => player.id);
}

export function waitingOn(state: GameState): string[] {
  const phase = state.phase;
  if (phase.kind !== "awaiting_response") {
    return [];
  }
  const needed = respondersFor(state, phase.window, phase.action, phase.block);
  return needed.filter((id) => !phase.responded.includes(id));
}

function openActionResponse(
  state: GameState,
  action: PendingAction,
  blockOnly: boolean,
): void {
  const responders = respondersFor(state, "action", action, null);
  if (responders.length === 0) {
    resolveAction(state, action);
    return;
  }
  const canChallenge = action.claim !== null && !blockOnly;
  const blockers = eligibleBlockers(state, action);
  const canBlock = blockers.length > 0;
  if (!canChallenge && !canBlock) {
    resolveAction(state, action);
    return;
  }
  const responded = blockOnly
    ? responders.filter((id) => !blockers.includes(id))
    : [];
  state.phase = {
    kind: "awaiting_response",
    window: "action",
    action,
    block: null,
    pendingBlock: null,
    responded,
    challengeOpen: canChallenge,
  };
  if (waitingOn(state).length === 0) {
    resolveAction(state, action);
  }
}

function openBlockResponse(
  state: GameState,
  action: PendingAction,
  block: PendingBlock,
): void {
  const blocker = playerById(state, block.blockerId);
  log(state, `${blocker?.name ?? block.blockerId} stands on the block.`);
  const responders = respondersFor(state, "block", action, block);
  if (responders.length === 0) {
    finishBlocked(state);
    return;
  }
  state.phase = {
    kind: "awaiting_response",
    window: "block",
    action,
    block,
    pendingBlock: null,
    responded: [],
    challengeOpen: true,
  };
}

function finishBlocked(state: GameState): void {
  log(state, "The action is blocked.");
  endTurn(state);
}

function revealCard(state: GameState, player: Player, cardId: string): void {
  const index = player.hand.findIndex((card) => card.id === cardId);
  if (index < 0) {
    throw new Error("missing influence card");
  }
  const [card] = player.hand.splice(index, 1);
  if (!card) {
    throw new Error("missing influence card");
  }
  player.revealed.push(card);
  log(state, `${player.name} reveals ${card.character}.`);
  if (player.hand.length === 0) {
    log(state, `${player.name} is out. Coins return to the treasury.`);
    player.coins = 0;
  }
}

function requestInfluenceLoss(
  state: GameState,
  playerId: string,
  resume: Resume,
): void {
  const player = playerById(state, playerId);
  if (!player || player.hand.length === 0) {
    resumeAfterLoss(state, resume);
    return;
  }
  if (player.hand.length === 1) {
    const card = player.hand[0];
    if (card) {
      revealCard(state, player, card.id);
    }
    resumeAfterLoss(state, resume);
    return;
  }
  state.phase = { kind: "awaiting_influence_loss", playerId, resume };
}

function resumeAfterLoss(state: GameState, resume: Resume): void {
  if (checkWinner(state)) {
    return;
  }
  switch (resume.kind) {
    case "end_turn":
      endTurn(state);
      return;
    case "continue_after_action_challenge_won":
      openActionResponse(state, resume.action, true);
      return;
    case "resolve_action":
      resolveAction(state, resume.action);
      return;
  }
}

function resolveAction(state: GameState, action: PendingAction): void {
  const actor = playerById(state, action.actorId);
  if (!actor || !isAlive(actor)) {
    endTurn(state);
    return;
  }
  switch (action.kind) {
    case "income":
      actor.coins += 1;
      log(state, `${actor.name} takes income.`);
      endTurn(state);
      return;
    case "foreign_aid":
      actor.coins += 2;
      log(state, `${actor.name} takes foreign aid.`);
      endTurn(state);
      return;
    case "tax":
      actor.coins += 3;
      log(state, `${actor.name} taxes 3 coins.`);
      endTurn(state);
      return;
    case "steal": {
      const target = action.targetId
        ? playerById(state, action.targetId)
        : undefined;
      if (!target || !isAlive(target)) {
        endTurn(state);
        return;
      }
      const amount = Math.min(2, target.coins);
      target.coins -= amount;
      actor.coins += amount;
      log(state, `${actor.name} steals ${amount} from ${target.name}.`);
      endTurn(state);
      return;
    }
    case "coup":
    case "assassinate": {
      const target = action.targetId
        ? playerById(state, action.targetId)
        : undefined;
      if (!target || !isAlive(target)) {
        endTurn(state);
        return;
      }
      log(
        state,
        action.kind === "coup"
          ? `${actor.name} coups ${target.name}.`
          : `${actor.name} assassinates ${target.name}.`,
      );
      requestInfluenceLoss(state, target.id, { kind: "end_turn" });
      return;
    }
    case "exchange": {
      if (state.deck.length < 2) {
        endTurn(state);
        return;
      }
      const drawn = [draw(state), draw(state)];
      state.phase = {
        kind: "awaiting_exchange",
        playerId: actor.id,
        pool: [...actor.hand, ...drawn],
      };
      log(state, `${actor.name} exchanges with the court.`);
      return;
    }
  }
}

function proveClaim(state: GameState, player: Player, claim: Character): boolean {
  const card = player.hand.find((entry) => entry.character === claim);
  if (!card) {
    return false;
  }
  log(
    state,
    `${player.name} reveals ${card.character} and returns it to the court.`,
  );
  player.hand = player.hand.filter((entry) => entry.id !== card.id);
  state.deck.push(card);
  state.rngState = shuffleInPlace(state.deck, state.rngState);
  player.hand.push(draw(state));
  return true;
}

function refundIfNeeded(state: GameState, action: PendingAction): void {
  if (action.paid <= 0) {
    return;
  }
  const actor = playerById(state, action.actorId);
  if (actor) {
    actor.coins += action.paid;
    log(state, `${actor.name} is refunded ${action.paid} coins.`);
  }
}

function closeActionWindow(state: GameState): void {
  if (state.phase.kind !== "awaiting_response" || state.phase.window !== "action") {
    return;
  }
  const { action, pendingBlock } = state.phase;
  if (pendingBlock) {
    openBlockResponse(state, action, pendingBlock);
    return;
  }
  resolveAction(state, action);
}

function closeBlockWindow(state: GameState): void {
  if (state.phase.kind !== "awaiting_response" || state.phase.window !== "block") {
    return;
  }
  finishBlocked(state);
}

export function startGame(seats: Seat[], seed: number): GameState {
  if (seats.length < 2 || seats.length > 6) {
    throw new Error("Coup needs 2 to 6 players");
  }
  let rngState = seedRng(seed);
  const made = makeDeck(rngState);
  rngState = made.rngState;
  const deck = made.deck;
  const twoPlayer = seats.length === 2;
  const players: Player[] = seats.map((seat, index) => {
    const first = deck.pop();
    const second = deck.pop();
    const hand = [first, second].filter((card): card is Card => card !== undefined);
    const coins = twoPlayer && index === 0 ? 1 : 2;
    return {
      id: seat.id,
      name: seat.name,
      coins,
      hand,
      revealed: [],
    };
  });
  const state: GameState = {
    players,
    deck,
    turnIndex: 0,
    phase: { kind: "lobby" },
    log: [`Game start with ${seats.length} players.`],
    rngState,
  };
  beginTurn(state);
  return state;
}

function canAfford(player: Player, action: ActionKind): boolean {
  if (player.coins >= 10) {
    return action === "coup";
  }
  if (action === "coup") {
    return player.coins >= 7;
  }
  if (action === "assassinate") {
    return player.coins >= 3;
  }
  return true;
}

function needsTarget(action: ActionKind): boolean {
  return action === "coup" || action === "assassinate" || action === "steal";
}

export function legalCommands(state: GameState, playerId: string): GameCommand[] {
  const player = playerById(state, playerId);
  if (!player) {
    return [];
  }
  const phase = state.phase;
  if (phase.kind === "awaiting_action") {
    if (phase.actorId !== playerId || !isAlive(player)) {
      return [];
    }
    const commands: GameCommand[] = [];
    const targets = living(state).filter((entry) => entry.id !== playerId);
    for (const action of [
      "income",
      "foreign_aid",
      "coup",
      "tax",
      "assassinate",
      "steal",
      "exchange",
    ] as const) {
      if (!canAfford(player, action)) {
        continue;
      }
      if (needsTarget(action)) {
        for (const target of targets) {
          commands.push({ type: "action", action, targetId: target.id });
        }
      } else {
        commands.push({ type: "action", action });
      }
    }
    return commands;
  }
  if (phase.kind === "awaiting_response") {
    if (!isAlive(player) || !waitingOn(state).includes(playerId)) {
      return [];
    }
    const commands: GameCommand[] = [{ type: "pass" }];
    if (phase.challengeOpen) {
      commands.push({ type: "challenge" });
    }
    if (phase.window === "action") {
      if (
        eligibleBlockers(state, phase.action).includes(playerId) &&
        !phase.pendingBlock
      ) {
        for (const character of BLOCK_CLAIMS[phase.action.kind] ?? []) {
          commands.push({ type: "block", character });
        }
      }
    }
    return commands;
  }
  if (phase.kind === "awaiting_influence_loss") {
    if (phase.playerId !== playerId) {
      return [];
    }
    return player.hand.map((card) => ({
      type: "lose_influence" as const,
      cardId: card.id,
    }));
  }
  if (phase.kind === "awaiting_exchange") {
    if (phase.playerId !== playerId) {
      return [];
    }
    const commands: GameCommand[] = [];
    const ids = phase.pool.map((card) => card.id);
    for (let i = 0; i < ids.length; i += 1) {
      for (let j = i + 1; j < ids.length; j += 1) {
        const a = ids[i];
        const b = ids[j];
        if (a && b) {
          commands.push({ type: "exchange", keepIds: [a, b] });
        }
      }
    }
    return commands;
  }
  return [];
}

function commandEquals(a: GameCommand, b: GameCommand): boolean {
  if (a.type !== b.type) {
    return false;
  }
  if (a.type === "action" && b.type === "action") {
    return a.action === b.action && a.targetId === b.targetId;
  }
  if (a.type === "block" && b.type === "block") {
    return a.character === b.character;
  }
  if (a.type === "lose_influence" && b.type === "lose_influence") {
    return a.cardId === b.cardId;
  }
  if (a.type === "exchange" && b.type === "exchange") {
    const left = [...a.keepIds].sort().join(",");
    const right = [...b.keepIds].sort().join(",");
    return left === right;
  }
  return true;
}

export function applyCommand(
  current: GameState,
  playerId: string,
  command: GameCommand,
): ApplyResult {
  const state = cloneState(current);
  const player = playerById(state, playerId);
  if (!player) {
    return fail("unknown_player", "Unknown player");
  }
  if (state.phase.kind === "game_over") {
    return fail("game_over", "Game is over");
  }
  const legal = legalCommands(state, playerId);
  if (!legal.some((entry) => commandEquals(entry, command))) {
    if (
      state.phase.kind === "awaiting_action" &&
      state.phase.actorId !== playerId
    ) {
      return fail("not_your_turn", "Not your turn");
    }
    if (
      command.type === "action" &&
      command.targetId &&
      !living(state).some(
        (entry) => entry.id === command.targetId && entry.id !== playerId,
      )
    ) {
      return fail("invalid_target", "Invalid target");
    }
    const phaseKind = state.phase.kind;
    const commandType = command.type;
    if (
      (phaseKind === "awaiting_action" && commandType !== "action") ||
      (phaseKind === "awaiting_response" &&
        commandType !== "pass" &&
        commandType !== "challenge" &&
        commandType !== "block") ||
      (phaseKind === "awaiting_influence_loss" &&
        commandType !== "lose_influence") ||
      (phaseKind === "awaiting_exchange" && commandType !== "exchange") ||
      phaseKind === "lobby"
    ) {
      return fail("wrong_phase", "Action is not legal in the current phase");
    }
    if (commandType === "lose_influence" || commandType === "exchange") {
      return fail("invalid_card", "Invalid card choice");
    }
    return fail("illegal_action", "Illegal action");
  }

  if (command.type === "action") {
    return applyAction(state, player, command.action, command.targetId ?? null);
  }
  if (command.type === "pass") {
    return applyPass(state, player);
  }
  if (command.type === "challenge") {
    return applyChallenge(state, player);
  }
  if (command.type === "block") {
    return applyBlock(state, player, command.character);
  }
  if (command.type === "lose_influence") {
    return applyLoseInfluence(state, player, command.cardId);
  }
  return applyExchange(state, player, command.keepIds);
}

function applyAction(
  state: GameState,
  player: Player,
  action: ActionKind,
  targetId: string | null,
): ApplyResult {
  const claim = ACTION_CLAIM[action];
  let paid = 0;
  if (action === "coup") {
    paid = 7;
  } else if (action === "assassinate") {
    paid = 3;
  }
  player.coins -= paid;
  const pending: PendingAction = {
    actorId: player.id,
    kind: action,
    targetId,
    claim,
    paid,
  };
  const target = targetId ? playerById(state, targetId) : undefined;
  const claimText = claim ? ` claiming ${claim}` : "";
  const targetText = target ? ` targeting ${target.name}` : "";
  log(state, `${player.name} declares ${action}${claimText}${targetText}.`);
  if (action === "income" || action === "coup") {
    resolveAction(state, pending);
  } else {
    openActionResponse(state, pending, false);
  }
  return { ok: true, state };
}

function applyPass(state: GameState, player: Player): ApplyResult {
  if (state.phase.kind !== "awaiting_response") {
    return fail("wrong_phase", "No response window");
  }
  state.phase.responded.push(player.id);
  log(state, `${player.name} passes.`);
  if (waitingOn(state).length === 0) {
    if (state.phase.window === "action") {
      closeActionWindow(state);
    } else {
      closeBlockWindow(state);
    }
  }
  return { ok: true, state };
}

function applyChallenge(state: GameState, player: Player): ApplyResult {
  if (state.phase.kind !== "awaiting_response") {
    return fail("wrong_phase", "No challenge window");
  }
  const phase = state.phase;
  if (phase.window === "action") {
    const claim = phase.action.claim;
    if (!claim || !phase.challengeOpen) {
      return fail("illegal_action", "This action cannot be challenged");
    }
    const action = phase.action;
    const claimed = playerById(state, action.actorId);
    if (!claimed) {
      return fail("unknown_player", "Missing actor");
    }
    log(state, `${player.name} challenges ${claimed.name}'s ${claim}.`);
    if (proveClaim(state, claimed, claim)) {
      log(state, `${claimed.name} wins the challenge.`);
      requestInfluenceLoss(state, player.id, {
        kind: "continue_after_action_challenge_won",
        action,
      });
    } else {
      log(state, `${claimed.name} loses the challenge.`);
      refundIfNeeded(state, action);
      requestInfluenceLoss(state, claimed.id, { kind: "end_turn" });
    }
    return { ok: true, state };
  }
  const block = phase.block;
  if (!block) {
    return fail("illegal_action", "No block to challenge");
  }
  const blocker = playerById(state, block.blockerId);
  if (!blocker) {
    return fail("unknown_player", "Missing blocker");
  }
  log(state, `${player.name} challenges ${blocker.name}'s ${block.claim}.`);
  if (proveClaim(state, blocker, block.claim)) {
    log(state, `${blocker.name} wins the challenge.`);
    requestInfluenceLoss(state, player.id, { kind: "end_turn" });
  } else {
    log(state, `${blocker.name} loses the challenge.`);
    requestInfluenceLoss(state, blocker.id, {
      kind: "resolve_action",
      action: phase.action,
    });
  }
  return { ok: true, state };
}

function applyBlock(
  state: GameState,
  player: Player,
  character: Character,
): ApplyResult {
  if (
    state.phase.kind !== "awaiting_response" ||
    state.phase.window !== "action"
  ) {
    return fail("wrong_phase", "No block window");
  }
  state.phase.pendingBlock = { blockerId: player.id, claim: character };
  state.phase.responded.push(player.id);
  log(state, `${player.name} declares a block claiming ${character}.`);
  if (waitingOn(state).length === 0) {
    closeActionWindow(state);
  }
  return { ok: true, state };
}

function applyLoseInfluence(
  state: GameState,
  player: Player,
  cardId: string,
): ApplyResult {
  if (state.phase.kind !== "awaiting_influence_loss") {
    return fail("wrong_phase", "No influence to lose");
  }
  const resume = state.phase.resume;
  revealCard(state, player, cardId);
  resumeAfterLoss(state, resume);
  return { ok: true, state };
}

function applyExchange(
  state: GameState,
  player: Player,
  keepIds: [string, string],
): ApplyResult {
  if (state.phase.kind !== "awaiting_exchange") {
    return fail("wrong_phase", "No exchange in progress");
  }
  const pool = state.phase.pool;
  const keep = keepIds.map((id) => pool.find((card) => card.id === id));
  if (keep.some((card) => card === undefined) || keepIds[0] === keepIds[1]) {
    return fail("invalid_card", "Invalid exchange selection");
  }
  const kept = keep.filter((card): card is Card => card !== undefined);
  const returned = pool.filter((card) => !keepIds.includes(card.id));
  player.hand = kept;
  state.deck.push(...returned);
  state.rngState = shuffleInPlace(state.deck, state.rngState);
  log(state, `${player.name} finishes the exchange.`);
  endTurn(state);
  return { ok: true, state };
}

export { ACTION_CLAIM, BLOCK_CLAIMS };
