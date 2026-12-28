import { legalChoices } from "./legal.js";
import { assertNever, type GameState, type ProjectedGame, type ProjectedPhase } from "./types.js";

function projectPhase(state: GameState, viewerId: string): ProjectedPhase {
  const phase = state.phase;
  switch (phase.type) {
    case "AwaitingAction":
      return { type: "AwaitingAction", playerId: phase.playerId };
    case "AwaitingActionResponse":
      return {
        type: "AwaitingActionResponse",
        actorId: phase.actorId,
        action: phase.action,
        window: phase.window,
        waitingOn: [...phase.waitingOn],
        passed: [...phase.passed],
      };
    case "AwaitingBlockResponse":
      return {
        type: "AwaitingBlockResponse",
        actorId: phase.actorId,
        action: phase.action,
        blockerId: phase.blockerId,
        claim: phase.claim,
        waitingOn: [...phase.waitingOn],
        passed: [...phase.passed],
      };
    case "AwaitingInfluenceLoss":
      return {
        type: "AwaitingInfluenceLoss",
        playerId: phase.playerId,
        remaining: phase.remaining,
        reason: phase.reason,
      };
    case "AwaitingExchangeSelection": {
      if (phase.playerId === viewerId) {
        const player = state.players.find((p) => p.id === viewerId);
        const pool = [
          ...(player?.influence.map((c) => c.character) ?? []),
          ...phase.drawn.map((c) => c.character),
        ];
        return {
          type: "AwaitingExchangeSelection",
          playerId: phase.playerId,
          pool,
          keepCount: player?.influence.length ?? 0,
        };
      }
      return {
        type: "AwaitingExchangeSelection",
        playerId: phase.playerId,
      };
    }
    case "GameOver":
      return { type: "GameOver", winnerId: phase.winnerId };
    default:
      return assertNever(phase);
  }
}

export function projectGame(state: GameState, viewerId: string): ProjectedGame {
  return {
    youId: viewerId,
    seed: state.phase.type === "GameOver" ? state.seed : null,
    turn: state.turn,
    treasury: state.treasury,
    deckCount: state.deck.length,
    phase: projectPhase(state, viewerId),
    players: state.players.map((player) => {
      const projected = {
        id: player.id,
        name: player.name,
        coins: player.coins,
        alive: player.alive,
        faceDownCount: player.influence.length,
        revealed: player.revealed.map((c) => c.character),
      };
      if (player.id === viewerId) {
        return {
          ...projected,
          influence: player.influence.map((c) => c.character),
        };
      }
      return projected;
    }),
    events: state.events.map((e) => ({ ...e })),
    legal: legalChoices(state, viewerId),
    twoPlayerStartingCoinRule: state.players.length === 2,
  };
}

/** Spectator / eliminated view: no hidden cards at all. */
export function projectPublic(state: GameState): ProjectedGame {
  return projectGame(state, "__spectator__");
}
