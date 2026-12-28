import type { Command, GameState, Role } from "@coup/engine";

function nameOf(names: ReadonlyMap<string, string>, id: string): string {
  return names.get(id) ?? id;
}

function title(role: Role | string): string {
  return role.charAt(0).toUpperCase() + role.slice(1);
}

function actionLine(
  names: ReadonlyMap<string, string>,
  actorId: string,
  command: Command,
): string {
  const who = nameOf(names, actorId);
  switch (command.kind) {
    case "income":
      return `${who} takes Income.`;
    case "foreignAid":
      return `${who} takes Foreign Aid.`;
    case "tax":
      return `${who} claims Duke and takes Tax.`;
    case "exchange":
      return `${who} claims Ambassador and exchanges.`;
    case "coup":
      return `${who} coups ${nameOf(names, command.target)}.`;
    case "assassinate":
      return `${who} claims Assassin and assassinates ${nameOf(names, command.target)}.`;
    case "steal":
      return `${who} claims Captain and steals from ${nameOf(names, command.target)}.`;
    default:
      return `${who} acts.`;
  }
}

export function narrateCommand(
  names: ReadonlyMap<string, string>,
  actorId: string,
  command: Command,
  prev: GameState,
  next: GameState,
): string[] {
  const who = nameOf(names, actorId);
  const lines: string[] = [];
  switch (command.kind) {
    case "income":
    case "foreignAid":
    case "tax":
    case "exchange":
    case "coup":
    case "assassinate":
    case "steal":
      lines.push(actionLine(names, actorId, command));
      break;
    case "challenge":
      lines.push(`${who} challenges.`);
      break;
    case "pass":
      lines.push(`${who} passes.`);
      break;
    case "block":
      lines.push(`${who} blocks as ${title(command.role)}.`);
      break;
    case "prove": {
      const card = prev.players.find((player) => player.id === actorId)?.influences[
        command.influenceIndex
      ];
      lines.push(`${who} proves ${title(card?.role ?? "the claim")}.`);
      break;
    }
    case "concede":
      lines.push(`${who} concedes the challenge.`);
      break;
    case "reveal": {
      const card = prev.players.find((player) => player.id === actorId)?.influences[
        command.influenceIndex
      ];
      lines.push(`${who} reveals ${title(card?.role ?? "a card")}.`);
      break;
    }
    case "returnCards":
      lines.push(`${who} returns two cards to the court.`);
      break;
  }

  for (const player of next.players) {
    const before = prev.players.find((entry) => entry.id === player.id);
    if (!before) {
      continue;
    }
    if (before.influences.length > 0 && player.influences.length === 0) {
      lines.push(`${nameOf(names, player.id)} is out.`);
    }
  }

  if (next.phase.kind === "gameOver" && prev.phase.kind !== "gameOver") {
    lines.push(`${nameOf(names, next.phase.winner)} wins.`);
  }
  return lines;
}

export function phaseLabel(state: GameState | null, names: ReadonlyMap<string, string>): string {
  if (!state) {
    return "Lobby";
  }
  const phase = state.phase;
  switch (phase.kind) {
    case "awaitAction":
      return `${nameOf(names, phase.actor)} to act`;
    case "awaitActionChallenge":
      return `Challenge ${nameOf(names, phase.actor)}'s ${title(phase.claimedRole)}?`;
    case "awaitProve":
      return `${nameOf(names, phase.claimant)} must prove ${title(phase.claimedRole)} or concede`;
    case "awaitBlock":
      return `Block ${nameOf(names, phase.actor)}'s action?`;
    case "awaitBlockChallenge":
      return `Challenge ${nameOf(names, phase.blocker)}'s ${title(phase.claimedRole)} block?`;
    case "awaitLoseInfluence":
      return `${nameOf(names, phase.player)} must reveal a card`;
    case "awaitExchange":
      return `${nameOf(names, phase.actor)} is exchanging`;
    case "gameOver":
      return `${nameOf(names, phase.winner)} wins`;
  }
}
