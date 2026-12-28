import { nextFloat, nextInt, seedRng } from "./rng.js";
import { choiceToCommand, legalChoices } from "./legal.js";
import { actionClaim, getPlayer } from "./rules.js";
import type {
  Character,
  Command,
  GameState,
  LegalChoice,
  RngState,
} from "./types.js";

function revealedCount(state: GameState, character: Character): number {
  return state.players.reduce(
    (sum, p) => sum + p.revealed.filter((c) => c.character === character).length,
    0,
  );
}

function holds(
  state: GameState,
  playerId: string,
  character: Character,
): boolean {
  return getPlayer(state, playerId).influence.some(
    (c) => c.character === character,
  );
}

function unknownCopies(
  state: GameState,
  botId: string,
  claim: Character,
): number {
  const seen = revealedCount(state, claim);
  const botHolds = getPlayer(state, botId).influence.filter(
    (c) => c.character === claim,
  ).length;
  return 3 - seen - botHolds;
}

function scoreAction(
  state: GameState,
  botId: string,
  choice: LegalChoice,
): number {
  if (choice.type !== "DeclareAction") {
    return 0;
  }
  const bot = getPlayer(state, botId);
  const action = choice.action;
  switch (action.type) {
    case "Coup": {
      const target = getPlayer(state, action.targetId);
      return 50 + (2 - target.influence.length) * 20 + target.coins;
    }
    case "Assassinate": {
      const target = getPlayer(state, action.targetId);
      const honest = holds(state, botId, "Assassin") ? 18 : 4;
      return honest + (2 - target.influence.length) * 12;
    }
    case "Tax":
      return holds(state, botId, "Duke") ? 28 : 12;
    case "Steal": {
      const target = getPlayer(state, action.targetId);
      const honest = holds(state, botId, "Captain") ? 16 : 6;
      return honest + Math.min(2, target.coins) * 4;
    }
    case "Exchange":
      return holds(state, botId, "Ambassador") ? 14 : 5;
    case "ForeignAid":
      return 11;
    case "Income":
      return bot.coins < 3 ? 10 : 7;
    default:
      return 0;
  }
}

function chooseChallengeOrPass(
  state: GameState,
  botId: string,
  choices: LegalChoice[],
  rng: RngState,
): LegalChoice {
  const challenge = choices.find((c) => c.type === "Challenge");
  const pass = choices.find((c) => c.type === "Pass") ?? choices[0]!;
  if (!challenge) {
    return pass;
  }

  const phase = state.phase;
  let claim: Character | null = null;
  if (phase.type === "AwaitingActionResponse") {
    claim = actionClaim(phase.action);
  } else if (phase.type === "AwaitingBlockResponse") {
    claim = phase.claim;
  }

  if (claim && unknownCopies(state, botId, claim) <= 0) {
    return challenge;
  }

  const bot = getPlayer(state, botId);
  if (
    phase.type === "AwaitingActionResponse" &&
    phase.action.type === "Assassinate" &&
    phase.action.targetId === botId &&
    bot.influence.length === 1
  ) {
    return nextFloat(rng) < 0.55 ? challenge : pass;
  }

  if (claim && revealedCount(state, claim) >= 2 && nextFloat(rng) < 0.4) {
    return challenge;
  }

  if (claim && unknownCopies(state, botId, claim) === 1 && nextFloat(rng) < 0.35) {
    return challenge;
  }

  return nextFloat(rng) < 0.12 ? challenge : pass;
}

function chooseBlock(
  state: GameState,
  botId: string,
  choices: LegalChoice[],
  rng: RngState,
): LegalChoice {
  const blocks = choices.filter((c) => c.type === "Block");
  const pass = choices.find((c) => c.type === "Pass") ?? choices[0]!;
  const honest = blocks.find(
    (c) => c.type === "Block" && holds(state, botId, c.claim),
  );
  if (honest) {
    return honest;
  }
  const bot = getPlayer(state, botId);
  const desperate =
    state.phase.type === "AwaitingActionResponse" &&
    state.phase.action.type === "Assassinate" &&
    bot.influence.length === 1;
  if (blocks.length > 0 && (desperate || nextFloat(rng) < 0.18)) {
    return blocks[nextInt(rng, blocks.length)]!;
  }
  return pass;
}

function chooseInfluence(choices: LegalChoice[]): LegalChoice {
  const ranked = [...choices].sort((a, b) => {
    if (a.type !== "LoseInfluence" || b.type !== "LoseInfluence") {
      return 0;
    }
    const score = (character: Character) => {
      if (character === "Ambassador") return 1;
      if (character === "Assassin") return 2;
      if (character === "Captain") return 3;
      if (character === "Duke") return 4;
      return 5;
    };
    return score(a.character) - score(b.character);
  });
  return ranked[0] ?? choices[0]!;
}

function chooseExchange(
  choices: LegalChoice[],
  state: GameState,
  botId: string,
): LegalChoice {
  const bot = getPlayer(state, botId);
  const phase = state.phase;
  if (phase.type !== "AwaitingExchangeSelection") {
    return choices[0]!;
  }
  const pool = [...bot.influence, ...phase.drawn];
  const value = (character: Character) => {
    if (character === "Duke") return 5;
    if (character === "Contessa") return 4;
    if (character === "Captain") return 3;
    if (character === "Assassin") return 3;
    return 2;
  };
  let best = choices[0]!;
  let bestScore = -1;
  for (const choice of choices) {
    if (choice.type !== "Exchange") continue;
    const score = choice.keepIndices.reduce(
      (sum, i) => sum + value(pool[i]!.character),
      0,
    );
    if (score > bestScore) {
      bestScore = score;
      best = choice;
    }
  }
  return best;
}

export function chooseBotCommand(
  state: GameState,
  botId: string,
  rngSeed: number,
): Command | null {
  const choices = legalChoices(state, botId);
  if (choices.length === 0) {
    return null;
  }
  const rng = seedRng(rngSeed);
  const phase = state.phase;

  let picked: LegalChoice = choices[0]!;
  switch (phase.type) {
    case "AwaitingAction": {
      const ranked = [...choices].sort(
        (a, b) => scoreAction(state, botId, b) - scoreAction(state, botId, a),
      );
      const top = ranked[0]!;
      const second = ranked[1];
      picked = second && nextFloat(rng) < 0.15 ? second : top;
      break;
    }
    case "AwaitingActionResponse":
      picked =
        phase.window === "challenge"
          ? chooseChallengeOrPass(state, botId, choices, rng)
          : chooseBlock(state, botId, choices, rng);
      break;
    case "AwaitingBlockResponse":
      picked = chooseChallengeOrPass(state, botId, choices, rng);
      break;
    case "AwaitingInfluenceLoss":
      picked = chooseInfluence(choices);
      break;
    case "AwaitingExchangeSelection":
      picked = chooseExchange(choices, state, botId);
      break;
    case "GameOver":
      return null;
    default: {
      const _exhaustive: never = phase;
      return _exhaustive;
    }
  }

  return choiceToCommand(picked);
}
