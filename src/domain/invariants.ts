import { DECK_SIZE, countCharacters } from "./deck.js";
import { hiddenInfluences, isEliminated } from "./helpers.js";
import type { ActiveState, Card, GameState } from "./types.js";
import { CHARACTERS } from "./types.js";

export function allCards(state: ActiveState): Card[] {
  const held = state.players.flatMap((player) =>
    player.influences.map((influence) => influence.card),
  );
  const drawn =
    state.phase.type === "awaiting_exchange" ? [...state.phase.drawn] : [];
  return [...held, ...drawn, ...state.deck];
}

export function checkInvariants(state: GameState): string[] {
  const errors: string[] = [];
  if (state.status === "lobby") {
    if (state.players.length > 6) {
      errors.push("lobby has more than 6 players");
    }
    return errors;
  }

  if (state.players.length < 2 || state.players.length > 6) {
    errors.push(`player count ${state.players.length} out of range`);
  }

  const cards = allCards(state);
  if (cards.length !== DECK_SIZE) {
    errors.push(`expected ${DECK_SIZE} cards, found ${cards.length}`);
  }
  const ids = new Set(cards.map((card) => card.id));
  if (ids.size !== cards.length) {
    errors.push("duplicate card ids in play");
  }
  const counts = countCharacters(cards);
  for (const character of CHARACTERS) {
    if (counts[character] !== 3) {
      errors.push(`${character} count is ${counts[character]}`);
    }
  }

  for (const player of state.players) {
    if (player.coins < 0) {
      errors.push(`${player.name} has negative coins`);
    }
    if (player.influences.length !== 2) {
      errors.push(`${player.name} does not have 2 influence slots`);
    }
    if (isEliminated(player) && player.coins !== 0) {
      errors.push(`${player.name} is eliminated but still holds coins`);
    }
    if (!isEliminated(player) && hiddenInfluences(player).length === 0) {
      errors.push(`${player.name} has no hidden cards but is not eliminated`);
    }
  }

  const living = state.players.filter((player) => !isEliminated(player));
  if (state.status === "playing" && living.length < 2) {
    errors.push("playing state has fewer than 2 living players");
  }
  if (state.status === "finished") {
    if (state.phase.type !== "game_over") {
      errors.push("finished state is not in game_over phase");
    } else if (living.length !== 1 || living[0]?.id !== state.phase.winnerId) {
      errors.push("winner does not match the sole living player");
    }
  }

  const phase = state.phase;
  if (phase.type === "awaiting_action") {
    const actor = state.players.find((player) => player.id === phase.actorId);
    if (!actor || isEliminated(actor)) {
      errors.push("awaiting_action actor is missing or eliminated");
    }
  }

  return errors;
}
