import {
  CARD_COUNT,
  COPIES_PER_ROLE,
  ROLES,
  isCardId,
  type Card,
  type CardId,
  type Role,
} from "./types.js";

export function standardDeck(): Card[] {
  const cards: Card[] = [];
  let n = 0;
  for (const role of ROLES) {
    for (let copy = 0; copy < COPIES_PER_ROLE; copy += 1) {
      const id = `card-${n}`;
      if (!isCardId(id)) {
        throw new Error("invalid card id");
      }
      cards.push({ id, role });
      n += 1;
    }
  }
  if (cards.length !== CARD_COUNT) {
    throw new Error("standard deck size mismatch");
  }
  return cards;
}

export function cardsFromRoles(roles: readonly Role[], startIndex: number): {
  cards: Card[];
  nextIndex: number;
} {
  const cards: Card[] = [];
  let n = startIndex;
  for (const role of roles) {
    const id = `card-${n}`;
    if (!isCardId(id)) {
      throw new Error("invalid card id");
    }
    cards.push({ id, role });
    n += 1;
  }
  return { cards, nextIndex: n };
}

export function roleCounts(cards: readonly Card[]): Record<Role, number> {
  const counts: Record<Role, number> = {
    duke: 0,
    assassin: 0,
    captain: 0,
    ambassador: 0,
    contessa: 0,
  };
  for (const card of cards) {
    counts[card.role] += 1;
  }
  return counts;
}

export function allCardsInState(parts: {
  influences: readonly Card[];
  revealed: readonly Card[];
  deck: readonly Card[];
  pending: readonly Card[];
}): Card[] {
  return [
    ...parts.influences,
    ...parts.revealed,
    ...parts.deck,
    ...parts.pending,
  ];
}

export function cardIds(cards: readonly Card[]): CardId[] {
  return cards.map((card) => card.id);
}
