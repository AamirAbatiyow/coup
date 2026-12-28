import { CHARACTERS, type GameState } from "./types.js";
import { COPIES_PER_CHARACTER, TREASURY_SIZE } from "./rules.js";

export type InvariantFailure = {
  ok: false;
  message: string;
};

export type InvariantSuccess = {
  ok: true;
};

export function checkInvariants(
  state: GameState,
): InvariantSuccess | InvariantFailure {
  const cards = [
    ...state.deck,
    ...state.players.flatMap((p) => [...p.influence, ...p.revealed]),
  ];

  if (state.phase.type === "AwaitingExchangeSelection") {
    cards.push(...state.phase.drawn);
  }

  if (cards.length !== CHARACTERS.length * COPIES_PER_CHARACTER) {
    return {
      ok: false,
      message: `Expected 15 cards, found ${cards.length}`,
    };
  }

  const ids = new Set(cards.map((c) => c.id));
  if (ids.size !== cards.length) {
    return { ok: false, message: "Duplicate card ids in play" };
  }

  for (const character of CHARACTERS) {
    const count = cards.filter((c) => c.character === character).length;
    if (count !== COPIES_PER_CHARACTER) {
      return {
        ok: false,
        message: `Expected 3 ${character} cards, found ${count}`,
      };
    }
  }

  const coinTotal =
    state.treasury + state.players.reduce((sum, p) => sum + p.coins, 0);
  if (coinTotal !== TREASURY_SIZE) {
    return {
      ok: false,
      message: `Coin conservation broken: ${coinTotal} != ${TREASURY_SIZE}`,
    };
  }

  for (const player of state.players) {
    if (player.coins < 0) {
      return { ok: false, message: `${player.name} has negative coins` };
    }
    if (player.alive && player.influence.length === 0) {
      return {
        ok: false,
        message: `${player.name} is alive with no face-down influence`,
      };
    }
    if (!player.alive && player.influence.length > 0) {
      return {
        ok: false,
        message: `${player.name} is eliminated but still holds face-down cards`,
      };
    }
    if (!player.alive && player.coins !== 0) {
      return {
        ok: false,
        message: `${player.name} is eliminated but still holds coins`,
      };
    }
    if (player.influence.length + player.revealed.length > 2) {
      // During exchange the drawn cards are held in phase, not on the player.
      if (state.phase.type !== "AwaitingExchangeSelection") {
        return {
          ok: false,
          message: `${player.name} holds more than 2 influence cards`,
        };
      }
    }
  }

  const living = state.players.filter((p) => p.alive);
  if (state.phase.type === "GameOver") {
    if (living.length !== 1 || living[0]?.id !== state.phase.winnerId) {
      return { ok: false, message: "GameOver winner does not match living players" };
    }
  } else if (living.length < 2 && state.players.length >= 2) {
    return {
      ok: false,
      message: "Game should be over when fewer than 2 players remain",
    };
  }

  return { ok: true };
}

export function assertInvariants(state: GameState): void {
  const result = checkInvariants(state);
  if (!result.ok) {
    throw new Error(result.message);
  }
}
