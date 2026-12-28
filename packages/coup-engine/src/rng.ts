import type { Card, Rng } from "./types.js";

export type StatefulRng = Rng & {
  readonly state: () => number;
};

export function createStatefulRng(seed: number): StatefulRng {
  let t = seed >>> 0;
  return {
    state() {
      return t;
    },
    next() {
      t += 0x6d2b79f5;
      let r = Math.imul(t ^ (t >>> 15), 1 | t);
      r ^= r + Math.imul(r ^ (r >>> 7), 61 | r);
      return ((r ^ (r >>> 14)) >>> 0) / 4294967296;
    },
  };
}

export function createRng(seed: number): Rng {
  return createStatefulRng(seed);
}

export function randomInt(rng: Rng, maxExclusive: number): number {
  if (maxExclusive <= 0) {
    throw new Error("maxExclusive must be positive");
  }
  return Math.floor(rng.next() * maxExclusive);
}

export function shuffle<T>(items: readonly T[], rng: Rng): T[] {
  const next = items.slice();
  for (let i = next.length - 1; i > 0; i -= 1) {
    const j = randomInt(rng, i + 1);
    const left = next[i];
    const right = next[j];
    if (left === undefined || right === undefined) {
      throw new Error("shuffle index out of range");
    }
    next[i] = right;
    next[j] = left;
  }
  return next;
}

export function drawCards(
  deck: readonly Card[],
  count: number,
): { drawn: Card[]; deck: Card[] } {
  if (deck.length < count) {
    throw new Error("deck underflow");
  }
  return {
    drawn: deck.slice(0, count),
    deck: deck.slice(count),
  };
}
