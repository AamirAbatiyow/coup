import type { GameSetup, Role } from "@coup/engine";

export const ALL_ROLES: Role[] = [
  "duke",
  "duke",
  "duke",
  "assassin",
  "assassin",
  "assassin",
  "captain",
  "captain",
  "captain",
  "ambassador",
  "ambassador",
  "ambassador",
  "contessa",
  "contessa",
  "contessa",
];

export const SEAT_IDS = ["A", "B", "C", "D", "E", "F"] as const;

export type SeatOverride = {
  coins?: number;
  influences?: Role[];
  revealed?: Role[];
};

export function remainingDeck(used: readonly Role[]): Role[] {
  const pool = [...ALL_ROLES];
  for (const role of used) {
    const index = pool.indexOf(role);
    if (index < 0) {
      throw new Error(`role ${role} overused in setup`);
    }
    pool.splice(index, 1);
  }
  return pool;
}

export function nPlayerSetup(
  count: number,
  overrides: Record<string, SeatOverride> = {},
  actor = "A",
): GameSetup {
  if (count < 2 || count > 6) {
    throw new Error("player count must be 2 to 6");
  }
  const ids = SEAT_IDS.slice(0, count);
  const pool = [...ALL_ROLES];
  const reserved = ids.map((id) => {
    const override = overrides[id] ?? {};
    const revealed = override.revealed ?? [];
    const influences = override.influences;
    if (influences) {
      for (const role of [...influences, ...revealed]) {
        const index = pool.indexOf(role);
        if (index < 0) {
          throw new Error(`role ${role} overused in setup`);
        }
        pool.splice(index, 1);
      }
    } else if (revealed.length > 0) {
      for (const role of revealed) {
        const index = pool.indexOf(role);
        if (index < 0) {
          throw new Error(`role ${role} overused in setup`);
        }
        pool.splice(index, 1);
      }
    }
    return { id, override, influences, revealed };
  });
  const players = reserved.map(({ id, override, influences, revealed }) => {
    const liveCount = 2 - revealed.length;
    const dealt = influences ?? pool.splice(0, liveCount);
    if (dealt.length !== liveCount) {
      throw new Error(`could not deal ${liveCount} influences to ${id}`);
    }
    return {
      id,
      coins: override.coins ?? (count === 2 && id === actor ? 1 : 2),
      influences: dealt,
      revealed,
    };
  });
  const coins = players.reduce((sum, player) => sum + player.coins, 0);
  return {
    actor,
    treasury: 50 - coins,
    deck: pool,
    players,
  };
}

export function threePlayer(overrides: Record<string, SeatOverride> = {}, actor = "A"): GameSetup {
  return nPlayerSetup(3, overrides, actor);
}
