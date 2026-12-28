import { applyCommand, createGame } from "../src/domain/engine.js";
import { CHARACTERS, type Card, type Character, type GameState } from "../src/domain/types.js";

export const TWO = [
  { id: "a", name: "Aamir" },
  { id: "b", name: "Bea" },
];

export const THREE = [
  { id: "a", name: "Aamir" },
  { id: "b", name: "Bea" },
  { id: "c", name: "Cam" },
];

export function newGame(seed: number, players = THREE): GameState {
  return createGame({ seed, players });
}

function takeCard(pool: Card[], character: Character): Card {
  const index = pool.findIndex((c) => c.character === character);
  if (index < 0) {
    throw new Error(`No remaining ${character} in pool`);
  }
  const [card] = pool.splice(index, 1);
  if (!card) {
    throw new Error(`No remaining ${character} in pool`);
  }
  return card;
}

/** Re-deal known hands while conserving the 15-card deck. */
export function rigHands(
  state: GameState,
  hands: Record<string, [Character, Character] | [Character]>,
  deckTopFirst: Character[] = [],
): GameState {
  const next = structuredClone(state);
  const pool: Card[] = [
    ...next.deck,
    ...next.players.flatMap((p) => [...p.influence, ...p.revealed]),
  ];
  if (next.phase.type === "AwaitingExchangeSelection") {
    pool.push(...next.phase.drawn);
  }

  for (const player of next.players) {
    const wanted = hands[player.id];
    if (!wanted) {
      throw new Error(`Missing rigged hand for ${player.id}`);
    }
    player.influence = wanted.map((character) => takeCard(pool, character));
    player.revealed = [];
    player.alive = true;
  }

  const ordered: Card[] = [];
  for (const character of deckTopFirst) {
    ordered.push(takeCard(pool, character));
  }
  // deck.pop() draws the last card, so reverse the desired top-first list.
  next.deck = [...pool, ...ordered.reverse()];
  return next;
}

function windowKey(state: GameState): string {
  if (state.phase.type === "AwaitingActionResponse") {
    return `${state.phase.type}:${state.phase.window}`;
  }
  return state.phase.type;
}

export function passCurrentWindow(state: GameState): GameState {
  let next = state;
  const start = windowKey(next);
  let guard = 0;
  while (windowKey(next) === start) {
    if (
      next.phase.type !== "AwaitingActionResponse" &&
      next.phase.type !== "AwaitingBlockResponse"
    ) {
      break;
    }
    if (guard++ > 20) {
      throw new Error("passCurrentWindow exceeded guard");
    }
    const waiting = next.phase.waitingOn[0];
    if (!waiting) {
      break;
    }
    next = applyCommand(next, waiting, { type: "Pass" });
  }
  return next;
}

export function passAll(state: GameState): GameState {
  let next = state;
  let guard = 0;
  while (
    next.phase.type === "AwaitingActionResponse" ||
    next.phase.type === "AwaitingBlockResponse"
  ) {
    if (guard++ > 20) {
      throw new Error("passAll exceeded guard");
    }
    next = passCurrentWindow(next);
  }
  return next;
}

export function allCards(state: GameState): Card[] {
  const cards = [
    ...state.deck,
    ...state.players.flatMap((p) => [...p.influence, ...p.revealed]),
  ];
  if (state.phase.type === "AwaitingExchangeSelection") {
    cards.push(...state.phase.drawn);
  }
  return cards;
}

export function countCharacter(state: GameState, character: Character): number {
  return allCards(state).filter((c) => c.character === character).length;
}

export { CHARACTERS };
