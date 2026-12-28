import { roleCounts } from "./cards.js";
import { hasLegalMove } from "./legalMoves.js";
import { collectAllCards, livingPlayers, playerCoins } from "./query.js";
import {
  CARD_COUNT,
  COPIES_PER_ROLE,
  ROLES,
  type GameState,
} from "./types.js";

export type InvariantFailure = {
  readonly code:
    | "cardCount"
    | "cardMultiset"
    | "duplicateCard"
    | "negativeCoins"
    | "coinAccounting"
    | "deadlock"
    | "winner";
  readonly message: string;
};

export function checkInvariants(state: GameState): InvariantFailure | undefined {
  const cards = collectAllCards(state);
  if (cards.length !== CARD_COUNT) {
    return {
      code: "cardCount",
      message: `expected ${CARD_COUNT} cards, found ${cards.length}`,
    };
  }
  const ids = new Set(cards.map((card) => card.id));
  if (ids.size !== cards.length) {
    return { code: "duplicateCard", message: "duplicate card id in play" };
  }
  const counts = roleCounts(cards);
  for (const role of ROLES) {
    if (counts[role] !== COPIES_PER_ROLE) {
      return {
        code: "cardMultiset",
        message: `expected ${COPIES_PER_ROLE} ${role}, found ${counts[role]}`,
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
  if (playerCoins(state) + state.treasury !== state.bank) {
    return {
      code: "coinAccounting",
      message: `coins ${playerCoins(state)} + treasury ${state.treasury} != bank ${state.bank}`,
    };
  }
  if (state.phase.kind === "gameOver") {
    const living = livingPlayers(state);
    if (living.length !== 1 || living[0]?.id !== state.phase.winner) {
      return {
        code: "winner",
        message: "terminal state must have exactly one living winner",
      };
    }
    return undefined;
  }
  if (!hasLegalMove(state)) {
    return { code: "deadlock", message: `no legal move in phase ${state.phase.kind}` };
  }
  const living = livingPlayers(state);
  if (living.length <= 1) {
    return {
      code: "winner",
      message: "non-terminal state must have at least two living players",
    };
  }
  return undefined;
}

export function assertInvariants(state: GameState): void {
  const failure = checkInvariants(state);
  if (failure !== undefined) {
    throw new Error(`${failure.code}: ${failure.message}`);
  }
}
