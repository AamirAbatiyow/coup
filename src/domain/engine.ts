import { cloneRng, seedRng, shuffleInPlace } from "./rng.js";
import {
  ASSASSINATE_COST,
  COUP_COST,
  MAX_PLAYERS,
  MIN_PLAYERS,
  TREASURY_SIZE,
  actionClaim,
  actionTargetId,
  blockClaimsFor,
  canAfford,
  describeAction,
  getPlayer,
  isBlockable,
  livingPlayers,
  makeDeck,
  mustCoup,
  nextLivingPlayerId,
  othersLiving,
  startingCoinsForSeat,
} from "./rules.js";
import {
  GameError,
  assertNever,
  type Card,
  type Character,
  type Command,
  type DeclaredAction,
  type GameEvent,
  type GameState,
  type LoggedCommand,
  type PlayerSetup,
  type PlayerState,
  type Resume,
} from "./types.js";

function cloneState(state: GameState): GameState {
  return {
    seed: state.seed,
    rng: cloneRng(state.rng),
    players: state.players.map((p) => ({
      ...p,
      influence: p.influence.map((c) => ({ ...c })),
      revealed: p.revealed.map((c) => ({ ...c })),
    })),
    deck: state.deck.map((c) => ({ ...c })),
    treasury: state.treasury,
    startingCoinsTotal: state.startingCoinsTotal,
    phase: structuredClone(state.phase),
    turn: state.turn,
    log: state.log.map((entry) => structuredClone(entry)),
    events: state.events.map((e) => ({ ...e })),
    eventSeq: state.eventSeq,
  };
}

function pushEvent(state: GameState, text: string): void {
  const event: GameEvent = { t: state.eventSeq, text };
  state.eventSeq += 1;
  state.events.push(event);
}

function requireLiving(player: PlayerState): void {
  if (!player.alive) {
    throw new GameError(`${player.name} is eliminated and can only spectate`);
  }
}

function takeFromTreasury(state: GameState, amount: number): number {
  const taken = Math.min(amount, state.treasury);
  state.treasury -= taken;
  return taken;
}

function payToTreasury(state: GameState, player: PlayerState, amount: number): void {
  if (player.coins < amount) {
    throw new GameError(`${player.name} cannot afford ${amount} coins`);
  }
  player.coins -= amount;
  state.treasury += amount;
}

function refundFromTreasury(
  state: GameState,
  player: PlayerState,
  amount: number,
): void {
  const refund = Math.min(amount, state.treasury);
  state.treasury -= refund;
  player.coins += refund;
}

function eliminateIfDead(state: GameState, player: PlayerState): void {
  if (player.influence.length === 0 && player.alive) {
    player.alive = false;
    const returned = player.coins;
    state.treasury += returned;
    player.coins = 0;
    if (returned > 0) {
      pushEvent(
        state,
        `${player.name} is eliminated and returns ${returned} coin(s) to the Treasury.`,
      );
    } else {
      pushEvent(state, `${player.name} is eliminated.`);
    }
  }
}

function maybeEndGame(state: GameState): boolean {
  const living = livingPlayers(state);
  if (living.length === 1) {
    const winner = living[0]!;
    state.phase = { type: "GameOver", winnerId: winner.id };
    pushEvent(state, `${winner.name} wins. Seed ${state.seed}.`);
    return true;
  }
  if (living.length === 0) {
    throw new Error("All players eliminated");
  }
  return false;
}

function startTurn(state: GameState, playerId: string): void {
  if (maybeEndGame(state)) {
    return;
  }
  const player = getPlayer(state, playerId);
  if (!player.alive) {
    startTurn(state, nextLivingPlayerId(state, playerId));
    return;
  }
  state.turn += 1;
  state.phase = { type: "AwaitingAction", playerId };
  if (mustCoup(player)) {
    pushEvent(
      state,
      `${player.name} starts the turn with ${player.coins} coins and must Coup.`,
    );
  } else {
    pushEvent(state, `${player.name}'s turn.`);
  }
}

function revealCard(
  state: GameState,
  player: PlayerState,
  cardIndex: number,
): Card {
  if (cardIndex < 0 || cardIndex >= player.influence.length) {
    throw new GameError("Invalid influence card");
  }
  const [card] = player.influence.splice(cardIndex, 1);
  if (!card) {
    throw new GameError("Invalid influence card");
  }
  player.revealed.push(card);
  pushEvent(state, `${player.name} reveals ${card.character}.`);
  eliminateIfDead(state, player);
  return card;
}

function lastDeclaredAction(
  state: GameState,
): { actorId: string; action: DeclaredAction } | null {
  for (let i = state.log.length - 1; i >= 0; i--) {
    const entry = state.log[i]!;
    if (entry.command.type === "DeclareAction") {
      return { actorId: entry.playerId, action: entry.command.action };
    }
  }
  return null;
}

function currentActionContext(state: GameState): {
  actorId: string;
  action: DeclaredAction;
} | null {
  const phase = state.phase;
  switch (phase.type) {
    case "AwaitingActionResponse":
    case "AwaitingBlockResponse":
      return { actorId: phase.actorId, action: phase.action };
    case "AwaitingInfluenceLoss":
    case "AwaitingExchangeSelection":
    case "AwaitingAction":
    case "GameOver":
      return lastDeclaredAction(state);
    default:
      return assertNever(phase);
  }
}

function proveClaim(
  state: GameState,
  player: PlayerState,
  claim: Character,
): boolean {
  const index = player.influence.findIndex((c) => c.character === claim);
  if (index < 0) {
    return false;
  }
  const [shown] = player.influence.splice(index, 1);
  if (!shown) {
    return false;
  }
  pushEvent(
    state,
    `${player.name} proves ${claim} by showing it, returns it to the Court, and draws a replacement.`,
  );
  state.deck.push(shown);
  shuffleInPlace(state.rng, state.deck);
  const replacement = state.deck.pop();
  if (!replacement) {
    throw new Error("Court deck empty during challenge replacement");
  }
  player.influence.push(replacement);
  return true;
}

function waitingOthers(state: GameState, actorId: string): string[] {
  return othersLiving(state, actorId).map((p) => p.id);
}

function succeedAction(
  state: GameState,
  actorId: string,
  action: DeclaredAction,
): void {
  const actor = getPlayer(state, actorId);
  switch (action.type) {
    case "Income": {
      const gained = takeFromTreasury(state, 1);
      actor.coins += gained;
      pushEvent(state, `${actor.name} gains ${gained} coin from Income.`);
      startTurn(state, nextLivingPlayerId(state, actorId));
      return;
    }
    case "ForeignAid": {
      const gained = takeFromTreasury(state, 2);
      actor.coins += gained;
      pushEvent(state, `${actor.name} gains ${gained} coins from Foreign Aid.`);
      startTurn(state, nextLivingPlayerId(state, actorId));
      return;
    }
    case "Tax": {
      const gained = takeFromTreasury(state, 3);
      actor.coins += gained;
      pushEvent(state, `${actor.name} gains ${gained} coins from Tax.`);
      startTurn(state, nextLivingPlayerId(state, actorId));
      return;
    }
    case "Steal": {
      const target = getPlayer(state, action.targetId);
      const stolen = Math.min(2, target.coins);
      target.coins -= stolen;
      actor.coins += stolen;
      pushEvent(
        state,
        `${actor.name} steals ${stolen} coin(s) from ${target.name}.`,
      );
      startTurn(state, nextLivingPlayerId(state, actorId));
      return;
    }
    case "Coup": {
      const target = getPlayer(state, action.targetId);
      pushEvent(state, `${target.name} loses an influence to the Coup.`);
      beginInfluenceLoss(
        state,
        target.id,
        1,
        "Coup",
        { type: "NextTurn" },
        actorId,
        action,
      );
      return;
    }
    case "Assassinate": {
      const target = getPlayer(state, action.targetId);
      if (!target.alive) {
        pushEvent(state, `${target.name} is already eliminated.`);
        startTurn(state, nextLivingPlayerId(state, actorId));
        return;
      }
      pushEvent(state, `${target.name} is assassinated and loses an influence.`);
      beginInfluenceLoss(
        state,
        target.id,
        1,
        "assassination",
        { type: "NextTurn" },
        actorId,
        action,
      );
      return;
    }
    case "Exchange": {
      const drawn: Card[] = [];
      for (let i = 0; i < 2; i++) {
        const card = state.deck.pop();
        if (!card) {
          throw new Error("Court deck empty during Exchange");
        }
        drawn.push(card);
      }
      state.phase = {
        type: "AwaitingExchangeSelection",
        playerId: actorId,
        drawn,
      };
      pushEvent(state, `${actor.name} draws 2 Court cards and must return 2.`);
      return;
    }
    default:
      assertNever(action);
  }
}

function failAction(
  state: GameState,
  actorId: string,
  action: DeclaredAction,
  refund: boolean,
): void {
  const actor = getPlayer(state, actorId);
  if (refund && action.type === "Assassinate") {
    refundFromTreasury(state, actor, ASSASSINATE_COST);
    pushEvent(
      state,
      `Assassination failed the challenge. ${actor.name} is refunded ${ASSASSINATE_COST} coins.`,
    );
  } else if (action.type === "Assassinate") {
    pushEvent(state, `Assassination fails.`);
  } else {
    pushEvent(state, `${action.type} fails.`);
  }
  startTurn(state, nextLivingPlayerId(state, actorId));
}

function openBlockWindow(
  state: GameState,
  actorId: string,
  action: DeclaredAction,
): void {
  const eligible = othersLiving(state, actorId)
    .filter((p) => blockClaimsFor(action, p.id).length > 0)
    .map((p) => p.id);
  if (eligible.length === 0) {
    succeedAction(state, actorId, action);
    return;
  }
  state.phase = {
    type: "AwaitingActionResponse",
    actorId,
    action,
    window: "block",
    waitingOn: eligible,
    passed: [],
  };
  pushEvent(state, `Waiting for blocks against ${action.type}.`);
}

function afterActionUnchallenged(
  state: GameState,
  actorId: string,
  action: DeclaredAction,
): void {
  if (isBlockable(action)) {
    openBlockWindow(state, actorId, action);
    return;
  }
  succeedAction(state, actorId, action);
}

function openChallengeWindow(
  state: GameState,
  actorId: string,
  action: DeclaredAction,
): void {
  const waitingOn = waitingOthers(state, actorId);
  if (waitingOn.length === 0) {
    afterActionUnchallenged(state, actorId, action);
    return;
  }
  state.phase = {
    type: "AwaitingActionResponse",
    actorId,
    action,
    window: "challenge",
    waitingOn,
    passed: [],
  };
}

function continueAfterInfluence(
  state: GameState,
  resume: Resume,
  actorId: string,
  action: DeclaredAction | null,
): void {
  if (maybeEndGame(state)) {
    return;
  }
  switch (resume.type) {
    case "NextTurn":
      startTurn(state, nextLivingPlayerId(state, actorId));
      return;
    case "ContinueAction":
      if (!action) {
        throw new Error("Missing action for ContinueAction");
      }
      afterActionUnchallenged(state, actorId, action);
      return;
    case "ActionSucceeds":
      if (!action) {
        throw new Error("Missing action for ActionSucceeds");
      }
      succeedAction(state, actorId, action);
      return;
    case "ChallengedActionFails":
      if (!action) {
        throw new Error("Missing action for ChallengedActionFails");
      }
      failAction(state, actorId, action, false);
      return;
    case "BlockedActionFails":
      if (!action) {
        throw new Error("Missing action for BlockedActionFails");
      }
      failAction(state, actorId, action, false);
      return;
    default:
      assertNever(resume);
  }
}

function beginInfluenceLoss(
  state: GameState,
  playerId: string,
  count: number,
  reason: string,
  resume: Resume,
  actorId: string,
  action: DeclaredAction | null,
): void {
  const player = getPlayer(state, playerId);
  if (!player.alive || player.influence.length === 0 || count <= 0) {
    continueAfterInfluence(state, resume, actorId, action);
    return;
  }

  const remaining = Math.min(count, player.influence.length);
  if (player.influence.length <= remaining) {
    while (player.influence.length > 0) {
      revealCard(state, player, 0);
    }
    if (maybeEndGame(state)) {
      return;
    }
    continueAfterInfluence(state, resume, actorId, action);
    return;
  }

  state.phase = {
    type: "AwaitingInfluenceLoss",
    playerId,
    remaining,
    reason,
    resume,
  };
  pushEvent(state, `${player.name} must lose ${remaining} influence (${reason}).`);
}

function markPassed(
  waitingOn: string[],
  passed: string[],
  playerId: string,
): { waitingOn: string[]; passed: string[] } {
  if (!waitingOn.includes(playerId)) {
    throw new GameError("You are not waiting to respond");
  }
  return {
    waitingOn: waitingOn.filter((id) => id !== playerId),
    passed: [...passed, playerId],
  };
}

function declareAction(
  state: GameState,
  playerId: string,
  action: DeclaredAction,
): void {
  if (state.phase.type !== "AwaitingAction") {
    throw new GameError("It is not time to declare an action");
  }
  if (state.phase.playerId !== playerId) {
    throw new GameError("It is not your turn");
  }
  const actor = getPlayer(state, playerId);
  requireLiving(actor);

  if (mustCoup(actor) && action.type !== "Coup") {
    throw new GameError("With 10 or more coins you must Coup");
  }
  if (!canAfford(actor, action)) {
    throw new GameError("You cannot afford that action");
  }

  const targetId = actionTargetId(action);
  if (
    action.type === "Coup" ||
    action.type === "Assassinate" ||
    action.type === "Steal"
  ) {
    if (!targetId) {
      throw new GameError("That action requires a target");
    }
    if (targetId === playerId) {
      throw new GameError("You cannot target yourself");
    }
    const target = getPlayer(state, targetId);
    if (!target.alive) {
      throw new GameError("Target is eliminated");
    }
  }

  pushEvent(state, describeAction(actor.name, action, state.players));

  switch (action.type) {
    case "Income":
      succeedAction(state, playerId, action);
      return;
    case "Coup":
      payToTreasury(state, actor, COUP_COST);
      succeedAction(state, playerId, action);
      return;
    case "Assassinate":
      payToTreasury(state, actor, ASSASSINATE_COST);
      openChallengeWindow(state, playerId, action);
      return;
    case "ForeignAid":
      openBlockWindow(state, playerId, action);
      return;
    case "Tax":
    case "Steal":
    case "Exchange":
      openChallengeWindow(state, playerId, action);
      return;
    default:
      assertNever(action);
  }
}

function resolveActionChallenge(state: GameState, challengerId: string): void {
  if (state.phase.type !== "AwaitingActionResponse") {
    throw new GameError("No action to challenge");
  }
  if (state.phase.window !== "challenge") {
    throw new GameError("This action cannot be challenged now");
  }
  if (!state.phase.waitingOn.includes(challengerId)) {
    throw new GameError("You cannot challenge now");
  }
  const { actorId, action } = state.phase;
  const claim = actionClaim(action);
  if (!claim) {
    throw new GameError("That action cannot be challenged");
  }
  const challenger = getPlayer(state, challengerId);
  const actor = getPlayer(state, actorId);
  requireLiving(challenger);
  pushEvent(
    state,
    `${challenger.name} challenges ${actor.name}'s ${claim} claim.`,
  );

  if (proveClaim(state, actor, claim)) {
    beginInfluenceLoss(
      state,
      challengerId,
      1,
      "lost challenge",
      { type: "ContinueAction" },
      actorId,
      action,
    );
    return;
  }

  // Refund before influence loss so an eliminated bluffer cannot keep coins.
  if (action.type === "Assassinate") {
    refundFromTreasury(state, actor, ASSASSINATE_COST);
    pushEvent(
      state,
      `Assassination failed the challenge. ${actor.name} is refunded ${ASSASSINATE_COST} coins.`,
    );
  }

  beginInfluenceLoss(
    state,
    actorId,
    1,
    "failed challenge",
    { type: "ChallengedActionFails" },
    actorId,
    action,
  );
}

function resolveBlock(
  state: GameState,
  blockerId: string,
  claim: Character,
): void {
  if (state.phase.type !== "AwaitingActionResponse") {
    throw new GameError("No action to block");
  }
  if (state.phase.window !== "block") {
    throw new GameError("It is not time to block");
  }
  const allowed = blockClaimsFor(state.phase.action, blockerId);
  if (!allowed.includes(claim)) {
    throw new GameError("You cannot block with that claim");
  }
  const blocker = getPlayer(state, blockerId);
  requireLiving(blocker);
  const { actorId, action } = state.phase;
  pushEvent(state, `${blocker.name} claims ${claim} and blocks ${action.type}.`);

  const waitingOn = waitingOthers(state, blockerId);
  if (waitingOn.length === 0) {
    failAction(state, actorId, action, false);
    return;
  }
  state.phase = {
    type: "AwaitingBlockResponse",
    actorId,
    action,
    blockerId,
    claim,
    waitingOn,
    passed: [],
  };
}

function resolveBlockChallenge(state: GameState, challengerId: string): void {
  if (state.phase.type !== "AwaitingBlockResponse") {
    throw new GameError("No block to challenge");
  }
  if (!state.phase.waitingOn.includes(challengerId)) {
    throw new GameError("You cannot challenge now");
  }
  const { actorId, action, blockerId, claim } = state.phase;
  const challenger = getPlayer(state, challengerId);
  const blocker = getPlayer(state, blockerId);
  requireLiving(challenger);
  pushEvent(
    state,
    `${challenger.name} challenges ${blocker.name}'s ${claim} block.`,
  );

  if (proveClaim(state, blocker, claim)) {
    beginInfluenceLoss(
      state,
      challengerId,
      1,
      "lost challenge",
      { type: "BlockedActionFails" },
      actorId,
      action,
    );
    return;
  }

  beginInfluenceLoss(
    state,
    blockerId,
    1,
    "failed block challenge",
    { type: "ActionSucceeds" },
    actorId,
    action,
  );
}

function handlePass(state: GameState, playerId: string): void {
  const phase = state.phase;
  switch (phase.type) {
    case "AwaitingActionResponse": {
      const next = markPassed(phase.waitingOn, phase.passed, playerId);
      const player = getPlayer(state, playerId);
      pushEvent(state, `${player.name} passes.`);
      if (next.waitingOn.length > 0) {
        state.phase = { ...phase, ...next };
        return;
      }
      if (phase.window === "challenge") {
        afterActionUnchallenged(state, phase.actorId, phase.action);
        return;
      }
      succeedAction(state, phase.actorId, phase.action);
      return;
    }
    case "AwaitingBlockResponse": {
      const next = markPassed(phase.waitingOn, phase.passed, playerId);
      const player = getPlayer(state, playerId);
      pushEvent(state, `${player.name} passes.`);
      if (next.waitingOn.length > 0) {
        state.phase = { ...phase, ...next };
        return;
      }
      failAction(state, phase.actorId, phase.action, false);
      return;
    }
    case "AwaitingAction":
    case "AwaitingInfluenceLoss":
    case "AwaitingExchangeSelection":
    case "GameOver":
      throw new GameError("You cannot pass now");
    default:
      assertNever(phase);
  }
}

function handleChallenge(state: GameState, playerId: string): void {
  const phase = state.phase;
  switch (phase.type) {
    case "AwaitingActionResponse":
      resolveActionChallenge(state, playerId);
      return;
    case "AwaitingBlockResponse":
      resolveBlockChallenge(state, playerId);
      return;
    case "AwaitingAction":
    case "AwaitingInfluenceLoss":
    case "AwaitingExchangeSelection":
    case "GameOver":
      throw new GameError("There is nothing to challenge");
    default:
      assertNever(phase);
  }
}

function handleLoseInfluence(
  state: GameState,
  playerId: string,
  cardIndex: number,
): void {
  if (state.phase.type !== "AwaitingInfluenceLoss") {
    throw new GameError("No influence to lose");
  }
  if (state.phase.playerId !== playerId) {
    throw new GameError("You are not losing influence");
  }
  const player = getPlayer(state, playerId);
  const resume = state.phase.resume;
  const remaining = state.phase.remaining;
  const reason = state.phase.reason;
  const context = currentActionContext(state);
  revealCard(state, player, cardIndex);
  if (maybeEndGame(state)) {
    return;
  }
  if (remaining > 1 && player.alive && player.influence.length > 0) {
    state.phase = {
      type: "AwaitingInfluenceLoss",
      playerId,
      remaining: remaining - 1,
      reason,
      resume,
    };
    return;
  }
  continueAfterInfluence(
    state,
    resume,
    context?.actorId ?? playerId,
    context?.action ?? null,
  );
}

function handleExchange(
  state: GameState,
  playerId: string,
  keepIndices: number[],
): void {
  if (state.phase.type !== "AwaitingExchangeSelection") {
    throw new GameError("No exchange to resolve");
  }
  if (state.phase.playerId !== playerId) {
    throw new GameError("You are not exchanging");
  }
  const player = getPlayer(state, playerId);
  const pool = [...player.influence, ...state.phase.drawn];
  const keepCount = player.influence.length;
  const unique = new Set(keepIndices);
  if (
    keepIndices.length !== keepCount ||
    unique.size !== keepCount ||
    keepIndices.some((i) => i < 0 || i >= pool.length)
  ) {
    throw new GameError(`Choose exactly ${keepCount} card(s) to keep`);
  }
  const kept = keepIndices.map((i) => pool[i]!);
  const returned = pool.filter((_, i) => !unique.has(i));
  player.influence = kept;
  state.deck.push(...returned);
  shuffleInPlace(state.rng, state.deck);
  pushEvent(
    state,
    `${player.name} finishes the Exchange and returns 2 cards to the Court.`,
  );
  startTurn(state, nextLivingPlayerId(state, playerId));
}

export function createGame(options: {
  seed: number;
  players: PlayerSetup[];
}): GameState {
  const { seed, players } = options;
  if (players.length < MIN_PLAYERS || players.length > MAX_PLAYERS) {
    throw new GameError(`Coup requires ${MIN_PLAYERS}-${MAX_PLAYERS} players`);
  }
  const ids = new Set(players.map((p) => p.id));
  if (ids.size !== players.length) {
    throw new GameError("Player ids must be unique");
  }

  const rng = seedRng(seed);
  const deck = shuffleInPlace(rng, makeDeck());
  const seated: PlayerState[] = players.map((setup, index) => {
    const first = deck.pop();
    const second = deck.pop();
    if (!first || !second) {
      throw new Error("Not enough cards to deal");
    }
    return {
      id: setup.id,
      name: setup.name,
      coins: startingCoinsForSeat(players.length, index),
      influence: [first, second],
      revealed: [],
      alive: true,
    };
  });

  const startingCoinsTotal = seated.reduce((sum, p) => sum + p.coins, 0);
  const state: GameState = {
    seed,
    rng,
    players: seated,
    deck,
    treasury: TREASURY_SIZE - startingCoinsTotal,
    startingCoinsTotal,
    phase: { type: "AwaitingAction", playerId: seated[0]!.id },
    turn: 1,
    log: [],
    events: [],
    eventSeq: 0,
  };

  pushEvent(
    state,
    `Game start. ${seated.length} players. Court deck: ${state.deck.length}.`,
  );
  if (players.length === 2) {
    pushEvent(
      state,
      `Two-player rule: starting player ${seated[0]!.name} begins with 1 coin; ${seated[1]!.name} begins with 2.`,
    );
  }
  for (const player of seated) {
    pushEvent(
      state,
      `${player.name} starts with ${player.coins} coin${player.coins === 1 ? "" : "s"}.`,
    );
  }
  pushEvent(state, `${seated[0]!.name}'s turn.`);
  return state;
}

export function applyCommand(
  state: GameState,
  playerId: string,
  command: Command,
): GameState {
  const next = cloneState(state);
  if (next.phase.type === "GameOver") {
    throw new GameError("The game is over");
  }
  const player = next.players.find((p) => p.id === playerId);
  if (!player) {
    throw new GameError("Unknown player");
  }

  const logged: LoggedCommand = {
    playerId,
    command: structuredClone(command),
  };
  next.log.push(logged);

  switch (command.type) {
    case "DeclareAction":
      declareAction(next, playerId, command.action);
      break;
    case "Challenge":
      handleChallenge(next, playerId);
      break;
    case "Pass":
      handlePass(next, playerId);
      break;
    case "Block":
      if (next.phase.type !== "AwaitingActionResponse") {
        throw new GameError("No action to block");
      }
      resolveBlock(next, playerId, command.claim);
      break;
    case "LoseInfluence":
      handleLoseInfluence(next, playerId, command.cardIndex);
      break;
    case "Exchange":
      handleExchange(next, playerId, command.keepIndices);
      break;
    default:
      assertNever(command);
  }

  return next;
}

export function replayGame(
  seed: number,
  players: PlayerSetup[],
  log: LoggedCommand[],
): GameState {
  let state = createGame({ seed, players });
  for (const entry of log) {
    state = applyCommand(state, entry.playerId, entry.command);
  }
  return state;
}

export function listLegalActions(
  state: GameState,
  playerId: string,
): DeclaredAction[] {
  if (
    state.phase.type !== "AwaitingAction" ||
    state.phase.playerId !== playerId
  ) {
    return [];
  }
  const actor = getPlayer(state, playerId);
  if (!actor.alive) {
    return [];
  }
  const targets = othersLiving(state, playerId);
  const actions: DeclaredAction[] = [];
  if (mustCoup(actor)) {
    for (const target of targets) {
      actions.push({ type: "Coup", targetId: target.id });
    }
    return actions;
  }
  actions.push(
    { type: "Income" },
    { type: "ForeignAid" },
    { type: "Tax" },
    { type: "Exchange" },
  );
  if (actor.coins >= COUP_COST) {
    for (const target of targets) {
      actions.push({ type: "Coup", targetId: target.id });
    }
  }
  if (actor.coins >= ASSASSINATE_COST) {
    for (const target of targets) {
      actions.push({ type: "Assassinate", targetId: target.id });
    }
  }
  for (const target of targets) {
    actions.push({ type: "Steal", targetId: target.id });
  }
  return actions;
}
