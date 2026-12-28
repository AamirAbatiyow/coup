export function seedRng(seed: number): number {
  return seed >>> 0 || 1;
}

export function nextRng(state: number): { state: number; value: number } {
  let t = (state + 0x6d2b79f5) >>> 0;
  t = Math.imul(t ^ (t >>> 15), t | 1);
  t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
  const value = ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  return { state: (state + 0x6d2b79f5) >>> 0, value };
}

export function shuffleInPlace<T>(items: T[], rngState: number): number {
  let state = rngState;
  for (let i = items.length - 1; i > 0; i -= 1) {
    const step = nextRng(state);
    state = step.state;
    const j = Math.floor(step.value * (i + 1));
    const current = items[i];
    const swap = items[j];
    if (current === undefined || swap === undefined) {
      continue;
    }
    items[i] = swap;
    items[j] = current;
  }
  return state;
}
