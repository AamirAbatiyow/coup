import type { CardId, Command, GameSetup, PlayerId, Role } from "@coup/engine";
import { nPlayerSetup, threePlayer, type SeatOverride } from "./setup.ts";

export type TraceCommand =
  | Exclude<Command, { kind: "coup" } | { kind: "assassinate" } | { kind: "steal" } | { kind: "returnCards" }>
  | { kind: "coup"; target: string }
  | { kind: "assassinate"; target: string }
  | { kind: "steal"; target: string }
  | { kind: "returnCards"; cardIds: [string, string] };

export type TraceStep = {
  player: string;
  command: TraceCommand;
  expectReject?: string;
};

export function asEngineCommand(command: TraceCommand): Command {
  if (command.kind === "coup" || command.kind === "assassinate" || command.kind === "steal") {
    return { kind: command.kind, target: command.target as PlayerId };
  }
  if (command.kind === "returnCards") {
    return {
      kind: "returnCards",
      cardIds: [command.cardIds[0] as CardId, command.cardIds[1] as CardId],
    };
  }
  return command;
}

export type ScenarioStart =
  | { kind: "setup"; setup: GameSetup }
  | {
      kind: "create";
      playerIds: string[];
      seed: number;
      startingPlayerId?: string;
    };

export type Scenario = {
  id: string;
  title: string;
  rngSeed: number;
  replay: "both" | "ts";
  start: ScenarioStart;
  steps: TraceStep[];
};

function setupScenario(
  id: string,
  title: string,
  setup: GameSetup,
  steps: TraceStep[],
  replay: "both" | "ts" = "both",
): Scenario {
  const hasRevealed = setup.players.some((player) => (player.revealed ?? []).length > 0);
  return {
    id,
    title,
    rngSeed: 1,
    replay: hasRevealed ? "ts" : replay,
    start: { kind: "setup", setup },
    steps,
  };
}

function passPending(players: string[]): TraceStep[] {
  return players.map((player) => ({ player, command: { kind: "pass" } }));
}

const three = (overrides: Record<string, SeatOverride> = {}) => threePlayer(overrides);

export const SCENARIOS: Scenario[] = [
  setupScenario("income-plus-one", "Income takes 1 coin and cannot be challenged or blocked", three({ A: { coins: 2 } }), [
    { player: "A", command: { kind: "income" } },
    { player: "B", command: { kind: "challenge" }, expectReject: "wrongPhase" },
    { player: "B", command: { kind: "block", role: "duke" }, expectReject: "wrongPhase" },
  ]),
  setupScenario(
    "foreign-aid-plus-two",
    "Foreign Aid takes 2 coins after every other living player passes",
    three({ A: { coins: 2 } }),
    [
      { player: "A", command: { kind: "foreignAid" } },
      { player: "B", command: { kind: "challenge" }, expectReject: "wrongPhase" },
      ...passPending(["B", "C"]),
    ],
  ),
  setupScenario(
    "foreign-aid-duke-block",
    "A Duke block cancels Foreign Aid",
    three({ A: { coins: 2 }, B: { influences: ["duke", "contessa"] } }),
    [
      { player: "A", command: { kind: "foreignAid" } },
      { player: "B", command: { kind: "block", role: "duke" } },
      ...passPending(["A", "C"]),
    ],
  ),
  setupScenario(
    "coup-costs-seven",
    "Coup costs 7 coins, cannot be challenged or blocked, and forces a reveal",
    three({ A: { coins: 7, influences: ["duke", "assassin"] }, B: { influences: ["captain", "contessa"] } }),
    [
      { player: "A", command: { kind: "coup", target: "B" } },
      { player: "C", command: { kind: "challenge" }, expectReject: "wrongPhase" },
      { player: "B", command: { kind: "block", role: "contessa" }, expectReject: "wrongPhase" },
      { player: "B", command: { kind: "reveal", influenceIndex: 0 } },
    ],
  ),
  setupScenario(
    "must-coup-at-ten",
    "A player with 10 or more coins may only Coup",
    three({ A: { coins: 10 } }),
    [
      { player: "A", command: { kind: "income" }, expectReject: "mustCoup" },
      { player: "A", command: { kind: "foreignAid" }, expectReject: "mustCoup" },
      { player: "A", command: { kind: "tax" }, expectReject: "mustCoup" },
      { player: "A", command: { kind: "assassinate", target: "B" }, expectReject: "mustCoup" },
      { player: "A", command: { kind: "steal", target: "B" }, expectReject: "mustCoup" },
      { player: "A", command: { kind: "exchange" }, expectReject: "mustCoup" },
      { player: "A", command: { kind: "coup", target: "B" } },
    ],
  ),
  setupScenario(
    "tax-plus-three",
    "Tax claims Duke and takes 3 coins after the challenge window",
    three({ A: { coins: 2, influences: ["duke", "assassin"] } }),
    [{ player: "A", command: { kind: "tax" } }, ...passPending(["B", "C"])],
  ),
  setupScenario(
    "tax-failed-challenge-cancels",
    "A failed Duke claim cancels Tax and costs the actor 1 influence",
    three({ A: { coins: 2, influences: ["captain", "assassin"] } }),
    [
      { player: "A", command: { kind: "tax" } },
      { player: "B", command: { kind: "challenge" } },
      { player: "A", command: { kind: "concede" } },
      { player: "A", command: { kind: "reveal", influenceIndex: 0 } },
    ],
  ),
  setupScenario(
    "tax-proven-claim",
    "A proven Duke claim costs the challenger 1 influence and Tax resolves",
    three({ A: { coins: 2, influences: ["duke", "assassin"] } }),
    [
      { player: "A", command: { kind: "tax" } },
      { player: "B", command: { kind: "challenge" } },
      { player: "A", command: { kind: "prove", influenceIndex: 0 } },
      { player: "B", command: { kind: "reveal", influenceIndex: 0 } },
    ],
  ),
  setupScenario(
    "assassinate-refund-on-challenge",
    "Assassinate pays 3 immediately and refunds only when the Assassin claim is defeated",
    three({
      A: { coins: 5, influences: ["duke", "captain"] },
      B: { coins: 2, influences: ["contessa", "ambassador"] },
    }),
    [
      { player: "A", command: { kind: "assassinate", target: "B" } },
      { player: "B", command: { kind: "challenge" } },
      { player: "A", command: { kind: "concede" } },
      { player: "A", command: { kind: "reveal", influenceIndex: 0 } },
    ],
  ),
  setupScenario(
    "assassinate-contessa-block-keeps-fee",
    "A successful Contessa block cancels Assassinate and the 3 coins stay spent",
    three({
      A: { coins: 5, influences: ["assassin", "duke"] },
      B: { coins: 2, influences: ["contessa", "ambassador"] },
    }),
    [
      { player: "A", command: { kind: "assassinate", target: "B" } },
      ...passPending(["B", "C"]),
      { player: "B", command: { kind: "block", role: "contessa" } },
      ...passPending(["A", "C"]),
    ],
  ),
  setupScenario(
    "assassinate-double-loss-failed-challenge",
    "A target who challenges Assassinate and loses can lose a second influence",
    three({
      A: { coins: 5, influences: ["assassin", "duke"] },
      B: { coins: 2, influences: ["captain", "ambassador"] },
    }),
    [
      { player: "A", command: { kind: "assassinate", target: "B" } },
      { player: "B", command: { kind: "challenge" } },
      { player: "A", command: { kind: "prove", influenceIndex: 0 } },
      { player: "B", command: { kind: "reveal", influenceIndex: 0 } },
      { player: "B", command: { kind: "pass" } },
    ],
  ),
  setupScenario(
    "assassinate-double-loss-failed-contessa",
    "A target who bluffs Contessa and loses the challenge can lose a second influence",
    three({
      A: { coins: 5, influences: ["assassin", "duke"] },
      B: { coins: 2, influences: ["captain", "ambassador"] },
    }),
    [
      { player: "A", command: { kind: "assassinate", target: "B" } },
      ...passPending(["B", "C"]),
      { player: "B", command: { kind: "block", role: "contessa" } },
      { player: "A", command: { kind: "challenge" } },
      { player: "B", command: { kind: "concede" } },
      { player: "B", command: { kind: "reveal", influenceIndex: 0 } },
    ],
  ),
  setupScenario(
    "assassinate-one-influence-no-second-prompt",
    "A 1-influence target who challenges Assassinate and loses is eliminated with no second reveal",
    three({
      A: { coins: 5, influences: ["assassin", "duke"] },
      B: { coins: 2, influences: ["captain"], revealed: ["ambassador"] },
    }),
    [
      { player: "A", command: { kind: "assassinate", target: "B" } },
      { player: "B", command: { kind: "challenge" } },
      { player: "A", command: { kind: "prove", influenceIndex: 0 } },
    ],
    "ts",
  ),
  setupScenario(
    "steal-two-coins",
    "Steal takes 2 coins from a target with 2 or more",
    three({
      A: { coins: 2, influences: ["captain", "duke"] },
      B: { coins: 4, influences: ["contessa", "ambassador"] },
    }),
    [
      { player: "A", command: { kind: "steal", target: "B" } },
      ...passPending(["B", "C"]),
      { player: "B", command: { kind: "pass" } },
    ],
  ),
  setupScenario(
    "steal-one-coin",
    "Steal takes 1 coin from a target with exactly 1",
    three({
      A: { coins: 2, influences: ["captain", "duke"] },
      B: { coins: 1, influences: ["contessa", "ambassador"] },
    }),
    [
      { player: "A", command: { kind: "steal", target: "B" } },
      ...passPending(["B", "C"]),
      { player: "B", command: { kind: "pass" } },
    ],
  ),
  setupScenario(
    "steal-zero-coins",
    "Steal takes 0 coins from a target with 0",
    three({
      A: { coins: 2, influences: ["captain", "duke"] },
      B: { coins: 0, influences: ["contessa", "ambassador"] },
    }),
    [
      { player: "A", command: { kind: "steal", target: "B" } },
      ...passPending(["B", "C"]),
      { player: "B", command: { kind: "pass" } },
    ],
  ),
  setupScenario(
    "steal-captain-block",
    "The target may block Steal by claiming Captain",
    three({
      A: { coins: 2, influences: ["captain", "duke"] },
      B: { coins: 4, influences: ["captain", "contessa"] },
    }),
    [
      { player: "A", command: { kind: "steal", target: "B" } },
      ...passPending(["B", "C"]),
      { player: "B", command: { kind: "block", role: "captain" } },
      ...passPending(["A", "C"]),
    ],
  ),
  setupScenario(
    "steal-ambassador-block",
    "The target may block Steal by claiming Ambassador",
    three({
      A: { coins: 2, influences: ["captain", "duke"] },
      B: { coins: 4, influences: ["ambassador", "contessa"] },
    }),
    [
      { player: "A", command: { kind: "steal", target: "B" } },
      ...passPending(["B", "C"]),
      { player: "B", command: { kind: "block", role: "ambassador" } },
      ...passPending(["A", "C"]),
    ],
  ),
  setupScenario(
    "exchange-two-influence",
    "Exchange draws 2, keeps 2 live influences, and returns 2 cards",
    three({ A: { influences: ["ambassador", "duke"] } }),
    [
      { player: "A", command: { kind: "exchange" } },
      ...passPending(["B", "C"]),
      {
        player: "A",
        command: { kind: "returnCards", cardIds: ["auto", "auto"] },
      },
    ],
  ),
  setupScenario(
    "exchange-one-influence",
    "A 1-influence player draws 2, keeps 1, and returns 2",
    three({ A: { influences: ["ambassador"], revealed: ["duke"] } }),
    [
      { player: "A", command: { kind: "exchange" } },
      ...passPending(["B", "C"]),
      {
        player: "A",
        command: { kind: "returnCards", cardIds: ["auto", "auto"] },
      },
    ],
    "ts",
  ),
  setupScenario(
    "eliminated-player-restrictions",
    "Eliminated players cannot act, challenge, block, or be targeted",
    three({
      A: { coins: 2, influences: ["duke", "assassin"] },
      B: { coins: 0, influences: [], revealed: ["captain", "contessa"] },
    }),
    [
      { player: "B", command: { kind: "income" }, expectReject: "eliminated" },
      { player: "A", command: { kind: "coup", target: "B" }, expectReject: "invalidTarget" },
      { player: "A", command: { kind: "steal", target: "B" }, expectReject: "invalidTarget" },
      { player: "A", command: { kind: "tax" } },
      { player: "B", command: { kind: "challenge" }, expectReject: "eliminated" },
      { player: "C", command: { kind: "pass" } },
      { player: "C", command: { kind: "income" } },
      { player: "A", command: { kind: "foreignAid" } },
      { player: "B", command: { kind: "block", role: "duke" }, expectReject: "eliminated" },
    ],
    "ts",
  ),
  setupScenario(
    "concede-true-claim",
    "A challenged player may concede even while holding the claimed role",
    three({ A: { coins: 2, influences: ["duke", "assassin"] } }),
    [
      { player: "A", command: { kind: "tax" } },
      { player: "B", command: { kind: "challenge" } },
      { player: "A", command: { kind: "concede" } },
      { player: "A", command: { kind: "reveal", influenceIndex: 0 } },
    ],
  ),
  setupScenario(
    "first-challenge-wins",
    "The first valid challenge closes the window",
    three(),
    [
      { player: "A", command: { kind: "tax" } },
      { player: "B", command: { kind: "challenge" } },
      { player: "C", command: { kind: "challenge" }, expectReject: "wrongPhase" },
      { player: "B", command: { kind: "pass" }, expectReject: "wrongPhase" },
    ],
  ),
  setupScenario(
    "cannot-target-self",
    "Coup, Assassinate, and Steal cannot target the actor",
    three({ A: { coins: 7 } }),
    [
      { player: "A", command: { kind: "coup", target: "A" }, expectReject: "cannotTargetSelf" },
      { player: "A", command: { kind: "assassinate", target: "A" }, expectReject: "cannotTargetSelf" },
      { player: "A", command: { kind: "steal", target: "A" }, expectReject: "cannotTargetSelf" },
    ],
  ),
  setupScenario(
    "treasury-underflow-income",
    "Income takes the remaining treasury coins when the bank is short",
    {
      ...three({ A: { coins: 2 }, B: { coins: 2 }, C: { coins: 2 } }),
      treasury: 0,
      bank: 6,
    },
    [{ player: "A", command: { kind: "income" } }],
  ),
  {
    id: "two-player-starting-coins",
    title: "The starting player receives 1 coin in a two-player game",
    rngSeed: 7,
    replay: "ts",
    start: { kind: "create", playerIds: ["A", "B"], seed: 7, startingPlayerId: "A" },
    steps: [{ player: "A", command: { kind: "income" } }],
  },
  setupScenario(
    "six-player-deal-conservation",
    "A 6-player setup conserves all 15 cards after Income",
    nPlayerSetup(6),
    [{ player: "A", command: { kind: "income" } }],
  ),
  setupScenario(
    "foreign-aid-block-challenge-success",
    "A successful challenge of a Duke block lets Foreign Aid resolve",
    three({ A: { coins: 2 }, B: { influences: ["captain", "contessa"] } }),
    [
      { player: "A", command: { kind: "foreignAid" } },
      { player: "B", command: { kind: "block", role: "duke" } },
      { player: "A", command: { kind: "challenge" } },
      { player: "B", command: { kind: "concede" } },
      { player: "B", command: { kind: "reveal", influenceIndex: 0 } },
    ],
  ),
  setupScenario(
    "insufficient-coup-coins",
    "Coup is illegal with fewer than 7 coins",
    three({ A: { coins: 6 } }),
    [{ player: "A", command: { kind: "coup", target: "B" }, expectReject: "insufficientCoins" }],
  ),
  setupScenario(
    "insufficient-assassinate-coins",
    "Assassinate is illegal with fewer than 3 coins",
    three({ A: { coins: 2 } }),
    [{ player: "A", command: { kind: "assassinate", target: "B" }, expectReject: "insufficientCoins" }],
  ),
];

export function scenarioById(id: string): Scenario {
  const found = SCENARIOS.find((scenario) => scenario.id === id);
  if (!found) {
    throw new Error(`missing scenario ${id}`);
  }
  return found;
}

export function claimedRoles(): Role[] {
  return ["duke", "assassin", "captain", "ambassador", "contessa"];
}
