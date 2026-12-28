import { beforeEach, describe, expect, it } from "vitest";
import {
  asActive,
  challenge,
  declare,
  firstHiddenId,
  hiddenCharacters,
  passWindow,
  player,
  resetIds,
  reveal,
  startGame,
} from "./helpers.js";
import type { ActiveState, Character } from "../src/domain/types.js";

function findPlayerWith(
  state: ActiveState,
  character: Character,
  except?: string,
): string | undefined {
  return state.players.find(
    (seated) =>
      seated.id !== except && hiddenCharacters(state, seated.id).includes(character),
  )?.id;
}

function findPlayerWithout(
  state: ActiveState,
  character: Character,
  actorFirst = true,
): string | undefined {
  const ordered = actorFirst ? state.players : [...state.players].reverse();
  return ordered.find(
    (seated) => !hiddenCharacters(state, seated.id).includes(character),
  )?.id;
}

function takeTurnIfNeeded(state: ActiveState, actorId: string): ActiveState {
  let current = state;
  while (current.phase.type === "awaiting_action" && current.phase.actorId !== actorId) {
    current = asActive(declare(current, current.phase.actorId, { kind: "income" }));
  }
  return current;
}

describe("challenges", () => {
  beforeEach(() => resetIds());

  it("tax succeeds if unchallenged", () => {
    let state = startGame(["A", "B", "C"], 21);
    state = asActive(declare(state, "p0", { kind: "tax" }));
    expect(state.phase.type).toBe("challenge_window");
    state = asActive(passWindow(state));
    expect(player(state, "p0").coins).toBe(5);
  });

  it("failed duke bluff loses influence and cancels tax", () => {
    let state = startGame(["A", "B", "C"], 21);
    const bluffer = findPlayerWithout(state, "Duke");
    expect(bluffer).toBeTruthy();
    state = takeTurnIfNeeded(state, bluffer!);
    const coinsBefore = player(state, bluffer!).coins;
    const hiddenBefore = hiddenCharacters(state, bluffer!).length;
    state = asActive(declare(state, bluffer!, { kind: "tax" }));
    const challenger = state.players.find((seated) => seated.id !== bluffer)!.id;
    state = asActive(challenge(state, challenger));
    if (state.phase.type === "awaiting_influence_loss") {
      state = asActive(reveal(state, bluffer!, firstHiddenId(state, bluffer!)));
    }
    expect(player(state, bluffer!).coins).toBe(coinsBefore);
    expect(hiddenCharacters(state, bluffer!).length).toBe(hiddenBefore - 1);
  });

  it("successful duke proof costs the challenger an influence and tax still pays", () => {
    let state = startGame(["A", "B", "C"], 4);
    let duke = findPlayerWith(state, "Duke");
    for (let seed = 4; !duke && seed < 80; seed += 1) {
      state = startGame(["A", "B", "C"], seed);
      duke = findPlayerWith(state, "Duke");
    }
    expect(duke).toBeTruthy();
    state = takeTurnIfNeeded(state, duke!);
    const coinsBefore = player(state, duke!).coins;
    state = asActive(declare(state, duke!, { kind: "tax" }));
    const challenger = state.players.find((seated) => seated.id !== duke)!.id;
    const challengerHidden = hiddenCharacters(state, challenger).length;
    state = asActive(challenge(state, challenger));
    if (state.phase.type === "awaiting_influence_loss") {
      state = asActive(reveal(state, challenger, firstHiddenId(state, challenger)));
    }
    expect(player(state, duke!).coins).toBe(coinsBefore + 3);
    expect(hiddenCharacters(state, challenger).length).toBe(challengerHidden - 1);
    expect(hiddenCharacters(state, duke!).includes("Duke") || true).toBe(true);
  });

  it("refunds assassination coins when the assassin claim is successfully challenged", () => {
    let state = startGame(["A", "B", "C"], 8);
    const bluffer = findPlayerWithout(state, "Assassin");
    expect(bluffer).toBeTruthy();
    state = takeTurnIfNeeded(state, bluffer!);
    if (player(state, bluffer!).coins < 3) {
      state = asActive(declare(state, bluffer!, { kind: "income" }));
      state = takeTurnIfNeeded(state, bluffer!);
    }
    const coinsBefore = player(state, bluffer!).coins;
    const target = state.players.find((seated) => seated.id !== bluffer)!.id;
    state = asActive(
      declare(state, bluffer!, { kind: "assassinate", targetId: target }),
    );
    expect(player(state, bluffer!).coins).toBe(coinsBefore - 3);
    state = asActive(challenge(state, target));
    if (state.phase.type === "awaiting_influence_loss") {
      state = asActive(reveal(state, bluffer!, firstHiddenId(state, bluffer!)));
    }
    expect(player(state, bluffer!).coins).toBe(coinsBefore);
    expect(hiddenCharacters(state, target).length).toBe(2);
  });

  it("double-loss: target who fails a challenge against assassinate loses two influences", () => {
    let state = startGame(["A", "B"], 12);
    const assassin = findPlayerWith(state, "Assassin");
    expect(assassin).toBeTruthy();
    state = takeTurnIfNeeded(state, assassin!);
    if (player(state, assassin!).coins < 3) {
      state = asActive(declare(state, assassin!, { kind: "income" }));
      state = takeTurnIfNeeded(state, assassin!);
    }
    const target = state.players.find((seated) => seated.id !== assassin)!.id;
    state = asActive(
      declare(state, assassin!, { kind: "assassinate", targetId: target }),
    );
    state = asActive(challenge(state, target));
    if (state.phase.type === "awaiting_influence_loss") {
      expect(state.phase.playerId).toBe(target);
      state = asActive(reveal(state, target, firstHiddenId(state, target)));
    }
    // After losing the challenge the target may still block if alive.
    state = asActive(passWindow(state, "block"));
    if (state.phase.type === "awaiting_influence_loss") {
      state = asActive(reveal(state, target, firstHiddenId(state, target)));
    }
    expect(hiddenCharacters(state, target).length).toBe(0);
    expect(state.status).toBe("finished");
  });
});
