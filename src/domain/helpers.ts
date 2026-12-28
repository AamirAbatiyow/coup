import type {
  ActiveState,
  Card,
  Character,
  DeclaredAction,
  Influence,
  PlayerId,
  SeatedPlayer,
} from "./types.js";

export function assertNever(value: never, message: string): never {
  throw new Error(`${message}: ${JSON.stringify(value)}`);
}

export function livingPlayers(state: ActiveState): SeatedPlayer[] {
  return state.players.filter((player) => !isEliminated(player));
}

export function isEliminated(player: SeatedPlayer): boolean {
  return player.influences.every((influence) => influence.revealed);
}

export function hiddenInfluences(player: SeatedPlayer): Influence[] {
  return player.influences.filter((influence) => !influence.revealed);
}

export function getPlayer(
  state: ActiveState,
  playerId: PlayerId,
): SeatedPlayer | undefined {
  return state.players.find((player) => player.id === playerId);
}

export function requirePlayer(state: ActiveState, playerId: PlayerId): SeatedPlayer {
  const player = getPlayer(state, playerId);
  if (!player) {
    throw new Error(`Unknown player ${playerId}`);
  }
  return player;
}

export function replacePlayer(
  players: readonly SeatedPlayer[],
  next: SeatedPlayer,
): SeatedPlayer[] {
  return players.map((player) => (player.id === next.id ? next : player));
}

export function claimedCharacter(action: DeclaredAction): Character | null {
  switch (action.kind) {
    case "income":
    case "foreign_aid":
    case "coup":
      return null;
    case "tax":
      return "Duke";
    case "assassinate":
      return "Assassin";
    case "steal":
      return "Captain";
    case "exchange":
      return "Ambassador";
    default:
      return assertNever(action, "Unknown action");
  }
}

export function actionCost(action: DeclaredAction): number {
  switch (action.kind) {
    case "coup":
      return 7;
    case "assassinate":
      return 3;
    default:
      return 0;
  }
}

export function isBlockable(action: DeclaredAction): boolean {
  return (
    action.kind === "foreign_aid" ||
    action.kind === "assassinate" ||
    action.kind === "steal"
  );
}

export function playerHasCharacter(
  player: SeatedPlayer,
  character: Character,
): boolean {
  return hiddenInfluences(player).some(
    (influence) => influence.card.character === character,
  );
}

export function findHiddenCard(
  player: SeatedPlayer,
  character: Character,
): Card | undefined {
  return hiddenInfluences(player).find(
    (influence) => influence.card.character === character,
  )?.card;
}

export function nextLivingActor(
  state: ActiveState,
  fromPlayerId: PlayerId,
): PlayerId {
  const order = state.seating;
  const start = order.indexOf(fromPlayerId);
  for (let step = 1; step <= order.length; step += 1) {
    const candidateId = order[(start + step) % order.length]!;
    const candidate = requirePlayer(state, candidateId);
    if (!isEliminated(candidate)) {
      return candidateId;
    }
  }
  return fromPlayerId;
}

export function normalizeName(name: string): string {
  return name.trim().replace(/\s+/g, " ");
}

export function isValidName(name: string): boolean {
  return name.length >= 1 && name.length <= 20;
}
