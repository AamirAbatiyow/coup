import { parseCardId } from "./ids.js";
import { CHARACTERS, type Card, type Character } from "./types.js";

export function buildCourtDeck(): Card[] {
  const cards: Card[] = [];
  let n = 0;
  for (const character of CHARACTERS) {
    for (let copy = 0; copy < 3; copy += 1) {
      cards.push({
        id: parseCardId(`c${n}`),
        character,
        revealed: false,
      });
      n += 1;
    }
  }
  return cards;
}

export function countCharacters(cards: readonly Card[]): Record<Character, number> {
  const counts = {
    duke: 0,
    assassin: 0,
    captain: 0,
    ambassador: 0,
    contessa: 0,
  };
  for (const card of cards) {
    counts[card.character] += 1;
  }
  return counts;
}
