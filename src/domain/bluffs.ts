import { applyCommand, createGame } from "./engine.js";
import { actionClaim } from "./rules.js";
import type {
  ActionType,
  BluffOutcome,
  BluffVia,
  Character,
  GameState,
  KeyBluff,
  PlayerSetup,
} from "./types.js";

type OpenClaim = {
  turn: number;
  playerId: string;
  playerName: string;
  claim: Character;
  via: BluffVia;
  actionType: ActionType;
  heldClaim: boolean;
  challengedById: string | null;
  challengedByName: string | null;
};

function holdsClaim(
  state: GameState,
  playerId: string,
  claim: Character,
): boolean {
  const player = state.players.find((p) => p.id === playerId);
  return Boolean(player?.influence.some((card) => card.character === claim));
}

function nameOf(state: GameState, playerId: string): string {
  return state.players.find((p) => p.id === playerId)?.name ?? playerId;
}

function headlineFor(claim: OpenClaim, outcome: BluffOutcome): string {
  const verb = claim.via === "block" ? "blocked" : "acted";
  if (outcome === "caught") {
    return `${claim.playerName} claimed ${claim.claim} and ${verb}. ${claim.challengedByName} called it. The claim was a bluff.`;
  }
  if (outcome === "proved") {
    return `${claim.challengedByName} challenged ${claim.playerName}'s ${claim.claim}. ${claim.playerName} proved the card.`;
  }
  if (!claim.heldClaim) {
    return `${claim.playerName} claimed ${claim.claim} and ${verb}. Nobody challenged. The claim was a bluff.`;
  }
  return `${claim.playerName} claimed ${claim.claim} and ${verb}. The claim stood.`;
}

function settle(open: OpenClaim): KeyBluff {
  const outcome: BluffOutcome = open.challengedById
    ? open.heldClaim
      ? "proved"
      : "caught"
    : "stood";
  return {
    turn: open.turn,
    playerId: open.playerId,
    playerName: open.playerName,
    claim: open.claim,
    via: open.via,
    actionType: open.actionType,
    heldClaim: open.heldClaim,
    challengedById: open.challengedById,
    challengedByName: open.challengedByName,
    outcome,
    headline: headlineFor(open, outcome),
  };
}

function isKeyBluff(entry: KeyBluff): boolean {
  return !entry.heldClaim || entry.challengedById !== null;
}

/**
 * Replay the public command log against the seed and mark every character
 * claim as honest or a bluff. Safe to run only after the game ends, when the
 * seed is already public.
 */
export function reconstructKeyBluffs(state: GameState): KeyBluff[] {
  const setups: PlayerSetup[] = state.players.map((player) => ({
    id: player.id,
    name: player.name,
  }));
  let cursor = createGame({ seed: state.seed, players: setups });
  let open: OpenClaim | null = null;
  const settled: KeyBluff[] = [];

  const closeIfIdle = (next: GameState): void => {
    if (!open) {
      return;
    }
    const phase = next.phase;
    if (
      phase.type === "AwaitingActionResponse" &&
      phase.window === "challenge" &&
      open.via === "action"
    ) {
      return;
    }
    if (phase.type === "AwaitingBlockResponse" && open.via === "block") {
      return;
    }
    if (phase.type === "AwaitingInfluenceLoss") {
      return;
    }
    settled.push(settle(open));
    open = null;
  };

  for (const entry of state.log) {
    const command = entry.command;
    if (command.type === "DeclareAction") {
      if (open) {
        settled.push(settle(open));
        open = null;
      }
      const claim = actionClaim(command.action);
      if (claim) {
        open = {
          turn: cursor.turn,
          playerId: entry.playerId,
          playerName: nameOf(cursor, entry.playerId),
          claim,
          via: "action",
          actionType: command.action.type,
          heldClaim: holdsClaim(cursor, entry.playerId, claim),
          challengedById: null,
          challengedByName: null,
        };
      }
    } else if (command.type === "Block") {
      if (open) {
        settled.push(settle(open));
        open = null;
      }
      const actionType =
        cursor.phase.type === "AwaitingActionResponse"
          ? cursor.phase.action.type
          : "ForeignAid";
      open = {
        turn: cursor.turn,
        playerId: entry.playerId,
        playerName: nameOf(cursor, entry.playerId),
        claim: command.claim,
        via: "block",
        actionType,
        heldClaim: holdsClaim(cursor, entry.playerId, command.claim),
        challengedById: null,
        challengedByName: null,
      };
    } else if (command.type === "Challenge" && open && !open.challengedById) {
      open.challengedById = entry.playerId;
      open.challengedByName = nameOf(cursor, entry.playerId);
    }

    cursor = applyCommand(cursor, entry.playerId, command);
    closeIfIdle(cursor);
  }

  if (open) {
    settled.push(settle(open));
  }

  return settled.filter(isKeyBluff);
}
