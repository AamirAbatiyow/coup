import { applyEvents } from "./apply.js";
import type { Command } from "./commands.js";
import { shuffledDeck } from "./deck.js";
import {
  actionCost,
  claimedCharacter,
  findHiddenCard,
  getPlayer,
  hiddenInfluences,
  isBlockable,
  isEliminated,
  isValidName,
  livingPlayers,
  nextLivingActor,
  normalizeName,
  playerHasCharacter,
  requirePlayer,
} from "./helpers.js";
import { shuffle } from "./rng.js";
import type {
  ActiveState,
  ApplyResult,
  BlockKind,
  Card,
  ChallengeSubject,
  Character,
  Continuation,
  DeclaredAction,
  DomainEvent,
  GameState,
  InfluenceLossReason,
  LobbyState,
  PlayerId,
  Rejection,
  RejectionCode,
  SeatedPlayer,
} from "./types.js";

function reject(code: RejectionCode, message: string): ApplyResult {
  return { ok: false, rejection: { code, message } };
}

function succeed(state: GameState, events: DomainEvent[]): ApplyResult {
  return { ok: true, state: applyEvents(state, events), events };
}

export function createLobby(gameId: string): LobbyState {
  return {
    status: "lobby",
    gameId,
    version: 0,
    hostId: null,
    players: [],
    log: [],
  };
}

function log(text: string): DomainEvent {
  return { type: "log", text };
}

function playerName(state: GameState, playerId: PlayerId): string {
  const player = state.players.find((entry) => entry.id === playerId);
  return player?.name ?? playerId;
}

function actionLabel(action: DeclaredAction): string {
  switch (action.kind) {
    case "income":
      return "Income";
    case "foreign_aid":
      return "Foreign Aid";
    case "coup":
      return "Coup";
    case "tax":
      return "Tax (Duke)";
    case "assassinate":
      return "Assassinate (Assassin)";
    case "steal":
      return "Steal (Captain)";
    case "exchange":
      return "Exchange (Ambassador)";
  }
}

function blockClaim(kind: BlockKind): Character {
  switch (kind) {
    case "duke":
      return "Duke";
    case "contessa":
      return "Contessa";
    case "captain":
      return "Captain";
    case "ambassador":
      return "Ambassador";
  }
}

function allowedBlocksFor(action: DeclaredAction): BlockKind[] {
  switch (action.kind) {
    case "foreign_aid":
      return ["duke"];
    case "assassinate":
      return ["contessa"];
    case "steal":
      return ["captain", "ambassador"];
    default:
      return [];
  }
}

function eligibleBlockers(
  state: ActiveState,
  actorId: PlayerId,
  action: DeclaredAction,
): PlayerId[] {
  const living = livingPlayers(state).map((player) => player.id);
  if (action.kind === "foreign_aid") {
    return living.filter((id) => id !== actorId);
  }
  if (action.kind === "assassinate" || action.kind === "steal") {
    const target = requirePlayer(state, action.targetId);
    if (isEliminated(target)) {
      return [];
    }
    return [action.targetId];
  }
  return [];
}

function pendingChallengers(
  state: ActiveState,
  claimantId: PlayerId,
): PlayerId[] {
  return livingPlayers(state)
    .map((player) => player.id)
    .filter((id) => id !== claimantId);
}

function dealGame(
  lobbyPlayers: readonly { id: PlayerId; name: string; connected: boolean }[],
  seed: number,
): {
  seed: number;
  rng: number;
  seating: PlayerId[];
  players: SeatedPlayer[];
  deck: Card[];
  firstActorId: PlayerId;
} {
  const shuffled = shuffledDeck(seed);
  const deck = [...shuffled.deck];
  const seating = lobbyPlayers.map((player) => player.id);
  const twoPlayer = lobbyPlayers.length === 2;
  const players: SeatedPlayer[] = lobbyPlayers.map((player, index) => {
    const first = deck.shift();
    const second = deck.shift();
    if (!first || !second) {
      throw new Error("Deck underflow while dealing");
    }
    const coins = twoPlayer && index === 0 ? 1 : 2;
    return {
      id: player.id,
      name: player.name,
      connected: player.connected,
      coins,
      influences: [
        { card: first, revealed: false },
        { card: second, revealed: false },
      ],
    };
  });
  return {
    seed: seed >>> 0,
    rng: shuffled.rng,
    seating,
    players,
    deck,
    firstActorId: seating[0]!,
  };
}

function coinsEvent(
  player: SeatedPlayer,
  delta: number,
): DomainEvent {
  return {
    type: "coins_changed",
    playerId: player.id,
    delta,
    coins: player.coins + delta,
  };
}

function checkWinnerEvents(state: ActiveState): DomainEvent[] {
  const living = livingPlayers(state);
  if (living.length === 1) {
    const winner = living[0]!;
    return [
      { type: "game_over", winnerId: winner.id },
      log(`${winner.name} wins.`),
    ];
  }
  return [];
}

function endTurnEvents(state: ActiveState, fromPlayerId: PlayerId): DomainEvent[] {
  const winnerEvents = checkWinnerEvents(state);
  if (winnerEvents.length > 0) {
    return winnerEvents;
  }
  const nextActor = nextLivingActor(state, fromPlayerId);
  return [
    {
      type: "turn_advanced",
      actorId: nextActor,
      turnNumber: state.turnNumber + 1,
    },
    log(`${playerName(state, nextActor)}'s turn.`),
  ];
}

function loseInfluenceEvents(
  state: ActiveState,
  playerId: PlayerId,
  reason: InfluenceLossReason,
  continuation: Continuation,
): DomainEvent[] {
  const player = requirePlayer(state, playerId);
  if (isEliminated(player)) {
    return continueEvents(state, continuation);
  }
  const hidden = hiddenInfluences(player);
  if (hidden.length === 1) {
    const only = hidden[0]!;
    const events: DomainEvent[] = [
      {
        type: "influence_revealed",
        playerId,
        cardId: only.card.id,
        character: only.card.character,
        reason,
      },
      log(`${player.name} reveals ${only.card.character} and is eliminated.`),
      {
        type: "player_eliminated",
        playerId,
        coinsReturned: player.coins,
      },
    ];
    if (player.coins > 0) {
      events.push(log(`${player.name} returns ${player.coins} coins to the treasury.`));
    }
    const after = applyEvents(state, events) as ActiveState;
    return [...events, ...continueEvents(after, continuation)];
  }
  return [
    {
      type: "influence_loss_required",
      playerId,
      reason,
      continuation,
    },
    log(`${player.name} must choose an influence to lose.`),
  ];
}

function continueEvents(
  state: ActiveState,
  continuation: Continuation,
): DomainEvent[] {
  const winnerEvents = checkWinnerEvents(state);
  if (winnerEvents.length > 0) {
    return winnerEvents;
  }
  switch (continuation.type) {
    case "end_turn":
      return endTurnEvents(state, continuation.actorId);
    case "open_block_window":
      return openBlockWindowEvents(
        state,
        continuation.actorId,
        continuation.action,
        continuation.coinsPaid,
      );
    case "resolve_action":
      return resolveActionEvents(
        state,
        continuation.actorId,
        continuation.action,
        continuation.coinsPaid,
      );
    case "after_successful_block":
      return endTurnEvents(state, continuation.actorId);
  }
}

function openChallengeWindowEvents(
  state: ActiveState,
  subject: ChallengeSubject,
): DomainEvent[] {
  const pending = pendingChallengers(state, subject.claimantId);
  if (pending.length === 0) {
    return afterChallengeWindowEvents(state, subject);
  }
  return [
    {
      type: "challenge_window_opened",
      subject,
      pendingPlayerIds: pending,
    },
    log(
      subject.kind === "action"
        ? `${playerName(state, subject.claimantId)} claims ${subject.claimed}. Challenge or pass.`
        : `${playerName(state, subject.claimantId)} claims ${subject.claimed} to block. Challenge or pass.`,
    ),
  ];
}

function afterChallengeWindowEvents(
  state: ActiveState,
  subject: ChallengeSubject,
): DomainEvent[] {
  if (subject.kind === "action") {
    if (isBlockable(subject.action)) {
      return openBlockWindowEvents(
        state,
        subject.actorId,
        subject.action,
        subject.coinsPaid,
      );
    }
    return resolveActionEvents(
      state,
      subject.actorId,
      subject.action,
      subject.coinsPaid,
    );
  }
  return [
    { type: "action_blocked", actorId: subject.actorId },
    log(`${playerName(state, subject.actorId)}'s action is blocked.`),
    ...endTurnEvents(state, subject.actorId),
  ];
}

function openBlockWindowEvents(
  state: ActiveState,
  actorId: PlayerId,
  action: DeclaredAction,
  coinsPaid: number,
): DomainEvent[] {
  const eligible = eligibleBlockers(state, actorId, action);
  if (eligible.length === 0) {
    return resolveActionEvents(state, actorId, action, coinsPaid);
  }
  const pending = eligible;
  return [
    {
      type: "block_window_opened",
      actorId,
      action,
      coinsPaid,
      eligibleBlockerIds: eligible,
      allowedBlocks: allowedBlocksFor(action),
      pendingPlayerIds: pending,
    },
    log(
      action.kind === "foreign_aid"
        ? `Foreign Aid can be blocked by Duke. Block or pass.`
        : `${playerName(state, eligible[0]!)} may block or pass.`,
    ),
  ];
}

function resolveActionEvents(
  state: ActiveState,
  actorId: PlayerId,
  action: DeclaredAction,
  _coinsPaid: number,
): DomainEvent[] {
  const actor = requirePlayer(state, actorId);
  const events: DomainEvent[] = [
    { type: "action_resolved", actorId, action },
  ];

  switch (action.kind) {
    case "income": {
      events.push(coinsEvent(actor, 1));
      events.push(log(`${actor.name} takes Income (+1).`));
      const after = applyEvents(state, events) as ActiveState;
      return [...events, ...endTurnEvents(after, actorId)];
    }
    case "foreign_aid": {
      events.push(coinsEvent(actor, 2));
      events.push(log(`${actor.name} takes Foreign Aid (+2).`));
      const after = applyEvents(state, events) as ActiveState;
      return [...events, ...endTurnEvents(after, actorId)];
    }
    case "tax": {
      events.push(coinsEvent(actor, 3));
      events.push(log(`${actor.name} takes Tax (+3).`));
      const after = applyEvents(state, events) as ActiveState;
      return [...events, ...endTurnEvents(after, actorId)];
    }
    case "coup": {
      events.push(log(`${actor.name} coups ${playerName(state, action.targetId)}.`));
      const after = applyEvents(state, events) as ActiveState;
      return [
        ...events,
        ...loseInfluenceEvents(after, action.targetId, "coup", {
          type: "end_turn",
          actorId,
        }),
      ];
    }
    case "assassinate": {
      const target = requirePlayer(state, action.targetId);
      if (isEliminated(target)) {
        events.push(
          log(`${actor.name}'s assassination fizzles; ${target.name} is already out.`),
        );
        const after = applyEvents(state, events) as ActiveState;
        return [...events, ...endTurnEvents(after, actorId)];
      }
      events.push(
        log(`${actor.name} assassinates ${playerName(state, action.targetId)}.`),
      );
      const after = applyEvents(state, events) as ActiveState;
      return [
        ...events,
        ...loseInfluenceEvents(after, action.targetId, "assassinate", {
          type: "end_turn",
          actorId,
        }),
      ];
    }
    case "steal": {
      const target = requirePlayer(state, action.targetId);
      if (isEliminated(target)) {
        events.push(log(`${actor.name}'s steal fizzles; ${target.name} is already out.`));
        const after = applyEvents(state, events) as ActiveState;
        return [...events, ...endTurnEvents(after, actorId)];
      }
      const amount = Math.min(2, target.coins);
      events.push({
        type: "coins_stolen",
        actorId,
        targetId: action.targetId,
        amount,
      });
      events.push(
        log(`${actor.name} steals ${amount} coin${amount === 1 ? "" : "s"} from ${target.name}.`),
      );
      const after = applyEvents(state, events) as ActiveState;
      return [...events, ...endTurnEvents(after, actorId)];
    }
    case "exchange": {
      const drawnA = state.deck[0];
      const drawnB = state.deck[1];
      if (!drawnA || !drawnB) {
        throw new Error("Deck underflow during exchange");
      }
      const remaining = state.deck.slice(2);
      events.push({
        type: "exchange_drawn",
        playerId: actorId,
        drawn: [drawnA, drawnB],
        deck: remaining,
      });
      events.push(log(`${actor.name} draws 2 cards for Exchange.`));
      return events;
    }
  }
}

function proveAndReplaceEvents(
  state: ActiveState,
  claimantId: PlayerId,
  claimed: Character,
): { events: DomainEvent[]; state: ActiveState } {
  const player = requirePlayer(state, claimantId);
  const shown = findHiddenCard(player, claimed);
  if (!shown) {
    throw new Error("Tried to prove a missing character");
  }
  const returnedDeck = [...state.deck, shown];
  const shuffled = shuffle(returnedDeck, state.rng);
  const drawn = shuffled.items[0];
  if (!drawn) {
    throw new Error("Deck underflow after challenge proof");
  }
  const remaining = shuffled.items.slice(1);
  const events: DomainEvent[] = [
    {
      type: "challenge_won_by_claimant",
      claimantId,
      challengerId: "",
      claimed,
      returnedCardId: shown.id,
      drawnCard: drawn,
      rng: shuffled.rng,
      deck: remaining,
    },
    log(`${player.name} reveals ${claimed}, returns it, and draws a replacement.`),
  ];
  return { events, state: applyEvents(state, events) as ActiveState };
}

function refundIfNeeded(
  state: ActiveState,
  actorId: PlayerId,
  coinsPaid: number,
): DomainEvent[] {
  if (coinsPaid <= 0) {
    return [];
  }
  const actor = requirePlayer(state, actorId);
  return [
    coinsEvent(actor, coinsPaid),
    log(`${actor.name} is refunded ${coinsPaid} coins.`),
  ];
}

function resolveChallenge(
  state: ActiveState,
  challengerId: PlayerId,
  subject: ChallengeSubject,
): DomainEvent[] {
  const events: DomainEvent[] = [
    {
      type: "challenge_declared",
      challengerId,
      claimantId: subject.claimantId,
      claimed: subject.claimed,
    },
    log(
      `${playerName(state, challengerId)} challenges ${playerName(state, subject.claimantId)}'s ${subject.claimed}.`,
    ),
  ];
  let current = applyEvents(state, events) as ActiveState;
  const claimant = requirePlayer(current, subject.claimantId);
  const truthful = playerHasCharacter(claimant, subject.claimed);

  if (truthful) {
    const proved = proveAndReplaceEvents(current, subject.claimantId, subject.claimed);
    const provedEvent = proved.events[0];
    if (provedEvent && provedEvent.type === "challenge_won_by_claimant") {
      proved.events[0] = { ...provedEvent, challengerId };
    }
    events.push(...proved.events);
    current = proved.state;
    const continuation: Continuation =
      subject.kind === "action"
        ? isBlockable(subject.action)
          ? {
              type: "open_block_window",
              actorId: subject.actorId,
              action: subject.action,
              coinsPaid: subject.coinsPaid,
            }
          : {
              type: "resolve_action",
              actorId: subject.actorId,
              action: subject.action,
              coinsPaid: subject.coinsPaid,
            }
        : { type: "after_successful_block", actorId: subject.actorId };
    events.push(
      ...loseInfluenceEvents(current, challengerId, "lost_challenge", continuation),
    );
    return events;
  }

  events.push({
    type: "challenge_won_by_challenger",
    claimantId: subject.claimantId,
    challengerId,
    claimed: subject.claimed,
  });
  events.push(
    log(`${playerName(current, subject.claimantId)} cannot show ${subject.claimed}.`),
  );
  current = applyEvents(state, events) as ActiveState;

  if (subject.kind === "action") {
    const refund = refundIfNeeded(current, subject.actorId, subject.coinsPaid);
    events.push(...refund);
    current = applyEvents(state, events) as ActiveState;
    const continuation: Continuation = {
      type: "end_turn",
      actorId: subject.actorId,
    };
    events.push(
      ...loseInfluenceEvents(
        current,
        subject.claimantId,
        "failed_challenge",
        continuation,
      ),
    );
    return events;
  }

  const continuation: Continuation = {
    type: "resolve_action",
    actorId: subject.actorId,
    action: subject.action,
    coinsPaid: subject.coinsPaid,
  };
  events.push(
    ...loseInfluenceEvents(
      current,
      subject.claimantId,
      "failed_challenge",
      continuation,
    ),
  );
  return events;
}

function validateTarget(
  state: ActiveState,
  actorId: PlayerId,
  targetId: PlayerId,
): Rejection | null {
  if (targetId === actorId) {
    return { code: "invalid_target", message: "You cannot target yourself." };
  }
  const target = getPlayer(state, targetId);
  if (!target) {
    return { code: "invalid_target", message: "Unknown target." };
  }
  if (isEliminated(target)) {
    return { code: "invalid_target", message: "That player is already eliminated." };
  }
  return null;
}

function startFromPlayers(
  state: GameState,
  seed: number,
  rematch: boolean,
): ApplyResult {
  const dealt = dealGame(state.players, seed);
  const startEvent: DomainEvent = rematch
    ? { type: "rematch_started", ...dealt }
    : { type: "game_started", ...dealt };
  const events: DomainEvent[] = [
    startEvent,
    log(
      rematch
        ? `Rematch started. ${playerName({ ...state, players: dealt.players } as GameState, dealt.firstActorId)} goes first.`
        : `Game started. ${dealt.players[0]!.name} goes first.`,
    ),
  ];
  if (dealt.players.length === 2) {
    events.push(log(`${dealt.players[0]!.name} starts with 1 coin (two-player rule).`));
  }
  return succeed(state, events);
}

export function applyCommand(state: GameState, command: Command): ApplyResult {
  switch (command.type) {
    case "join": {
      if (state.status !== "lobby") {
        return reject("game_in_progress", "The game has already started.");
      }
      const name = normalizeName(command.name);
      if (!isValidName(name)) {
        return reject("invalid_name", "Name must be 1–20 characters.");
      }
      if (state.players.some((player) => player.id === command.playerId)) {
        return reject("duplicate_player", "Player already joined.");
      }
      if (
        state.players.some(
          (player) => player.name.toLowerCase() === name.toLowerCase(),
        )
      ) {
        return reject("name_taken", "That name is already taken.");
      }
      if (state.players.length >= 6) {
        return reject("too_many_players", "Rooms hold at most 6 players.");
      }
      return succeed(state, [
        { type: "player_joined", playerId: command.playerId, name },
        log(`${name} joined.`),
      ]);
    }
    case "set_connected": {
      const player = state.players.find((entry) => entry.id === command.playerId);
      if (!player) {
        return reject("unknown_player", "Unknown player.");
      }
      if (player.connected === command.connected) {
        return succeed(state, []);
      }
      const events: DomainEvent[] = [
        {
          type: "player_connection_changed",
          playerId: command.playerId,
          connected: command.connected,
        },
        log(
          command.connected
            ? `${player.name} reconnected.`
            : `${player.name} disconnected.`,
        ),
      ];
      if (
        state.status === "lobby" &&
        !command.connected &&
        state.hostId === command.playerId
      ) {
        const nextHost = state.players.find(
          (entry) => entry.id !== command.playerId && entry.connected,
        );
        if (nextHost) {
          events.push({ type: "host_changed", hostId: nextHost.id });
          events.push(log(`${nextHost.name} is now host.`));
        }
      }
      return succeed(state, events);
    }
    case "start_game": {
      if (state.status !== "lobby") {
        return reject("wrong_phase", "The game is already underway.");
      }
      if (state.hostId !== command.actorId) {
        return reject("not_host", "Only the host can start the game.");
      }
      if (state.players.length < 2) {
        return reject("not_enough_players", "Need at least 2 players.");
      }
      if (state.players.length > 6) {
        return reject("too_many_players", "Rooms hold at most 6 players.");
      }
      return startFromPlayers(state, command.seed, false);
    }
    case "declare_action": {
      if (state.status !== "playing" || state.phase.type !== "awaiting_action") {
        return reject("wrong_phase", "It is not time to declare an action.");
      }
      if (state.phase.actorId !== command.actorId) {
        return reject("not_your_turn", "It is not your turn.");
      }
      const actor = requirePlayer(state, command.actorId);
      if (isEliminated(actor)) {
        return reject("not_eligible", "Eliminated players cannot act.");
      }
      if (actor.coins >= 10 && command.action.kind !== "coup") {
        return reject("must_coup", "With 10 or more coins you must Coup.");
      }
      const cost = actionCost(command.action);
      if (actor.coins < cost) {
        return reject("cannot_afford", "You cannot afford that action.");
      }
      if (
        command.action.kind === "coup" ||
        command.action.kind === "assassinate" ||
        command.action.kind === "steal"
      ) {
        const targetError = validateTarget(
          state,
          command.actorId,
          command.action.targetId,
        );
        if (targetError) {
          return { ok: false, rejection: targetError };
        }
      }

      const claimed = claimedCharacter(command.action);
      const events: DomainEvent[] = [];
      if (cost > 0) {
        events.push(coinsEvent(actor, -cost));
      }
      events.push({
        type: "action_declared",
        actorId: actor.id,
        action: command.action,
        claimed,
        coinsPaid: cost,
      });
      const targetText =
        command.action.kind === "coup" ||
        command.action.kind === "assassinate" ||
        command.action.kind === "steal"
          ? ` targeting ${playerName(state, command.action.targetId)}`
          : "";
      events.push(
        log(`${actor.name} declares ${actionLabel(command.action)}${targetText}.`),
      );

      let current = applyEvents(state, events) as ActiveState;

      if (command.action.kind === "income") {
        events.push(...resolveActionEvents(current, actor.id, command.action, 0));
        return succeed(state, events);
      }
      if (command.action.kind === "coup") {
        events.push(...resolveActionEvents(current, actor.id, command.action, 7));
        return succeed(state, events);
      }
      if (command.action.kind === "foreign_aid") {
        events.push(
          ...openBlockWindowEvents(current, actor.id, command.action, 0),
        );
        return succeed(state, events);
      }
      if (!claimed) {
        return reject("invalid_command", "Character action missing claim.");
      }
      events.push(
        ...openChallengeWindowEvents(current, {
          kind: "action",
          claimantId: actor.id,
          claimed,
          actorId: actor.id,
          action: command.action,
          coinsPaid: cost,
        }),
      );
      return succeed(state, events);
    }
    case "pass": {
      if (state.status !== "playing") {
        return reject("wrong_phase", "Nothing to pass.");
      }
      if (state.phase.type === "challenge_window") {
        if (state.phase.passedPlayerIds.includes(command.actorId)) {
          return succeed(state, []);
        }
        if (!state.phase.pendingPlayerIds.includes(command.actorId)) {
          return reject("not_eligible", "You cannot pass in this window.");
        }
        const events: DomainEvent[] = [
          {
            type: "player_passed",
            playerId: command.actorId,
            window: "challenge",
          },
          log(`${playerName(state, command.actorId)} passes.`),
        ];
        const current = applyEvents(state, events) as ActiveState;
        if (
          current.phase.type === "challenge_window" &&
          current.phase.pendingPlayerIds.length === 0
        ) {
          events.push(...afterChallengeWindowEvents(current, current.phase.subject));
        }
        return succeed(state, events);
      }
      if (state.phase.type === "block_window") {
        if (state.phase.passedPlayerIds.includes(command.actorId)) {
          return succeed(state, []);
        }
        if (!state.phase.pendingPlayerIds.includes(command.actorId)) {
          return reject("not_eligible", "You cannot pass in this window.");
        }
        const events: DomainEvent[] = [
          {
            type: "player_passed",
            playerId: command.actorId,
            window: "block",
          },
          log(`${playerName(state, command.actorId)} does not block.`),
        ];
        const current = applyEvents(state, events) as ActiveState;
        if (
          current.phase.type === "block_window" &&
          current.phase.pendingPlayerIds.length === 0
        ) {
          events.push(
            ...resolveActionEvents(
              current,
              current.phase.actorId,
              current.phase.action,
              current.phase.coinsPaid,
            ),
          );
        }
        return succeed(state, events);
      }
      return reject("wrong_phase", "Nothing to pass.");
    }
    case "challenge": {
      if (state.status !== "playing" || state.phase.type !== "challenge_window") {
        return reject("wrong_phase", "There is nothing to challenge.");
      }
      if (!state.phase.pendingPlayerIds.includes(command.actorId) &&
          !state.phase.passedPlayerIds.includes(command.actorId)) {
        return reject("not_eligible", "You cannot challenge this claim.");
      }
      if (state.phase.subject.claimantId === command.actorId) {
        return reject("not_eligible", "You cannot challenge yourself.");
      }
      const actor = getPlayer(state, command.actorId);
      if (!actor || isEliminated(actor)) {
        return reject("not_eligible", "Eliminated players cannot challenge.");
      }
      return succeed(
        state,
        resolveChallenge(state, command.actorId, state.phase.subject),
      );
    }
    case "block": {
      if (state.status !== "playing" || state.phase.type !== "block_window") {
        return reject("wrong_phase", "There is nothing to block.");
      }
      if (!state.phase.eligibleBlockerIds.includes(command.actorId)) {
        return reject("not_eligible", "You cannot block this action.");
      }
      if (!state.phase.allowedBlocks.includes(command.blockKind)) {
        return reject("invalid_block", "That block is not legal for this action.");
      }
      const claimed = blockClaim(command.blockKind);
      const events: DomainEvent[] = [
        {
          type: "block_declared",
          blockerId: command.actorId,
          blockKind: command.blockKind,
          claimed,
        },
        log(
          `${playerName(state, command.actorId)} blocks, claiming ${claimed}.`,
        ),
      ];
      const current = applyEvents(state, events) as ActiveState;
      events.push(
        ...openChallengeWindowEvents(current, {
          kind: "block",
          claimantId: command.actorId,
          claimed,
          actorId: state.phase.actorId,
          action: state.phase.action,
          coinsPaid: state.phase.coinsPaid,
          blockKind: command.blockKind,
        }),
      );
      return succeed(state, events);
    }
    case "reveal_influence": {
      if (
        state.status !== "playing" ||
        state.phase.type !== "awaiting_influence_loss"
      ) {
        return reject("wrong_phase", "You do not need to reveal a card.");
      }
      if (state.phase.playerId !== command.actorId) {
        return reject("not_eligible", "It is not your influence to lose.");
      }
      const player = requirePlayer(state, command.actorId);
      const chosen = player.influences.find(
        (influence) =>
          influence.card.id === command.cardId && !influence.revealed,
      );
      if (!chosen) {
        return reject("invalid_card", "Choose one of your face-down cards.");
      }
      const events: DomainEvent[] = [
        {
          type: "influence_revealed",
          playerId: player.id,
          cardId: chosen.card.id,
          character: chosen.card.character,
          reason: state.phase.reason,
        },
        log(`${player.name} reveals ${chosen.card.character}.`),
      ];
      let current = applyEvents(state, events) as ActiveState;
      const updated = requirePlayer(current, player.id);
      if (isEliminated(updated)) {
        events.push({
          type: "player_eliminated",
          playerId: player.id,
          coinsReturned: updated.coins,
        });
        events.push(log(`${player.name} is eliminated.`));
        if (updated.coins > 0) {
          events.push(
            log(`${player.name} returns ${updated.coins} coins to the treasury.`),
          );
        }
        current = applyEvents(state, events) as ActiveState;
      }
      events.push(
        ...continueEvents(current, state.phase.continuation),
      );
      return succeed(state, events);
    }
    case "complete_exchange": {
      if (state.status !== "playing" || state.phase.type !== "awaiting_exchange") {
        return reject("wrong_phase", "You are not exchanging cards.");
      }
      if (state.phase.playerId !== command.actorId) {
        return reject("not_eligible", "It is not your exchange.");
      }
      const player = requirePlayer(state, command.actorId);
      const hidden = hiddenInfluences(player).map((influence) => influence.card);
      const pool = [...hidden, ...state.phase.drawn];
      const uniqueReturns = [...new Set(command.returnCardIds)];
      if (uniqueReturns.length !== 2 || command.returnCardIds.length !== 2) {
        return reject("invalid_exchange", "Return exactly 2 cards.");
      }
      const returned: Card[] = [];
      for (const cardId of uniqueReturns) {
        const card = pool.find((entry) => entry.id === cardId);
        if (!card) {
          return reject("invalid_exchange", "You can only return held cards.");
        }
        returned.push(card);
      }
      const kept = pool.filter((card) => !uniqueReturns.includes(card.id));
      if (kept.length !== state.phase.keepCount) {
        return reject("invalid_exchange", "Keep the correct number of cards.");
      }
      const shuffled = shuffle([...state.deck, ...returned], state.rng);
      const events: DomainEvent[] = [
        {
          type: "exchange_completed",
          playerId: player.id,
          kept,
          returned,
          deck: shuffled.items,
          rng: shuffled.rng,
        },
        log(`${player.name} finishes Exchange and returns 2 cards.`),
      ];
      const current = applyEvents(state, events) as ActiveState;
      events.push(...endTurnEvents(current, player.id));
      return succeed(state, events);
    }
    case "rematch": {
      if (state.status !== "finished") {
        return reject("wrong_phase", "Rematch is only available after a game.");
      }
      if (state.hostId !== command.actorId) {
        const host = state.players.find((player) => player.id === state.hostId);
        if (host?.connected) {
          return reject("not_host", "Only the host can start a rematch.");
        }
      }
      return startFromPlayers(state, command.seed, true);
    }
    default: {
      const exhaustive: never = command;
      return reject(
        "invalid_command",
        `Unknown command ${(exhaustive as Command).type}`,
      );
    }
  }
}

export function replayCommands(
  initial: GameState,
  commands: readonly Command[],
): { state: GameState; events: DomainEvent[] } {
  let state = initial;
  const events: DomainEvent[] = [];
  for (const command of commands) {
    const result = applyCommand(state, command);
    if (!result.ok) {
      throw new Error(
        `Replay failed on ${command.type}: ${result.rejection.message}`,
      );
    }
    state = result.state;
    events.push(...result.events);
  }
  return { state, events };
}
