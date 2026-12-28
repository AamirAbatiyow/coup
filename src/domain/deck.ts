import { CHARACTERS, type Card, type Character } from "./types.js";
import { shuffle } from "./rng.js";

export const COPIES_PER_CHARACTER = 3;
export const DECK_SIZE = CHARACTERS.length * COPIES_PER_CHARACTER;

export function buildDeck(): Card[] {
  const cards: Card[] = [];
  for (const character of CHARACTERS) {
    for (let copy = 1; copy <= COPIES_PER_CHARACTER; copy += 1) {
      cards.push({ id: `${character}-${copy}`, character });
    }
  }
  return cards;
}

export function shuffledDeck(seed: number): { deck: Card[]; rng: number } {
  const { items, rng } = shuffle(buildDeck(), seed >>> 0);
  return { deck: items, rng };
}

export function countCharacters(cards: readonly Card[]): Record<Character, number> {
  const counts = {
    Duke: 0,
    Assassin: 0,
    Captain: 0,
    Ambassador: 0,
    Contessa: 0,
  };
  for (const card of cards) {
    counts[card.character] += 1;
  }
  return counts;
}
