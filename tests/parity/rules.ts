import {
  apply,
  createGame,
  createGameFromSetup,
  createRng,
  isPlayerId,
  legalMoves,
  projectStateForPlayer,
  type GameState,
  type PlayerId,
} from "@coup/engine";
import { canonicalize, projectionLeaks } from "./canonical.ts";
import { nPlayerSetup, threePlayer } from "./setup.ts";

function pid(value: string): PlayerId {
  if (!isPlayerId(value)) {
    throw new Error(value);
  }
  return value;
}

function player(state: GameState, id: string) {
  const found = state.players.find((entry) => entry.id === id);
  if (!found) {
    throw new Error(`missing ${id}`);
  }
  return found;
}

function must(state: GameState, who: string, command: Parameters<typeof apply>[2]): GameState {
  const result = apply(state, pid(who), command, createRng(1));
  if (!result.ok) {
    throw new Error(`${who} ${command.kind} ${result.error.code}`);
  }
  return result.state;
}

function reject(state: GameState, who: string, command: Parameters<typeof apply>[2], code: string): void {
  const result = apply(state, pid(who), command, createRng(1));
  if (result.ok || result.error.code !== code) {
    throw new Error(`expected ${code} for ${who} ${command.kind}`);
  }
}

function passChallenges(state: GameState): GameState {
  let next = state;
  while (next.phase.kind === "awaitActionChallenge" || next.phase.kind === "awaitBlockChallenge") {
    const pending = next.phase.pending[0];
    if (!pending) {
      break;
    }
    next = must(next, pending, { kind: "pass" });
  }
  return next;
}

function passBlocks(state: GameState): GameState {
  let next = state;
  while (next.phase.kind === "awaitBlock") {
    const pending = next.phase.pending[0];
    if (!pending) {
      break;
    }
    next = must(next, pending, { kind: "pass" });
  }
  return next;
}

function passAll(state: GameState): GameState {
  return passBlocks(passChallenges(state));
}

export function runRulesSuite(): string[] {
  const passed: string[] = [];

  {
    let state = createGameFromSetup(threePlayer({ A: { coins: 2 } }));
    state = must(state, "A", { kind: "income" });
    if (player(state, "A").coins !== 3) {
      throw new Error("income did not add 1");
    }
    reject(state, "B", { kind: "challenge" }, "wrongPhase");
    passed.push("income");
  }

  {
    let state = createGameFromSetup(threePlayer({ A: { coins: 2 } }));
    state = must(state, "A", { kind: "foreignAid" });
    reject(state, "B", { kind: "challenge" }, "wrongPhase");
    state = passAll(state);
    if (player(state, "A").coins !== 4) {
      throw new Error("foreign aid did not add 2");
    }
    passed.push("foreign-aid");
  }

  {
    let state = createGameFromSetup(threePlayer({ A: { coins: 7 } }));
    state = must(state, "A", { kind: "coup", target: pid("B") });
    if (player(state, "A").coins !== 0) {
      throw new Error("coup did not cost 7");
    }
    reject(state, "C", { kind: "challenge" }, "wrongPhase");
    reject(state, "B", { kind: "block", role: "contessa" }, "wrongPhase");
    passed.push("coup");
  }

  {
    const state = createGameFromSetup(threePlayer({ A: { coins: 10 } }));
    const kinds = new Set(legalMoves(state).map((move) => move.command.kind));
    if (kinds.size !== 1 || !kinds.has("coup")) {
      throw new Error("10 coins must list only Coup");
    }
    passed.push("must-coup");
  }

  {
    let state = createGameFromSetup(threePlayer({ A: { coins: 2, influences: ["duke", "assassin"] } }));
    state = must(state, "A", { kind: "tax" });
    state = passAll(state);
    if (player(state, "A").coins !== 5) {
      throw new Error("tax did not add 3");
    }
    passed.push("tax");
  }

  {
    let state = createGameFromSetup(
      threePlayer({
        A: { coins: 5, influences: ["duke", "captain"] },
        B: { influences: ["contessa", "ambassador"] },
      }),
    );
    state = must(state, "A", { kind: "assassinate", target: pid("B") });
    if (player(state, "A").coins !== 2) {
      throw new Error("assassinate did not pay 3");
    }
    state = must(state, "B", { kind: "challenge" });
    state = must(state, "A", { kind: "concede" });
    if (player(state, "A").coins !== 5) {
      throw new Error("successful assassinate challenge did not refund");
    }
    passed.push("assassinate-refund");
  }

  {
    let state = createGameFromSetup(
      threePlayer({
        A: { coins: 5, influences: ["assassin", "duke"] },
        B: { influences: ["contessa", "ambassador"] },
      }),
    );
    state = must(state, "A", { kind: "assassinate", target: pid("B") });
    state = passChallenges(state);
    state = must(state, "B", { kind: "block", role: "contessa" });
    state = passChallenges(state);
    if (player(state, "A").coins !== 2) {
      throw new Error("contessa block refunded assassinate");
    }
    if (player(state, "B").influences.length !== 2) {
      throw new Error("contessa block failed to save the target");
    }
    passed.push("assassinate-block-no-refund");
  }

  {
    let state = createGameFromSetup(
      threePlayer({
        A: { coins: 5, influences: ["assassin", "duke"] },
        B: { influences: ["captain", "ambassador"] },
      }),
    );
    state = must(state, "A", { kind: "assassinate", target: pid("B") });
    state = must(state, "B", { kind: "challenge" });
    state = must(state, "A", { kind: "prove", influenceIndex: 0 });
    state = must(state, "B", { kind: "reveal", influenceIndex: 0 });
    state = passAll(state);
    if (player(state, "B").influences.length !== 0) {
      throw new Error("failed assassinate challenge did not double-kill");
    }
    passed.push("assassinate-double-loss-challenge");
  }

  {
    let state = createGameFromSetup(
      threePlayer({
        A: { coins: 5, influences: ["assassin", "duke"] },
        B: { influences: ["captain", "ambassador"] },
      }),
    );
    state = must(state, "A", { kind: "assassinate", target: pid("B") });
    state = passChallenges(state);
    state = must(state, "B", { kind: "block", role: "contessa" });
    state = must(state, "A", { kind: "challenge" });
    state = must(state, "B", { kind: "concede" });
    state = must(state, "B", { kind: "reveal", influenceIndex: 0 });
    if (player(state, "B").influences.length !== 0) {
      throw new Error("failed contessa bluff did not double-kill");
    }
    if (player(state, "A").coins !== 2) {
      throw new Error("failed contessa bluff refunded the fee");
    }
    passed.push("assassinate-double-loss-contessa");
  }

  for (const [coins, taken] of [
    [0, 0],
    [1, 1],
    [4, 2],
  ] as const) {
    let state = createGameFromSetup(
      threePlayer({
        A: { coins: 2, influences: ["captain", "duke"] },
        B: { coins, influences: ["contessa", "ambassador"] },
      }),
    );
    state = must(state, "A", { kind: "steal", target: pid("B") });
    state = passAll(state);
    if (player(state, "A").coins !== 2 + taken || player(state, "B").coins !== coins - taken) {
      throw new Error(`steal from ${coins} transferred the wrong amount`);
    }
    passed.push(`steal-${coins}`);
  }

  {
    let state = createGameFromSetup(threePlayer({ A: { influences: ["ambassador", "duke"] } }));
    const before = canonicalize(state);
    state = must(state, "A", { kind: "exchange" });
    state = passAll(state);
    if (state.phase.kind !== "awaitExchange") {
      throw new Error("exchange did not open");
    }
    const drawn = state.phase.drawn;
    if (drawn.length !== 2 || drawn[0] === undefined || drawn[1] === undefined) {
      throw new Error("exchange did not draw 2");
    }
    state = must(state, "A", { kind: "returnCards", cardIds: [drawn[0].id, drawn[1].id] });
    if (player(state, "A").influences.length !== 2) {
      throw new Error("exchange did not keep original influence count");
    }
    const after = canonicalize(state);
    if (after.cardCount !== 15 || after.deckCount !== before.deckCount) {
      throw new Error("exchange broke card conservation");
    }
    passed.push("exchange");
  }

  {
    let state = createGameFromSetup(
      threePlayer({
        A: { coins: 7, influences: ["duke", "assassin"] },
        B: { coins: 3, influences: ["captain"], revealed: ["contessa"] },
      }),
    );
    state = must(state, "A", { kind: "coup", target: pid("B") });
    if (player(state, "B").influences.length !== 0) {
      throw new Error("coup did not eliminate a 1-influence target");
    }
    if (player(state, "B").coins !== 0) {
      throw new Error("eliminated player kept coins");
    }
    reject(state, "B", { kind: "income" }, "eliminated");
    passed.push("elimination");
  }

  {
    for (const count of [2, 3, 4, 5, 6]) {
      const ids = ["A", "B", "C", "D", "E", "F"].slice(0, count);
      const state = createGame({ playerIds: ids, rng: createRng(count * 11) });
      const canonical = canonicalize(state);
      if (canonical.cardCount !== 15) {
        throw new Error(`${count}p deal lost cards`);
      }
      if (count === 2) {
        if (player(state, "A").coins !== 1 || player(state, "B").coins !== 2) {
          throw new Error("two-player starting coins are wrong");
        }
      }
      const leaks = projectionLeaks(state);
      if (leaks.length > 0) {
        throw new Error(`${count}p projection leak`);
      }
      for (const id of ids) {
        const view = JSON.stringify(projectStateForPlayer(state, pid(id)));
        for (const other of state.players) {
          if (other.id === id) {
            continue;
          }
          for (const card of other.influences) {
            if (view.includes(`"${card.id}"`)) {
              throw new Error(`${id} saw ${card.id}`);
            }
          }
        }
      }
    }
    passed.push("deal-and-projections-2-to-6");
  }

  {
    const state = createGameFromSetup(nPlayerSetup(6));
    if (canonicalize(state).deckCount !== 3) {
      throw new Error("6-player court deck should hold 3 cards");
    }
    passed.push("six-player-deck");
  }

  return passed;
}
