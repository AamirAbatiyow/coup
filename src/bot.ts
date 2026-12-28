import {
  createRng,
  legalMovesForPlayer,
  type Command,
  type GameState,
  type PlayerId,
  type Role,
} from "@coup/engine";

const ROLE_VALUE: Record<Role, number> = {
  duke: 5,
  contessa: 4,
  captain: 3,
  assassin: 3,
  ambassador: 2,
};

function holds(state: GameState, playerId: PlayerId, role: Role): boolean {
  const player = state.players.find((entry) => entry.id === playerId);
  return player?.influences.some((card) => card.role === role) ?? false;
}

function revealedCount(state: GameState, role: Role): number {
  return state.players.reduce(
    (sum, player) => sum + player.revealed.filter((card) => card.role === role).length,
    0,
  );
}

function unknownCopies(state: GameState, botId: PlayerId, role: Role): number {
  const bot = state.players.find((entry) => entry.id === botId);
  const held = bot?.influences.filter((card) => card.role === role).length ?? 0;
  return 3 - revealedCount(state, role) - held;
}

function scoreAction(state: GameState, botId: PlayerId, command: Command): number {
  const bot = state.players.find((entry) => entry.id === botId);
  switch (command.kind) {
    case "coup": {
      const target = state.players.find((entry) => entry.id === command.target);
      return 50 + (2 - (target?.influences.length ?? 0)) * 20 + (target?.coins ?? 0);
    }
    case "assassinate": {
      const target = state.players.find((entry) => entry.id === command.target);
      const honest = holds(state, botId, "assassin") ? 18 : 4;
      return honest + (2 - (target?.influences.length ?? 0)) * 12;
    }
    case "tax":
      return holds(state, botId, "duke") ? 28 : 12;
    case "steal": {
      const target = state.players.find((entry) => entry.id === command.target);
      const honest = holds(state, botId, "captain") ? 16 : 6;
      return honest + Math.min(2, target?.coins ?? 0) * 4;
    }
    case "exchange":
      return holds(state, botId, "ambassador") ? 14 : 5;
    case "foreignAid":
      return 11;
    case "income":
      return (bot?.coins ?? 0) < 3 ? 10 : 7;
    default:
      return 0;
  }
}

function claimForChallenge(state: GameState): Role | null {
  const phase = state.phase;
  if (phase.kind === "awaitActionChallenge" || phase.kind === "awaitBlockChallenge") {
    return phase.claimedRole;
  }
  return null;
}

function chooseChallengeOrPass(
  state: GameState,
  botId: PlayerId,
  legal: Command[],
  next: () => number,
): Command {
  const challenge = legal.find((command) => command.kind === "challenge");
  const pass = legal.find((command) => command.kind === "pass") ?? legal[0];
  if (!challenge || !pass) {
    return legal[0] ?? { kind: "pass" };
  }
  const claim = claimForChallenge(state);
  if (claim && unknownCopies(state, botId, claim) <= 0) {
    return challenge;
  }
  const bot = state.players.find((entry) => entry.id === botId);
  const phase = state.phase;
  if (
    phase.kind === "awaitActionChallenge" &&
    phase.action.kind === "assassinate" &&
    phase.action.target === botId &&
    (bot?.influences.length ?? 0) === 1
  ) {
    return next() < 0.55 ? challenge : pass;
  }
  if (claim && revealedCount(state, claim) >= 2 && next() < 0.4) {
    return challenge;
  }
  if (claim && unknownCopies(state, botId, claim) === 1 && next() < 0.35) {
    return challenge;
  }
  return next() < 0.12 ? challenge : pass;
}

function chooseBlock(
  state: GameState,
  botId: PlayerId,
  legal: Command[],
  next: () => number,
): Command {
  const blocks = legal.filter((command) => command.kind === "block");
  const pass = legal.find((command) => command.kind === "pass") ?? legal[0];
  const honest = blocks.find(
    (command) => command.kind === "block" && holds(state, botId, command.role),
  );
  if (honest) {
    return honest;
  }
  const bot = state.players.find((entry) => entry.id === botId);
  const phase = state.phase;
  const desperate =
    phase.kind === "awaitBlock" &&
    phase.action.kind === "assassinate" &&
    (bot?.influences.length ?? 0) === 1;
  if (blocks.length > 0 && (desperate || next() < 0.18)) {
    const index = Math.floor(next() * blocks.length);
    return blocks[index] ?? blocks[0] ?? pass ?? { kind: "pass" };
  }
  return pass ?? { kind: "pass" };
}

function chooseReveal(state: GameState, botId: PlayerId, legal: Command[]): Command {
  const bot = state.players.find((entry) => entry.id === botId);
  const reveals = legal.filter((command) => command.kind === "reveal");
  const ranked = [...reveals].sort((left, right) => {
    if (left.kind !== "reveal" || right.kind !== "reveal") {
      return 0;
    }
    const leftRole = bot?.influences[left.influenceIndex]?.role ?? "ambassador";
    const rightRole = bot?.influences[right.influenceIndex]?.role ?? "ambassador";
    return ROLE_VALUE[leftRole] - ROLE_VALUE[rightRole];
  });
  return ranked[0] ?? legal[0] ?? { kind: "income" };
}

function chooseReturn(state: GameState, botId: PlayerId, legal: Command[]): Command {
  const bot = state.players.find((entry) => entry.id === botId);
  const drawn = state.phase.kind === "awaitExchange" ? state.phase.drawn : [];
  const pool = [...(bot?.influences ?? []), ...drawn];
  const returns = legal.filter((command) => command.kind === "returnCards");
  let best = returns[0] ?? legal[0] ?? { kind: "income" };
  let bestScore = -1;
  for (const command of returns) {
    if (command.kind !== "returnCards") {
      continue;
    }
    const returned = new Set(command.cardIds);
    const kept = pool.filter((card) => !returned.has(card.id));
    const score = kept.reduce((sum, card) => sum + ROLE_VALUE[card.role], 0);
    if (score > bestScore) {
      bestScore = score;
      best = command;
    }
  }
  return best;
}

export function chooseBotCommand(
  state: GameState,
  botId: PlayerId,
  seed: number,
): Command | null {
  const legal = legalMovesForPlayer(state, botId);
  if (legal.length === 0) {
    return null;
  }
  const rng = createRng(seed);
  const next = () => rng.next();
  const phase = state.phase;
  switch (phase.kind) {
    case "awaitAction": {
      const ranked = [...legal].sort(
        (left, right) => scoreAction(state, botId, right) - scoreAction(state, botId, left),
      );
      const top = ranked[0];
      const second = ranked[1];
      if (!top) {
        return null;
      }
      return second && next() < 0.15 ? second : top;
    }
    case "awaitActionChallenge":
    case "awaitBlockChallenge":
      return chooseChallengeOrPass(state, botId, legal, next);
    case "awaitBlock":
      return chooseBlock(state, botId, legal, next);
    case "awaitProve": {
      const prove = legal.find((command) => command.kind === "prove");
      return prove ?? legal.find((command) => command.kind === "concede") ?? legal[0] ?? null;
    }
    case "awaitLoseInfluence":
      return chooseReveal(state, botId, legal);
    case "awaitExchange":
      return chooseReturn(state, botId, legal);
    case "gameOver":
      return null;
  }
}

export function timeoutCommand(state: GameState, playerId: PlayerId): Command | null {
  const legal = legalMovesForPlayer(state, playerId);
  if (legal.length === 0) {
    return null;
  }
  if (state.phase.kind === "awaitAction") {
    const coup = legal.find((command) => command.kind === "coup");
    const actor = state.players.find((entry) => entry.id === playerId);
    // Income is a no-op once the treasury is empty. Coup when legal so a
    // 6-player AFK table cannot sit forever at 9/9/8/8/8/8 coins.
    if (coup && actor && (actor.coins >= 10 || state.treasury === 0)) {
      return coup;
    }
  }
  return (
    legal.find((command) => command.kind === "pass") ??
    legal.find((command) => command.kind === "prove") ??
    legal.find((command) => command.kind === "concede") ??
    legal.find((command) => command.kind === "reveal") ??
    legal.find((command) => command.kind === "returnCards") ??
    legal.find((command) => command.kind === "income") ??
    legal.find((command) => command.kind === "coup") ??
    legal[0] ??
    null
  );
}
