import type { OracleCard, OracleRng } from "./types.ts";

/**
 * Independent mulberry32-style generator matching the engine's published
 * createRng contract so shuffled traces stay comparable. The implementation
 * is written here rather than imported from the SUT.
 */
export function oracleCreateRng(seed: number): OracleRng {
  let state = seed >>> 0;
  return {
    next() {
      state += 0x6d2b79f5;
      let mixed = Math.imul(state ^ (state >>> 15), 1 | state);
      mixed ^= mixed + Math.imul(mixed ^ (mixed >>> 7), 61 | mixed);
      return ((mixed ^ (mixed >>> 14)) >>> 0) / 4294967296;
    },
  };
}

export function oracleRandomInt(rng: OracleRng, maxExclusive: number): number {
  if (maxExclusive <= 0) {
    throw new Error("oracle rng bound must be positive");
  }
  return Math.floor(rng.next() * maxExclusive);
}

export function oracleShuffle<T>(items: readonly T[], rng: OracleRng): T[] {
  const copy = items.slice();
  for (let i = copy.length - 1; i > 0; i -= 1) {
    const j = oracleRandomInt(rng, i + 1);
    const left = copy[i];
    const right = copy[j];
    if (left === undefined || right === undefined) {
      throw new Error("oracle shuffle index out of range");
    }
    copy[i] = right;
    copy[j] = left;
  }
  return copy;
}

export function oracleDraw(
  deck: readonly OracleCard[],
  count: number,
): { drawn: OracleCard[]; deck: OracleCard[] } {
  if (deck.length < count) {
    throw new Error("oracle deck underflow");
  }
  return {
    drawn: deck.slice(0, count),
    deck: deck.slice(count),
  };
}
