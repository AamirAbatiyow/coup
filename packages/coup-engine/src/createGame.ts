import { cardsFromRoles, roleCounts, standardDeck } from "./cards.js";
import { shuffle } from "./rng.js";
import {
  CARD_COUNT,
  COPIES_PER_ROLE,
  DEFAULT_BANK,
  ROLES,
  STARTING_INFLUENCE,
  isPlayerId,
  type Card,
  type GameSetup,
  type GameState,
  type PlayerId,
  type PlayerState,
  type Rng,
  type Role,
} from "./types.js";

export type CreateGameInput = {
  readonly playerIds: readonly string[];
  readonly rng: Rng;
  readonly startingPlayerId?: string;
  readonly bank?: number;
};

function fail(message: string): never {
  throw new Error(message);
}

function toPlayerId(value: string): PlayerId {
  if (!isPlayerId(value)) {
    fail("player id must be non-empty");
  }
  return value;
}

function assertUnique(ids: readonly string[]): void {
  if (new Set(ids).size !== ids.length) {
    fail("player ids must be unique");
  }
}

function startingCoins(playerCount: number, index: number, startIndex: number): number {
  if (playerCount === 2 && index === startIndex) {
    return 1;
  }
  return 2;
}

export function createGame(input: CreateGameInput): GameState {
  const { playerIds, rng } = input;
  if (playerIds.length < 2 || playerIds.length > 6) {
    fail("Coup requires 2 to 6 players");
  }
  assertUnique(playerIds);
  const ids = playerIds.map(toPlayerId);
  const startRaw = input.startingPlayerId ?? playerIds[0];
  if (startRaw === undefined) {
    fail("missing starting player");
  }
  const startId = toPlayerId(startRaw);
  const startIndex = ids.indexOf(startId);
  if (startIndex < 0) {
    fail("starting player is not in the game");
  }

  const bank = input.bank ?? DEFAULT_BANK;
  const deck = shuffle(standardDeck(), rng);
  const players: PlayerState[] = [];
  let cursor = 0;
  let paid = 0;
  for (let i = 0; i < ids.length; i += 1) {
    const id = ids[i];
    if (id === undefined) {
      fail("missing player id");
    }
    const influences = deck.slice(cursor, cursor + STARTING_INFLUENCE);
    cursor += STARTING_INFLUENCE;
    const coins = startingCoins(ids.length, i, startIndex);
    paid += coins;
    players.push({
      id,
      coins,
      influences,
      revealed: [],
    });
  }
  if (paid > bank) {
    fail("bank is too small for starting coins");
  }
  return {
    players,
    deck: deck.slice(cursor),
    treasury: bank - paid,
    bank,
    phase: { kind: "awaitAction", actor: startId },
    actor: startId,
    turn: 1,
  };
}

function cardsForRoles(roles: readonly Role[], used: Map<Role, number>, nextId: { n: number }): Card[] {
  const assigned: Role[] = [];
  for (const role of roles) {
    const count = used.get(role) ?? 0;
    if (count >= COPIES_PER_ROLE) {
      fail(`too many ${role} cards in setup`);
    }
    used.set(role, count + 1);
    assigned.push(role);
  }
  const built = cardsFromRoles(assigned, nextId.n);
  nextId.n = built.nextIndex;
  return built.cards;
}

export function createGameFromSetup(setup: GameSetup): GameState {
  if (setup.players.length < 2 || setup.players.length > 6) {
    fail("Coup requires 2 to 6 players");
  }
  const ids = setup.players.map((player) => player.id);
  assertUnique(ids);
  const actor = toPlayerId(setup.actor);
  if (!ids.includes(setup.actor)) {
    fail("actor is not in the game");
  }

  const used = new Map<Role, number>();
  const nextId = { n: 0 };
  const players: PlayerState[] = setup.players.map((player) => {
    if (player.coins < 0 || !Number.isInteger(player.coins)) {
      fail("coins must be a non-negative integer");
    }
    const revealed = player.revealed ?? [];
    if (player.influences.length + revealed.length !== 2) {
      fail("each player must account for exactly 2 cards");
    }
    if (player.influences.length > 2) {
      fail("a player cannot hold more than 2 live influences");
    }
    return {
      id: toPlayerId(player.id),
      coins: player.coins,
      influences: cardsForRoles(player.influences, used, nextId),
      revealed: cardsForRoles(revealed, used, nextId),
    };
  });
  const deck = cardsForRoles(setup.deck, used, nextId);
  const counts = roleCounts([
    ...players.flatMap((player) => [...player.influences, ...player.revealed]),
    ...deck,
  ]);
  for (const role of ROLES) {
    if (counts[role] !== COPIES_PER_ROLE) {
      fail(`setup must contain exactly ${COPIES_PER_ROLE} ${role} cards`);
    }
  }
  const totalCards =
    players.reduce(
      (sum, player) => sum + player.influences.length + player.revealed.length,
      0,
    ) + deck.length;
  if (totalCards !== CARD_COUNT) {
    fail("setup must account for all 15 cards");
  }
  if (setup.treasury < 0 || !Number.isInteger(setup.treasury)) {
    fail("treasury must be a non-negative integer");
  }
  const bank =
    setup.bank ??
    setup.treasury + players.reduce((sum, player) => sum + player.coins, 0);
  if (setup.treasury + players.reduce((sum, player) => sum + player.coins, 0) !== bank) {
    fail("setup coins must equal the bank");
  }
  const actorPlayer = players.find((player) => player.id === actor);
  if (actorPlayer === undefined || actorPlayer.influences.length === 0) {
    fail("actor must be a living player");
  }
  return {
    players,
    deck,
    treasury: setup.treasury,
    bank,
    phase: { kind: "awaitAction", actor },
    actor,
    turn: 1,
  };
}
