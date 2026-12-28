import { listLegalActions } from "./engine.js";
import { actionClaim, actionLabel, blockClaimsFor } from "./rules.js";
import {
  assertNever,
  type Command,
  type GameState,
  type LegalChoice,
} from "./types.js";

function combinations(n: number, k: number): number[][] {
  const out: number[][] = [];
  const walk = (start: number, acc: number[]) => {
    if (acc.length === k) {
      out.push([...acc]);
      return;
    }
    for (let i = start; i < n; i++) {
      acc.push(i);
      walk(i + 1, acc);
      acc.pop();
    }
  };
  walk(0, []);
  return out;
}

export function legalChoices(
  state: GameState,
  playerId: string,
): LegalChoice[] {
  const player = state.players.find((p) => p.id === playerId);
  if (!player) {
    return [];
  }

  const phase = state.phase;
  switch (phase.type) {
    case "GameOver":
      return [];
    case "AwaitingAction": {
      if (phase.playerId !== playerId || !player.alive) {
        return [];
      }
      return listLegalActions(state, playerId).map((action) => ({
        type: "DeclareAction" as const,
        action,
        label: actionLabel(action, state.players),
      }));
    }
    case "AwaitingActionResponse": {
      if (!phase.waitingOn.includes(playerId) || !player.alive) {
        return [];
      }
      const choices: LegalChoice[] = [];
      if (phase.window === "challenge") {
        const claim = actionClaim(phase.action);
        choices.push({
          type: "Challenge",
          label: claim ? `Challenge ${claim}` : "Challenge",
        });
      } else {
        for (const claim of blockClaimsFor(phase.action, playerId)) {
          choices.push({
            type: "Block",
            claim,
            label: `Block with ${claim}`,
          });
        }
      }
      choices.push({ type: "Pass", label: "Pass" });
      return choices;
    }
    case "AwaitingBlockResponse": {
      if (!phase.waitingOn.includes(playerId) || !player.alive) {
        return [];
      }
      return [
        { type: "Challenge", label: `Challenge ${phase.claim} block` },
        { type: "Pass", label: "Pass" },
      ];
    }
    case "AwaitingInfluenceLoss": {
      if (phase.playerId !== playerId) {
        return [];
      }
      return player.influence.map((card, cardIndex) => ({
        type: "LoseInfluence" as const,
        cardIndex,
        character: card.character,
        label: `Reveal ${card.character}`,
      }));
    }
    case "AwaitingExchangeSelection": {
      if (phase.playerId !== playerId) {
        return [];
      }
      const pool = [...player.influence, ...phase.drawn];
      const keepCount = player.influence.length;
      return combinations(pool.length, keepCount).map((keepIndices) => {
        const kept = keepIndices.map((i) => pool[i]!.character).join(", ");
        return {
          type: "Exchange" as const,
          keepIndices,
          label: `Keep ${kept}`,
        };
      });
    }
    default:
      return assertNever(phase);
  }
}

export function choiceToCommand(choice: LegalChoice): Command {
  switch (choice.type) {
    case "DeclareAction":
      return { type: "DeclareAction", action: choice.action };
    case "Challenge":
      return { type: "Challenge" };
    case "Pass":
      return { type: "Pass" };
    case "Block":
      return { type: "Block", claim: choice.claim };
    case "LoseInfluence":
      return { type: "LoseInfluence", cardIndex: choice.cardIndex };
    case "Exchange":
      return { type: "Exchange", keepIndices: choice.keepIndices };
    default:
      return assertNever(choice);
  }
}

export function playerMustAct(state: GameState, playerId: string): boolean {
  return legalChoices(state, playerId).length > 0;
}

export function actingPlayerIds(state: GameState): string[] {
  const phase = state.phase;
  switch (phase.type) {
    case "AwaitingAction":
      return [phase.playerId];
    case "AwaitingActionResponse":
    case "AwaitingBlockResponse":
      return [...phase.waitingOn];
    case "AwaitingInfluenceLoss":
    case "AwaitingExchangeSelection":
      return [phase.playerId];
    case "GameOver":
      return [];
    default:
      return assertNever(phase);
  }
}
