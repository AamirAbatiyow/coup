import { allowedBlockClaims, claimForAction } from "./characters.js";
import { buildCourtDeck } from "./deck.js";
import type { CardId, PlayerId } from "./ids.js";
import { shuffle } from "./rng.js";
import type {
  Action,
  ApplyResult,
  Block,
  Card,
  Character,
  ChallengeSubject,
  CharacterAction,
  GameCommand,
  GameState,
  LogEvent,
  Player,
  Resume,
  Rng,
} from "./types.js";

export type NewPlayer = {
  id: PlayerId;
  name: string;
};

export function createGame(input: {
  players: NewPlayer[];
  rng: Rng;
  deck?: Card[];
}): GameState {
  if (input.players.length < 2 || input.players.length > 6) {
    throw new Error("Coup needs 2 to 6 players");
  }
  const source = input.deck ? input.deck.map(copyCard) : shuffle(buildCourtDeck(), input.rng);
  if (source.length !== 15) {
    throw new Error("Court deck must have 15 cards");
  }
  const remaining = source.map(copyCard);
  const twoPlayer = input.players.length === 2;
  const players: Player[] = input.players.map((player, index) => {
    const first = remaining.shift();
    const second = remaining.shift();
    if (!first || !second) {
      throw new Error("Not enough cards to deal");
    }
    return {
      id: player.id,
      name: player.name,
      coins: twoPlayer && index === 0 ? 1 : 2,
      cards: [copyCard(first), copyCard(second)],
      alive: true,
    };
  });
  const actor = players[0];
  if (!actor) {
    throw new Error("Missing starting player");
  }
  return {
    players,
    court: remaining,
    phase: { kind: "awaitingAction", actorId: actor.id },
    actorId: actor.id,
    log: [{ kind: "gameStarted", actorId: actor.id }],
    rng: input.rng,
  };
}

export function applyCommand(
  state: GameState,
  playerId: PlayerId,
  command: GameCommand,
): ApplyResult {
  const player = findPlayer(state, playerId);
  if (!player) {
    return fail("Unknown player");
  }
  if (state.phase.kind === "gameOver") {
    return fail("Game is over");
  }
  if (!player.alive && command.kind !== "pass") {
    return fail("Eliminated players cannot act");
  }

  switch (state.phase.kind) {
    case "awaitingAction":
      return applyTurnAction(state, player, command);
    case "awaitingChallenge":
      return applyChallengeWindow(state, player, command);
    case "awaitingBlock":
      return applyBlockWindow(state, player, command);
    case "awaitingBlockChallenge":
      return applyBlockChallengeWindow(state, player, command);
    case "awaitingProof":
      return applyProof(state, player, command);
    case "awaitingLoseInfluence":
      return applyLoseInfluence(state, player, command);
    case "awaitingExchange":
      return applyExchange(state, player, command);
    default: {
      const exhaustive: never = state.phase;
      return exhaustive;
    }
  }
}

export function legalCommands(state: GameState, playerId: PlayerId): GameCommand[] {
  const player = findPlayer(state, playerId);
  if (!player || state.phase.kind === "gameOver") {
    return [];
  }
  switch (state.phase.kind) {
    case "awaitingAction": {
      if (!player.alive || state.phase.actorId !== playerId) {
        return [];
      }
      return legalTurnActions(state, player);
    }
    case "awaitingChallenge":
      return pendingHas(state.phase.pendingPlayerIds, playerId)
        ? [{ kind: "pass" }, { kind: "challenge" }]
        : [];
    case "awaitingBlock": {
      if (!pendingHas(state.phase.pendingPlayerIds, playerId)) {
        return [];
      }
      const claims = allowedBlockClaims(state.phase.action);
      return [{ kind: "pass" }, ...claims.map((claim) => ({ kind: "block" as const, claim }))];
    }
    case "awaitingBlockChallenge":
      return pendingHas(state.phase.pendingPlayerIds, playerId)
        ? [{ kind: "pass" }, { kind: "challenge" }]
        : [];
    case "awaitingProof": {
      if (state.phase.challengedId !== playerId) {
        return [];
      }
      return [
        { kind: "concede" },
        ...state.phase.matchingCardIds.map((cardId) => ({ kind: "prove" as const, cardId })),
      ];
    }
    case "awaitingLoseInfluence": {
      if (state.phase.playerId !== playerId) {
        return [];
      }
      return unrevealed(player).map((card) => ({
        kind: "loseInfluence" as const,
        cardId: card.id,
      }));
    }
    case "awaitingExchange": {
      if (state.phase.playerId !== playerId) {
        return [];
      }
      return [{ kind: "exchangeReturn", cardIds: [] }];
    }
    default: {
      const exhaustive: never = state.phase;
      return exhaustive;
    }
  }
}

export function allCards(state: GameState): Card[] {
  return [...state.players.flatMap((player) => player.cards), ...state.court];
}

function applyTurnAction(state: GameState, player: Player, command: GameCommand): ApplyResult {
  if (state.phase.kind !== "awaitingAction" || state.phase.actorId !== player.id) {
    return fail("Not your turn");
  }
  const legal = legalTurnActions(state, player);
  if (!legal.some((item) => sameCommand(item, command))) {
    return fail("Illegal action");
  }
  switch (command.kind) {
    case "income":
      return ok(endTurn(addCoins(logAction(state, player.id, command), player.id, 1)));
    case "foreignAid": {
      const next = logAction(state, player.id, command);
      return ok(openBlockWindow(next, command));
    }
    case "coup": {
      const paid = addCoins(logAction(state, player.id, command), player.id, -7);
      return ok(
        beginLoseInfluence(paid, command.targetId, 1, { kind: "endTurn" }),
      );
    }
    case "tax":
    case "assassinate":
    case "steal":
    case "exchange": {
      let next = logAction(state, player.id, command);
      if (command.kind === "assassinate") {
        next = addCoins(next, player.id, -3);
      }
      return ok(openChallengeWindow(next, command, player.id));
    }
    default:
      return fail("Illegal action");
  }
}

function applyChallengeWindow(state: GameState, player: Player, command: GameCommand): ApplyResult {
  if (state.phase.kind !== "awaitingChallenge") {
    return fail("No challenge window");
  }
  if (!pendingHas(state.phase.pendingPlayerIds, player.id)) {
    return fail("You cannot respond now");
  }
  if (command.kind === "pass") {
    return ok(recordPass(state, player.id));
  }
  if (command.kind === "challenge") {
    const action = state.phase.action;
    const next = appendLog(state, {
      kind: "challenge",
      challengerId: player.id,
      challengedId: state.actorId,
    });
    return ok(
      openProof(next, {
        challengedId: state.actorId,
        challengerId: player.id,
        claim: claimForAction(action),
        subject: { kind: "action", action, actorId: state.actorId },
      }),
    );
  }
  return fail("Pass or challenge");
}

function applyBlockWindow(state: GameState, player: Player, command: GameCommand): ApplyResult {
  if (state.phase.kind !== "awaitingBlock") {
    return fail("No block window");
  }
  if (!pendingHas(state.phase.pendingPlayerIds, player.id)) {
    return fail("You cannot respond now");
  }
  if (command.kind === "pass") {
    return ok(recordPass(state, player.id));
  }
  if (command.kind === "block") {
    const allowed = allowedBlockClaims(state.phase.action);
    if (!allowed.includes(command.claim)) {
      return fail("That claim cannot block this action");
    }
    const block: Block = { blockerId: player.id, claim: command.claim };
    const next = appendLog(state, {
      kind: "block",
      blockerId: player.id,
      claim: command.claim,
    });
    return ok(openBlockChallengeWindow(next, state.phase.action, block));
  }
  return fail("Pass or block");
}

function applyBlockChallengeWindow(
  state: GameState,
  player: Player,
  command: GameCommand,
): ApplyResult {
  if (state.phase.kind !== "awaitingBlockChallenge") {
    return fail("No block challenge window");
  }
  if (!pendingHas(state.phase.pendingPlayerIds, player.id)) {
    return fail("You cannot respond now");
  }
  if (command.kind === "pass") {
    return ok(recordPass(state, player.id));
  }
  if (command.kind === "challenge") {
    const { action, block } = state.phase;
    const next = appendLog(state, {
      kind: "challenge",
      challengerId: player.id,
      challengedId: block.blockerId,
    });
    return ok(
      openProof(next, {
        challengedId: block.blockerId,
        challengerId: player.id,
        claim: block.claim,
        subject: { kind: "block", action, block },
      }),
    );
  }
  return fail("Pass or challenge");
}

function applyProof(state: GameState, player: Player, command: GameCommand): ApplyResult {
  if (state.phase.kind !== "awaitingProof" || state.phase.challengedId !== player.id) {
    return fail("You cannot prove now");
  }
  if (command.kind === "concede") {
    return ok(resolveFailedProof(state));
  }
  if (command.kind !== "prove") {
    return fail("Prove or concede");
  }
  if (!state.phase.matchingCardIds.includes(command.cardId)) {
    return fail("That card does not match the claim");
  }
  return ok(resolveSuccessfulProof(state, command.cardId));
}

function applyLoseInfluence(state: GameState, player: Player, command: GameCommand): ApplyResult {
  if (state.phase.kind !== "awaitingLoseInfluence" || state.phase.playerId !== player.id) {
    return fail("You cannot lose influence now");
  }
  if (command.kind !== "loseInfluence") {
    return fail("Choose a card to reveal");
  }
  const card = player.cards.find((item) => item.id === command.cardId);
  if (!card || card.revealed) {
    return fail("Choose a face-down card");
  }
  return ok(revealInfluence(state, player.id, card.id));
}

function applyExchange(state: GameState, player: Player, command: GameCommand): ApplyResult {
  if (state.phase.kind !== "awaitingExchange" || state.phase.playerId !== player.id) {
    return fail("You cannot exchange now");
  }
  if (command.kind !== "exchangeReturn") {
    return fail("Return cards to the court");
  }
  const hidden = unrevealed(player);
  const options = [...hidden, ...state.phase.drawn];
  const keepCount = hidden.length;
  const returnCount = options.length - keepCount;
  if (command.cardIds.length !== returnCount) {
    return fail(`Return ${returnCount} cards`);
  }
  const unique = new Set(command.cardIds);
  if (unique.size !== command.cardIds.length) {
    return fail("Return distinct cards");
  }
  const optionIds = new Set(options.map((card) => card.id));
  if (command.cardIds.some((id) => !optionIds.has(id))) {
    return fail("Return only exchange cards");
  }
  const returned = options.filter((card) => unique.has(card.id)).map(copyCard);
  const kept = options.filter((card) => !unique.has(card.id)).map((card) => ({
    ...copyCard(card),
    revealed: false,
  }));
  const revealed = player.cards.filter((card) => card.revealed).map(copyCard);
  const nextPlayer: Player = {
    ...player,
    cards: [...kept, ...revealed],
  };
  let next = replacePlayer(state, nextPlayer);
  next = {
    ...next,
    court: shuffle([...next.court, ...returned], next.rng),
  };
  next = appendLog(next, { kind: "exchange", playerId: player.id });
  return ok(endTurn(next));
}

function legalTurnActions(state: GameState, player: Player): GameCommand[] {
  const opponents = state.players.filter((item) => item.alive && item.id !== player.id);
  if (player.coins >= 10) {
    return opponents.map((item) => ({ kind: "coup" as const, targetId: item.id }));
  }
  const commands: GameCommand[] = [{ kind: "income" }, { kind: "foreignAid" }, { kind: "tax" }, { kind: "exchange" }];
  if (player.coins >= 7) {
    commands.push(...opponents.map((item) => ({ kind: "coup" as const, targetId: item.id })));
  }
  if (player.coins >= 3) {
    commands.push(...opponents.map((item) => ({ kind: "assassinate" as const, targetId: item.id })));
  }
  commands.push(...opponents.map((item) => ({ kind: "steal" as const, targetId: item.id })));
  return commands;
}

function openChallengeWindow(
  state: GameState,
  action: CharacterAction,
  actorId: PlayerId,
): GameState {
  const pending = livingIds(state).filter((id) => id !== actorId);
  if (pending.length === 0) {
    return succeedCharacterAction(state, action);
  }
  return {
    ...state,
    phase: {
      kind: "awaitingChallenge",
      action,
      pendingPlayerIds: pending,
      passedPlayerIds: [],
    },
  };
}

function openBlockWindow(state: GameState, action: Extract<Action, { kind: "foreignAid" | "assassinate" | "steal" }>): GameState {
  const pending =
    action.kind === "foreignAid"
      ? livingIds(state).filter((id) => id !== state.actorId)
      : livingIds(state).filter((id) => id === action.targetId);
  if (pending.length === 0) {
    return succeedBlockableAction(state, action);
  }
  return {
    ...state,
    phase: {
      kind: "awaitingBlock",
      action,
      pendingPlayerIds: pending,
      passedPlayerIds: [],
    },
  };
}

function openBlockChallengeWindow(state: GameState, action: Action, block: Block): GameState {
  const pending = livingIds(state).filter((id) => id !== block.blockerId);
  if (pending.length === 0) {
    return resolveResume(state, { kind: "blockHolds", action });
  }
  return {
    ...state,
    phase: {
      kind: "awaitingBlockChallenge",
      action,
      block,
      pendingPlayerIds: pending,
      passedPlayerIds: [],
    },
  };
}

function openProof(
  state: GameState,
  input: {
    challengedId: PlayerId;
    challengerId: PlayerId;
    claim: Character;
    subject: ChallengeSubject;
  },
): GameState {
  const challenged = mustPlayer(state, input.challengedId);
  const matchingCardIds = unrevealed(challenged)
    .filter((card) => card.character === input.claim)
    .map((card) => card.id);
  const next: GameState = {
    ...state,
    phase: {
      kind: "awaitingProof",
      challengedId: input.challengedId,
      matchingCardIds,
      subject: input.subject,
      challengerId: input.challengerId,
    },
  };
  if (matchingCardIds.length === 0) {
    return resolveFailedProof(next);
  }
  return next;
}

function resolveSuccessfulProof(state: GameState, cardId: CardId): GameState {
  if (state.phase.kind !== "awaitingProof") {
    throw new Error("Proof phase missing");
  }
  const { challengedId, challengerId, subject } = state.phase;
  const challenged = mustPlayer(state, challengedId);
  const card = challenged.cards.find((item) => item.id === cardId);
  if (!card) {
    throw new Error("Proof card missing");
  }
  const remaining = challenged.cards.filter((item) => item.id !== cardId).map(copyCard);
  let next = replacePlayer(state, { ...challenged, cards: remaining });
  next = {
    ...next,
    court: shuffle([...next.court, { ...copyCard(card), revealed: false }], next.rng),
  };
  const drawn = next.court[0];
  if (!drawn) {
    throw new Error("Court deck empty after proof");
  }
  const replacement = { ...copyCard(drawn), revealed: false };
  const afterDraw = mustPlayer(next, challengedId);
  next = replacePlayer(next, {
    ...afterDraw,
    cards: [...afterDraw.cards, replacement],
  });
  next = { ...next, court: next.court.slice(1) };
  next = appendLog(next, { kind: "prove", playerId: challengedId, character: card.character });
  const resume = resumeAfterWonChallenge(subject);
  return beginLoseInfluence(next, challengerId, 1, resume);
}

function resolveFailedProof(state: GameState): GameState {
  if (state.phase.kind !== "awaitingProof") {
    throw new Error("Proof phase missing");
  }
  const { challengedId, subject } = state.phase;
  let next = appendLog(state, { kind: "challengeFailed", playerId: challengedId });
  if (subject.kind === "action" && subject.action.kind === "assassinate") {
    next = addCoins(next, subject.actorId, 3);
    next = appendLog(next, { kind: "refund", playerId: subject.actorId, amount: 3 });
  }
  const resume: Resume =
    subject.kind === "action"
      ? { kind: "afterFailedActionChallenge", action: subject.action }
      : { kind: "blockFails", action: subject.action };
  return beginLoseInfluence(next, challengedId, 1, resume);
}

function resumeAfterWonChallenge(
  subject: Extract<GameState["phase"], { kind: "awaitingProof" }>["subject"],
): Resume {
  if (subject.kind === "block") {
    return { kind: "blockHolds", action: subject.action };
  }
  return { kind: "succeedAction", action: subject.action };
}

function recordPass(state: GameState, playerId: PlayerId): GameState {
  const phase = state.phase;
  if (
    phase.kind !== "awaitingChallenge" &&
    phase.kind !== "awaitingBlock" &&
    phase.kind !== "awaitingBlockChallenge"
  ) {
    throw new Error("Pass outside a response window");
  }
  const pendingPlayerIds = phase.pendingPlayerIds.filter((id) => id !== playerId);
  const passedPlayerIds = [...phase.passedPlayerIds, playerId];
  const next = appendLog(
    {
      ...state,
      phase: { ...phase, pendingPlayerIds, passedPlayerIds },
    },
    { kind: "pass", playerId },
  );
  if (pendingPlayerIds.length > 0) {
    return next;
  }
  if (phase.kind === "awaitingChallenge") {
    return succeedCharacterAction(next, phase.action);
  }
  if (phase.kind === "awaitingBlock") {
    return succeedBlockableAction(next, phase.action);
  }
  return resolveResume(next, { kind: "blockHolds", action: phase.action });
}

function succeedCharacterAction(state: GameState, action: CharacterAction): GameState {
  switch (action.kind) {
    case "tax":
      return endTurn(addCoins(state, state.actorId, 3));
    case "exchange":
      return beginExchange(state, state.actorId);
    case "assassinate":
    case "steal":
      return openBlockWindow(state, action);
    default: {
      const exhaustive: never = action;
      return exhaustive;
    }
  }
}

function succeedBlockableAction(
  state: GameState,
  action: Extract<Action, { kind: "foreignAid" | "assassinate" | "steal" }>,
): GameState {
  switch (action.kind) {
    case "foreignAid":
      return endTurn(addCoins(state, state.actorId, 2));
    case "steal":
      return endTurn(applySteal(state, action.targetId));
    case "assassinate":
      return beginLoseInfluence(state, action.targetId, 1, { kind: "endTurn" });
    default: {
      const exhaustive: never = action;
      return exhaustive;
    }
  }
}

function beginExchange(state: GameState, playerId: PlayerId): GameState {
  const drawCount = Math.min(2, state.court.length);
  const drawn = state.court.slice(0, drawCount).map((card) => ({ ...copyCard(card), revealed: false }));
  return {
    ...state,
    court: state.court.slice(drawCount),
    phase: { kind: "awaitingExchange", playerId, drawn },
  };
}

function applySteal(state: GameState, targetId: PlayerId): GameState {
  const actor = mustPlayer(state, state.actorId);
  const target = mustPlayer(state, targetId);
  const amount = Math.min(2, target.coins);
  let next = replacePlayer(state, { ...target, coins: target.coins - amount });
  next = replacePlayer(next, { ...mustPlayer(next, actor.id), coins: actor.coins + amount });
  return appendLog(next, {
    kind: "steal",
    actorId: actor.id,
    targetId,
    amount,
  });
}

function beginLoseInfluence(
  state: GameState,
  playerId: PlayerId,
  remainingLosses: number,
  resume: Resume,
): GameState {
  const player = findPlayer(state, playerId);
  if (!player || !player.alive || unrevealed(player).length === 0) {
    return resolveResume(state, resume);
  }
  if (unrevealed(player).length === 1 && remainingLosses === 1) {
    const only = unrevealed(player)[0];
    if (!only) {
      return resolveResume(state, resume);
    }
    return revealInfluence(
      {
        ...state,
        phase: { kind: "awaitingLoseInfluence", playerId, remainingLosses, resume },
      },
      playerId,
      only.id,
    );
  }
  return {
    ...state,
    phase: { kind: "awaitingLoseInfluence", playerId, remainingLosses, resume },
  };
}

function revealInfluence(state: GameState, playerId: PlayerId, cardId: CardId): GameState {
  if (state.phase.kind !== "awaitingLoseInfluence") {
    throw new Error("Lose influence phase missing");
  }
  const player = mustPlayer(state, playerId);
  const cards = player.cards.map((card) =>
    card.id === cardId ? { ...card, revealed: true } : copyCard(card),
  );
  const revealed = cards.find((card) => card.id === cardId);
  if (!revealed) {
    throw new Error("Revealed card missing");
  }
  let next = replacePlayer(state, { ...player, cards });
  next = appendLog(next, {
    kind: "loseInfluence",
    playerId,
    character: revealed.character,
  });
  const updated = mustPlayer(next, playerId);
  if (unrevealed(updated).length === 0) {
    next = eliminate(next, playerId);
  }
  const remainingLosses = state.phase.remainingLosses - 1;
  const resume = state.phase.resume;
  if (remainingLosses > 0 && mustPlayer(next, playerId).alive) {
    return {
      ...next,
      phase: {
        kind: "awaitingLoseInfluence",
        playerId,
        remainingLosses,
        resume,
      },
    };
  }
  return resolveResume(next, resume);
}

function resolveResume(state: GameState, resume: Resume): GameState {
  switch (resume.kind) {
    case "endTurn":
      return endTurn(state);
    case "succeedAction":
      return succeedCharacterAction(state, resume.action);
    case "openTargetBlock":
      return openBlockWindow(state, resume.action);
    case "blockHolds":
      return endTurn(state);
    case "blockFails":
      if (
        resume.action.kind === "foreignAid" ||
        resume.action.kind === "assassinate" ||
        resume.action.kind === "steal"
      ) {
        return succeedBlockableAction(state, resume.action);
      }
      return endTurn(state);
    case "assassinateTarget": {
      const target = findPlayer(state, resume.targetId);
      if (!target || !target.alive) {
        return endTurn(state);
      }
      return beginLoseInfluence(state, resume.targetId, 1, { kind: "endTurn" });
    }
    case "afterFailedActionChallenge":
      return endTurn(state);
    default: {
      const exhaustive: never = resume;
      return exhaustive;
    }
  }
}

function endTurn(state: GameState): GameState {
  const alive = state.players.filter((player) => player.alive);
  if (alive.length === 1) {
    const winner = alive[0];
    if (!winner) {
      throw new Error("Winner missing");
    }
    return {
      ...state,
      phase: { kind: "gameOver", winnerId: winner.id },
      log: [...state.log, { kind: "winner", winnerId: winner.id }],
    };
  }
  if (alive.length === 0) {
    throw new Error("No living players");
  }
  const start = state.players.findIndex((player) => player.id === state.actorId);
  for (let step = 1; step <= state.players.length; step += 1) {
    const candidate = state.players[(start + step) % state.players.length];
    if (candidate?.alive) {
      return {
        ...state,
        actorId: candidate.id,
        phase: { kind: "awaitingAction", actorId: candidate.id },
        log: [...state.log, { kind: "turn", actorId: candidate.id }],
      };
    }
  }
  throw new Error("No next actor");
}

function eliminate(state: GameState, playerId: PlayerId): GameState {
  const player = mustPlayer(state, playerId);
  const next = replacePlayer(state, { ...player, alive: false, coins: 0 });
  return appendLog(next, { kind: "eliminated", playerId });
}

function addCoins(state: GameState, playerId: PlayerId, delta: number): GameState {
  const player = mustPlayer(state, playerId);
  const coins = player.coins + delta;
  if (coins < 0) {
    throw new Error("Coins cannot go negative");
  }
  const next = replacePlayer(state, { ...player, coins });
  return appendLog(next, { kind: "coins", playerId, coins });
}

function logAction(state: GameState, actorId: PlayerId, action: Action): GameState {
  return appendLog(state, { kind: "action", actorId, action });
}

function appendLog(state: GameState, event: LogEvent): GameState {
  return { ...state, log: [...state.log, event] };
}

function replacePlayer(state: GameState, player: Player): GameState {
  return {
    ...state,
    players: state.players.map((item) => (item.id === player.id ? player : item)),
  };
}

function findPlayer(state: GameState, playerId: PlayerId): Player | undefined {
  return state.players.find((player) => player.id === playerId);
}

function mustPlayer(state: GameState, playerId: PlayerId): Player {
  const player = findPlayer(state, playerId);
  if (!player) {
    throw new Error("Player missing");
  }
  return player;
}

function livingIds(state: GameState): PlayerId[] {
  return state.players.filter((player) => player.alive).map((player) => player.id);
}

function unrevealed(player: Player): Card[] {
  return player.cards.filter((card) => !card.revealed);
}

function pendingHas(pending: PlayerId[], playerId: PlayerId): boolean {
  return pending.includes(playerId);
}

function copyCard(card: Card): Card {
  return { id: card.id, character: card.character, revealed: card.revealed };
}

function sameCommand(left: GameCommand, right: GameCommand): boolean {
  if (left.kind !== right.kind) {
    return false;
  }
  if (left.kind === "coup" && right.kind === "coup") {
    return left.targetId === right.targetId;
  }
  if (left.kind === "assassinate" && right.kind === "assassinate") {
    return left.targetId === right.targetId;
  }
  if (left.kind === "steal" && right.kind === "steal") {
    return left.targetId === right.targetId;
  }
  return true;
}

function ok(state: GameState): ApplyResult {
  return { ok: true, state };
}

function fail(error: string): ApplyResult {
  return { ok: false, error };
}
