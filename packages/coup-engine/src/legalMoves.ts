import {
  getPlayer,
  legalBlockRoles,
  matchingInfluenceIndexes,
  otherLivingIds,
} from "./query.js";
import {
  ASSASSINATE_COST,
  COUP_COST,
  MUST_COUP_COINS,
  isAlive,
  type Card,
  type Command,
  type GameState,
  type LegalMove,
  type PlayerId,
  type Role,
} from "./types.js";

function movesFor(playerId: PlayerId, commands: readonly Command[]): LegalMove[] {
  return commands.map((command) => ({ playerId, command }));
}

function actionCommands(state: GameState, actorId: PlayerId): Command[] {
  const actor = getPlayer(state, actorId);
  if (actor === undefined || !isAlive(actor)) {
    return [];
  }
  const opponents = otherLivingIds(state, actorId);
  const coups: Command[] = [];
  if (actor.coins >= COUP_COST) {
    for (const target of opponents) {
      coups.push({ kind: "coup", target });
    }
  }
  if (actor.coins >= MUST_COUP_COINS) {
    return coups;
  }
  const commands: Command[] = [
    { kind: "income" },
    { kind: "foreignAid" },
    { kind: "tax" },
    { kind: "exchange" },
    ...coups,
  ];
  if (actor.coins >= ASSASSINATE_COST) {
    for (const target of opponents) {
      commands.push({ kind: "assassinate", target });
    }
  }
  for (const target of opponents) {
    commands.push({ kind: "steal", target });
  }
  return commands;
}

function pairReturns(cards: readonly Card[]): Command[] {
  const commands: Command[] = [];
  for (let i = 0; i < cards.length; i += 1) {
    for (let j = i + 1; j < cards.length; j += 1) {
      const left = cards[i];
      const right = cards[j];
      if (left === undefined || right === undefined) {
        continue;
      }
      commands.push({ kind: "returnCards", cardIds: [left.id, right.id] });
    }
  }
  return commands;
}

export function legalMoves(state: GameState): LegalMove[] {
  const phase = state.phase;
  switch (phase.kind) {
    case "gameOver":
      return [];
    case "awaitAction":
      return movesFor(phase.actor, actionCommands(state, phase.actor));
    case "awaitActionChallenge": {
      const commands: Command[] = [{ kind: "challenge" }, { kind: "pass" }];
      return phase.pending.flatMap((playerId) => movesFor(playerId, commands));
    }
    case "awaitBlockChallenge": {
      const commands: Command[] = [{ kind: "challenge" }, { kind: "pass" }];
      return phase.pending.flatMap((playerId) => movesFor(playerId, commands));
    }
    case "awaitBlock": {
      const roles = legalBlockRoles(phase.action.kind);
      return phase.pending.flatMap((playerId) => {
        const commands: Command[] = [{ kind: "pass" }];
        for (const role of roles) {
          commands.push({ kind: "block", role });
        }
        return movesFor(playerId, commands);
      });
    }
    case "awaitProve": {
      const player = getPlayer(state, phase.claimant);
      if (player === undefined) {
        return [];
      }
      const commands: Command[] = [{ kind: "concede" }];
      for (const influenceIndex of matchingInfluenceIndexes(player, phase.claimedRole)) {
        commands.push({ kind: "prove", influenceIndex });
      }
      return movesFor(phase.claimant, commands);
    }
    case "awaitLoseInfluence": {
      const player = getPlayer(state, phase.player);
      if (player === undefined) {
        return [];
      }
      const commands: Command[] = player.influences.map((_, influenceIndex) => ({
        kind: "reveal",
        influenceIndex,
      }));
      return movesFor(phase.player, commands);
    }
    case "awaitExchange": {
      const player = getPlayer(state, phase.actor);
      if (player === undefined) {
        return [];
      }
      return movesFor(phase.actor, pairReturns([...player.influences, ...phase.drawn]));
    }
    default: {
      const exhaustive: never = phase;
      throw new Error(`unhandled phase ${JSON.stringify(exhaustive)}`);
    }
  }
}

export function legalMovesForPlayer(
  state: GameState,
  playerId: PlayerId,
): Command[] {
  return legalMoves(state)
    .filter((move) => move.playerId === playerId)
    .map((move) => move.command);
}

export function hasLegalMove(state: GameState): boolean {
  return legalMoves(state).length > 0;
}
