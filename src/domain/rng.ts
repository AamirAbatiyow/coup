/** Mulberry32 — deterministic 32-bit PRNG. */
export function nextRng(state: number): { value: number; state: number } {
  let t = (state + 0x6d2b79f5) | 0;
  t = Math.imul(t ^ (t >>> 15), t | 1);
  t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
  const value = ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  return { value, state: t >>> 0 };
}

export function shuffleInPlace<T>(
  items: T[],
  rngState: number,
): { items: T[]; rng: number } {
  let rng = rngState;
  for (let i = items.length - 1; i > 0; i -= 1) {
    const step = nextRng(rng);
    rng = step.state;
    const j = Math.floor(step.value * (i + 1));
    const current = items[i]!;
    items[i] = items[j]!;
    items[j] = current;
  }
  return { items, rng };
}

export function shuffle<T>(
  items: readonly T[],
  rngState: number,
): { items: T[]; rng: number } {
  return shuffleInPlace([...items], rngState);
}
