import { oracleShuffle } from "./rng.ts";
import {
  ORACLE_CARD_COUNT,
  ORACLE_COPIES_PER_ROLE,
  ORACLE_DEFAULT_BANK,
  ORACLE_ROLES,
  ORACLE_STARTING_INFLUENCE,
  type OracleCard,
  type OraclePlayer,
  type OracleRng,
  type OracleRole,
  type OracleSetup,
  type OracleState,
} from "./types.ts";

function fail(message: string): never {
  throw new Error(`oracle setup: ${message}`);
}

function standardDeck(): OracleCard[] {
  const cards: OracleCard[] = [];
  let n = 0;
  for (const role of ORACLE_ROLES) {
    for (let copy = 0; copy < ORACLE_COPIES_PER_ROLE; copy += 1) {
      cards.push({ id: `card-${n}`, role });
      n += 1;
    }
  }
  if (cards.length !== ORACLE_CARD_COUNT) {
    fail("standard deck size mismatch");
  }
  return cards;
}

function startingCoins(playerCount: number, index: number, startIndex: number): number {
  if (playerCount === 2 && index === startIndex) {
    return 1;
  }
  return 2;
}

export function oracleCreateGame(input: {
  readonly playerIds: readonly string[];
  readonly rng: OracleRng;
  readonly startingPlayerId?: string;
  readonly bank?: number;
}): OracleState {
  const { playerIds, rng } = input;
  if (playerIds.length < 2 || playerIds.length > 6) {
    fail("Coup requires 2 to 6 players");
  }
  if (new Set(playerIds).size !== playerIds.length) {
    fail("player ids must be unique");
  }
  if (playerIds.some((id) => id.length === 0)) {
    fail("player id must be non-empty");
  }
  const startId = input.startingPlayerId ?? playerIds[0];
  if (startId === undefined) {
    fail("missing starting player");
  }
  const startIndex = playerIds.indexOf(startId);
  if (startIndex < 0) {
    fail("starting player is not in the game");
  }
  const bank = input.bank ?? ORACLE_DEFAULT_BANK;
  const deck = oracleShuffle(standardDeck(), rng);
  const players: OraclePlayer[] = [];
  let cursor = 0;
  let paid = 0;
  for (let i = 0; i < playerIds.length; i += 1) {
    const id = playerIds[i];
    if (id === undefined) {
      fail("missing player id");
    }
    const influences = deck.slice(cursor, cursor + ORACLE_STARTING_INFLUENCE);
    cursor += ORACLE_STARTING_INFLUENCE;
    const coins = startingCoins(playerIds.length, i, startIndex);
    paid += coins;
    players.push({ id, coins, influences, revealed: [] });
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

function cardsFromRoles(
  roles: readonly OracleRole[],
  used: Map<OracleRole, number>,
  nextId: { n: number },
): OracleCard[] {
  const cards: OracleCard[] = [];
  for (const role of roles) {
    const count = used.get(role) ?? 0;
    if (count >= ORACLE_COPIES_PER_ROLE) {
      fail(`too many ${role} cards in setup`);
    }
    used.set(role, count + 1);
    cards.push({ id: `card-${nextId.n}`, role });
    nextId.n += 1;
  }
  return cards;
}

export function oracleCreateFromSetup(setup: OracleSetup): OracleState {
  if (setup.players.length < 2 || setup.players.length > 6) {
    fail("Coup requires 2 to 6 players");
  }
  const ids = setup.players.map((player) => player.id);
  if (new Set(ids).size !== ids.length) {
    fail("player ids must be unique");
  }
  if (!ids.includes(setup.actor)) {
    fail("actor is not in the game");
  }
  const used = new Map<OracleRole, number>();
  const nextId = { n: 0 };
  const players: OraclePlayer[] = setup.players.map((player) => {
    if (player.coins < 0 || !Number.isInteger(player.coins)) {
      fail("coins must be a non-negative integer");
    }
    const revealed = player.revealed ?? [];
    if (player.influences.length + revealed.length !== 2) {
      fail("each player must account for exactly 2 cards");
    }
    return {
      id: player.id,
      coins: player.coins,
      influences: cardsFromRoles(player.influences, used, nextId),
      revealed: cardsFromRoles(revealed, used, nextId),
    };
  });
  const deck = cardsFromRoles(setup.deck, used, nextId);
  const all = [
    ...players.flatMap((player) => [...player.influences, ...player.revealed]),
    ...deck,
  ];
  if (all.length !== ORACLE_CARD_COUNT) {
    fail("setup must account for all 15 cards");
  }
  for (const role of ORACLE_ROLES) {
    const count = all.filter((card) => card.role === role).length;
    if (count !== ORACLE_COPIES_PER_ROLE) {
      fail(`setup must contain exactly ${ORACLE_COPIES_PER_ROLE} ${role} cards`);
    }
  }
  if (setup.treasury < 0 || !Number.isInteger(setup.treasury)) {
    fail("treasury must be a non-negative integer");
  }
  const coinSum = players.reduce((sum, player) => sum + player.coins, 0);
  const bank = setup.bank ?? setup.treasury + coinSum;
  if (setup.treasury + coinSum !== bank) {
    fail("setup coins must equal the bank");
  }
  const actorPlayer = players.find((player) => player.id === setup.actor);
  if (actorPlayer === undefined || actorPlayer.influences.length === 0) {
    fail("actor must be a living player");
  }
  return {
    players,
    deck,
    treasury: setup.treasury,
    bank,
    phase: { kind: "awaitAction", actor: setup.actor },
    actor: setup.actor,
    turn: 1,
  };
}
