import * as fc from "fast-check";
import { assertEveryStep, fail } from "./assertions.ts";
import type { EngineSut, SutCommand, SutState } from "./engine-sut.ts";
import { oracleApply } from "./oracle/apply.ts";
import { oracleCreateFromSetup, oracleCreateGame } from "./oracle/create.ts";
import { oracleLegalMoves } from "./oracle/observe.ts";
import { oracleCreateRng } from "./oracle/rng.ts";
import {
  ORACLE_ROLES,
  type OracleCommand,
  type OracleRng,
  type OracleRole,
  type OracleSetup,
  type OracleState,
} from "./oracle/types.ts";

export type EngineModel = {
  state: OracleState;
  rng: OracleRng;
  steps: number;
};

export type EngineReal = {
  engine: EngineSut;
  state: SutState;
  rng: { next(): number };
  steps: number;
};

const RAW_KINDS = [
  "income",
  "foreignAid",
  "tax",
  "exchange",
  "coup",
  "assassinate",
  "steal",
  "challenge",
  "pass",
  "block",
  "prove",
  "concede",
  "reveal",
  "returnCards",
] as const;

export type RawIntent = {
  readonly preferLegal: boolean;
  readonly selector: number;
  readonly playerSlot: number;
  readonly kind: (typeof RAW_KINDS)[number];
  readonly targetSlot: number;
  readonly role: OracleRole;
  readonly influenceIndex: number;
  readonly cardA: number;
  readonly cardB: number;
};

export const rawIntentArb: fc.Arbitrary<RawIntent> = fc.record({
  preferLegal: fc.oneof(fc.constant(true), fc.constant(true), fc.boolean()),
  selector: fc.nat({ max: 10_000 }),
  playerSlot: fc.nat({ max: 7 }),
  kind: fc.constantFrom(...RAW_KINDS),
  targetSlot: fc.nat({ max: 7 }),
  role: fc.constantFrom(...ORACLE_ROLES),
  influenceIndex: fc.nat({ max: 4 }),
  cardA: fc.nat({ max: 20 }),
  cardB: fc.nat({ max: 20 }),
});

/** Wire schema caps influenceIndex at 3, so server traces stay schema-valid. */
export const serverIntentArb: fc.Arbitrary<RawIntent> = fc.record({
  preferLegal: fc.oneof(fc.constant(true), fc.constant(true), fc.boolean()),
  selector: fc.nat({ max: 10_000 }),
  playerSlot: fc.nat({ max: 7 }),
  kind: fc.constantFrom(...RAW_KINDS),
  targetSlot: fc.nat({ max: 7 }),
  role: fc.constantFrom(...ORACLE_ROLES),
  influenceIndex: fc.nat({ max: 3 }),
  cardA: fc.nat({ max: 20 }),
  cardB: fc.nat({ max: 20 }),
});

function playerIdAt(state: OracleState, slot: number): string {
  const player = state.players[slot % state.players.length];
  if (player === undefined) {
    fail("oracle has no players");
  }
  return player.id;
}

function resolveIntent(model: EngineModel, intent: RawIntent): {
  playerId: string;
  command: OracleCommand;
} {
  const legal = oracleLegalMoves(model.state);
  if (intent.preferLegal && legal.length > 0 && model.state.phase.kind !== "gameOver") {
    const move = legal[intent.selector % legal.length];
    if (move === undefined) {
      fail("missing legal oracle move");
    }
    return { playerId: move.playerId, command: move.command };
  }

  const playerId =
    model.state.phase.kind === "gameOver"
      ? playerIdAt(model.state, intent.playerSlot)
      : intent.preferLegal
        ? playerIdAt(model.state, intent.playerSlot)
        : playerIdAt(model.state, intent.playerSlot);
  const target = playerIdAt(model.state, intent.targetSlot);
  switch (intent.kind) {
    case "coup":
    case "assassinate":
    case "steal":
      return { playerId, command: { kind: intent.kind, target } };
    case "block":
      return { playerId, command: { kind: "block", role: intent.role } };
    case "prove":
    case "reveal":
      return {
        playerId,
        command: { kind: intent.kind, influenceIndex: intent.influenceIndex },
      };
    case "returnCards": {
      const ids = [
        `card-${intent.cardA % 15}`,
        `card-${intent.cardB % 15}`,
      ] as const;
      return { playerId, command: { kind: "returnCards", cardIds: [ids[0], ids[1]] } };
    }
    default:
      return { playerId, command: { kind: intent.kind } };
  }
}

function asSutCommand(command: OracleCommand): SutCommand {
  return command as unknown as SutCommand;
}

export class EngineStepCommand implements fc.Command<EngineModel, EngineReal> {
  private label = "engine-step";

  constructor(readonly intent: RawIntent) {}

  check(): boolean {
    return true;
  }

  run(model: EngineModel, real: EngineReal): void {
    const resolved = resolveIntent(model, this.intent);
    this.label = `${resolved.playerId}:${JSON.stringify(resolved.command)}`;
    const beforeReal = real.state;
    const beforeOracle = model.state;
    const oracleResult = oracleApply(
      model.state,
      resolved.playerId,
      resolved.command,
      model.rng,
    );
    const realResult = real.engine.apply(
      real.state,
      resolved.playerId,
      asSutCommand(resolved.command),
      real.rng,
    );

    if (oracleResult.ok !== realResult.ok) {
      fail(
        `${this.label}: oracle ok=${oracleResult.ok} engine ok=${realResult.ok} engine=${JSON.stringify(realResult)} oracle=${JSON.stringify(oracleResult)}`,
      );
    }
    if (!oracleResult.ok && !realResult.ok) {
      if (oracleResult.code !== realResult.error.code) {
        fail(
          `${this.label}: reject code oracle=${oracleResult.code} engine=${realResult.error.code}`,
        );
      }
      assertEveryStep(real.engine, real.state, model.state, `reject ${this.label}`, {
        real: beforeReal,
        oracle: beforeOracle,
      });
      model.steps += 1;
      real.steps += 1;
      return;
    }
    if (!oracleResult.ok || !realResult.ok) {
      fail(`${this.label}: unreachable apply mismatch`);
    }
    model.state = oracleResult.state;
    real.state = realResult.state;
    model.steps += 1;
    real.steps += 1;
    assertEveryStep(real.engine, real.state, model.state, `step ${model.steps} ${this.label}`, {
      real: beforeReal,
      oracle: beforeOracle,
    });
  }

  toString(): string {
    return this.label;
  }
}

export function engineCommands(): fc.Arbitrary<fc.Command<EngineModel, EngineReal>>[] {
  return [rawIntentArb.map((intent) => new EngineStepCommand(intent))];
}

export function freshEngineSetup(
  engine: EngineSut,
  playerCount: number,
  seed: number,
): { model: EngineModel; real: EngineReal } {
  const playerIds = Array.from({ length: playerCount }, (_, index) => `P${index + 1}`);
  const oracleRng = oracleCreateRng(seed);
  const realRng = engine.createRng(seed);
  const oracleState = oracleCreateGame({ playerIds, rng: oracleRng });
  const realState = engine.createGame({ playerIds, rng: realRng });
  const model: EngineModel = { state: oracleState, rng: oracleRng, steps: 0 };
  const real: EngineReal = { engine, state: realState, rng: realRng, steps: 0 };
  assertEveryStep(engine, real.state, model.state, "initial deal");
  return { model, real };
}

function remainingRoles(setupPlayers: OracleSetup["players"]): OracleRole[] {
  const used: Record<OracleRole, number> = {
    duke: 0,
    assassin: 0,
    captain: 0,
    ambassador: 0,
    contessa: 0,
  };
  for (const player of setupPlayers) {
    for (const role of player.influences) {
      used[role] += 1;
    }
    for (const role of player.revealed ?? []) {
      used[role] += 1;
    }
  }
  const deck: OracleRole[] = [];
  for (const role of ORACLE_ROLES) {
    for (let i = used[role]; i < 3; i += 1) {
      deck.push(role);
    }
  }
  return deck;
}

export const craftedSetupArb: fc.Arbitrary<OracleSetup> = fc
  .record({
    playerCount: fc.integer({ min: 2, max: 6 }),
    actorCoins: fc.integer({ min: 0, max: 14 }),
    otherCoins: fc.integer({ min: 0, max: 8 }),
    actorRoles: fc.tuple(
      fc.constantFrom(...ORACLE_ROLES),
      fc.constantFrom(...ORACLE_ROLES),
    ),
  })
  .map(({ playerCount, actorCoins, otherCoins, actorRoles }) => {
    const players: Array<OracleSetup["players"][number]> = [];
    const pool: OracleRole[] = [];
    for (const role of ORACLE_ROLES) {
      pool.push(role, role, role);
    }
    const take = (role: OracleRole): OracleRole => {
      const index = pool.indexOf(role);
      if (index >= 0) {
        pool.splice(index, 1);
        return role;
      }
      const fallback = pool.shift();
      if (fallback === undefined) {
        fail("setup pool exhausted");
      }
      return fallback;
    };
    players.push({
      id: "P1",
      coins: actorCoins,
      influences: [take(actorRoles[0]), take(actorRoles[1])],
    });
    for (let i = 2; i <= playerCount; i += 1) {
      const first = pool.shift();
      const second = pool.shift();
      if (first === undefined || second === undefined) {
        fail("setup deal exhausted");
      }
      players.push({
        id: `P${i}`,
        coins: otherCoins,
        influences: [first, second],
      });
    }
    const treasury = 50 - players.reduce((sum, player) => sum + player.coins, 0);
    return {
      players,
      deck: remainingRoles(players),
      treasury: Math.max(0, treasury),
      actor: "P1",
      bank: 50,
    };
  })
  .filter((setup) => {
    const paid = setup.players.reduce((sum, player) => sum + player.coins, 0);
    return paid <= 50 && setup.deck.length === 15 - setup.players.length * 2;
  });

export const stealBaitSetupArb: fc.Arbitrary<OracleSetup> = fc
  .record({
    victimCoins: fc.constantFrom(0, 1),
    victimSlot: fc.constantFrom(2, 3),
  })
  .map(({ victimCoins, victimSlot }) => {
    const players: Array<OracleSetup["players"][number]> = [
      { id: "P1", coins: 4, influences: ["captain", "duke"] },
      { id: "P2", coins: victimSlot === 2 ? victimCoins : 3, influences: ["contessa", "ambassador"] },
      { id: "P3", coins: victimSlot === 3 ? victimCoins : 3, influences: ["assassin", "contessa"] },
    ];
    return {
      players,
      deck: remainingRoles(players),
      treasury: 50 - players.reduce((sum, player) => sum + player.coins, 0),
      actor: "P1",
      bank: 50,
    };
  });

export function setupEngine(
  engine: EngineSut,
  setup: OracleSetup,
  seed: number,
): { model: EngineModel; real: EngineReal } {
  const oracleState = oracleCreateFromSetup(setup);
  const realState = engine.createGameFromSetup(setup);
  const model: EngineModel = {
    state: oracleState,
    rng: oracleCreateRng(seed),
    steps: 0,
  };
  const real: EngineReal = {
    engine,
    state: realState,
    rng: engine.createRng(seed),
    steps: 0,
  };
  assertEveryStep(engine, real.state, model.state, "crafted setup");
  return { model, real };
}
