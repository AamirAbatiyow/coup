import { replacePlayer, requirePlayer } from "./helpers.js";
import type {
  ActiveState,
  DomainEvent,
  GameState,
  Influence,
  LobbyState,
  Phase,
  SeatedPlayer,
} from "./types.js";

function bump<T extends GameState>(state: T, event: DomainEvent): T {
  const log =
    event.type === "log"
      ? [...state.log, { version: state.version + 1, text: event.text }]
      : state.log;
  return { ...state, version: state.version + 1, log };
}

function asActive(state: GameState): ActiveState {
  if (state.status === "lobby") {
    throw new Error("Expected active game state");
  }
  return state;
}

function asLobby(state: GameState): LobbyState {
  if (state.status !== "lobby") {
    throw new Error("Expected lobby state");
  }
  return state;
}

function withPhase(state: ActiveState, phase: ActiveState["phase"]): ActiveState {
  return { ...state, phase };
}

function mapInfluence(
  player: SeatedPlayer,
  cardId: string,
  update: (influence: Influence) => Influence,
): SeatedPlayer {
  const influences = player.influences.map((influence) =>
    influence.card.id === cardId ? update(influence) : influence,
  ) as unknown as readonly [Influence, Influence];
  return { ...player, influences };
}

export function applyEvent(state: GameState, event: DomainEvent): GameState {
  switch (event.type) {
    case "player_joined": {
      const lobby = asLobby(state);
      return bump(
        {
          ...lobby,
          hostId: lobby.hostId ?? event.playerId,
          players: [
            ...lobby.players,
            { id: event.playerId, name: event.name, connected: true },
          ],
        },
        event,
      );
    }
    case "player_connection_changed": {
      if (state.status === "lobby") {
        return bump(
          {
            ...state,
            players: state.players.map((player) =>
              player.id === event.playerId
                ? { ...player, connected: event.connected }
                : player,
            ),
          },
          event,
        );
      }
      return bump(
        {
          ...state,
          players: state.players.map((player) =>
            player.id === event.playerId
              ? { ...player, connected: event.connected }
              : player,
          ),
        },
        event,
      );
    }
    case "host_changed": {
      return bump({ ...state, hostId: event.hostId }, event);
    }
    case "game_started":
    case "rematch_started": {
      const hostId = state.hostId;
      if (!hostId) {
        throw new Error("Cannot start without a host");
      }
      const next: ActiveState = {
        status: "playing",
        gameId: state.gameId,
        version: state.version,
        hostId,
        rng: event.rng,
        seed: event.seed,
        players: event.players,
        seating: event.seating,
        deck: event.deck,
        phase: { type: "awaiting_action", actorId: event.firstActorId },
        turnNumber: 1,
        log: state.log,
      };
      return bump(next, event);
    }
    case "action_declared": {
      return bump(asActive(state), event);
    }
    case "coins_changed": {
      const active = asActive(state);
      const player = requirePlayer(active, event.playerId);
      return bump(
        {
          ...active,
          players: replacePlayer(active.players, {
            ...player,
            coins: event.coins,
          }),
        },
        event,
      );
    }
    case "challenge_window_opened": {
      const active = asActive(state);
      const phase: Phase = {
        type: "challenge_window",
        subject: event.subject,
        pendingPlayerIds: event.pendingPlayerIds,
        passedPlayerIds: [],
      };
      return bump(withPhase(active, phase), event);
    }
    case "block_window_opened": {
      const active = asActive(state);
      return bump(
        withPhase(active, {
          type: "block_window",
          actorId: event.actorId,
          action: event.action,
          coinsPaid: event.coinsPaid,
          eligibleBlockerIds: event.eligibleBlockerIds,
          allowedBlocks: event.allowedBlocks,
          pendingPlayerIds: event.pendingPlayerIds,
          passedPlayerIds: [],
        }),
        event,
      );
    }
    case "player_passed": {
      const active = asActive(state);
      if (active.phase.type === "challenge_window") {
        return bump(
          withPhase(active, {
            ...active.phase,
            pendingPlayerIds: active.phase.pendingPlayerIds.filter(
              (id) => id !== event.playerId,
            ),
            passedPlayerIds: [...active.phase.passedPlayerIds, event.playerId],
          }),
          event,
        );
      }
      if (active.phase.type === "block_window") {
        return bump(
          withPhase(active, {
            ...active.phase,
            pendingPlayerIds: active.phase.pendingPlayerIds.filter(
              (id) => id !== event.playerId,
            ),
            passedPlayerIds: [...active.phase.passedPlayerIds, event.playerId],
          }),
          event,
        );
      }
      throw new Error("Pass applied outside a window");
    }
    case "challenge_declared":
    case "block_declared":
    case "action_blocked":
    case "action_resolved":
    case "challenge_won_by_challenger": {
      return bump(asActive(state), event);
    }
    case "challenge_won_by_claimant": {
      const active = asActive(state);
      const player = requirePlayer(active, event.claimantId);
      const replaced = mapInfluence(player, event.returnedCardId, () => ({
        card: event.drawnCard,
        revealed: false,
      }));
      return bump(
        {
          ...active,
          rng: event.rng,
          deck: event.deck,
          players: replacePlayer(active.players, replaced),
        },
        event,
      );
    }
    case "coins_stolen": {
      const active = asActive(state);
      const actor = requirePlayer(active, event.actorId);
      const target = requirePlayer(active, event.targetId);
      return bump(
        {
          ...active,
          players: replacePlayer(
            replacePlayer(active.players, {
              ...actor,
              coins: actor.coins + event.amount,
            }),
            { ...target, coins: target.coins - event.amount },
          ),
        },
        event,
      );
    }
    case "exchange_drawn": {
      const active = asActive(state);
      const player = requirePlayer(active, event.playerId);
      const keepCount = player.influences.filter((influence) => !influence.revealed)
        .length as 1 | 2;
      return bump(
        {
          ...active,
          deck: event.deck,
          phase: {
            type: "awaiting_exchange",
            playerId: event.playerId,
            drawn: event.drawn,
            keepCount,
          },
        },
        event,
      );
    }
    case "exchange_completed": {
      const active = asActive(state);
      const player = requirePlayer(active, event.playerId);
      const keptHidden = event.kept;
      let keptIndex = 0;
      const influences = player.influences.map((influence) => {
        if (influence.revealed) {
          return influence;
        }
        const card = keptHidden[keptIndex];
        keptIndex += 1;
        if (!card) {
          throw new Error("Exchange keep list shorter than hidden influences");
        }
        return { card, revealed: false };
      }) as unknown as readonly [Influence, Influence];
      return bump(
        {
          ...active,
          rng: event.rng,
          deck: event.deck,
          players: replacePlayer(active.players, { ...player, influences }),
        },
        event,
      );
    }
    case "influence_loss_required": {
      const active = asActive(state);
      return bump(
        withPhase(active, {
          type: "awaiting_influence_loss",
          playerId: event.playerId,
          reason: event.reason,
          continuation: event.continuation,
        }),
        event,
      );
    }
    case "influence_revealed": {
      const active = asActive(state);
      const player = requirePlayer(active, event.playerId);
      return bump(
        {
          ...active,
          players: replacePlayer(
            active.players,
            mapInfluence(player, event.cardId, (influence) => ({
              ...influence,
              revealed: true,
            })),
          ),
        },
        event,
      );
    }
    case "player_eliminated": {
      const active = asActive(state);
      const player = requirePlayer(active, event.playerId);
      return bump(
        {
          ...active,
          players: replacePlayer(active.players, { ...player, coins: 0 }),
        },
        event,
      );
    }
    case "turn_advanced": {
      const active = asActive(state);
      return bump(
        {
          ...active,
          turnNumber: event.turnNumber,
          phase: { type: "awaiting_action", actorId: event.actorId },
        },
        event,
      );
    }
    case "game_over": {
      const active = asActive(state);
      return bump(
        {
          ...active,
          status: "finished",
          phase: { type: "game_over", winnerId: event.winnerId },
        },
        event,
      );
    }
    case "log": {
      return bump(state, event);
    }
    default: {
      const exhaustive: never = event;
      throw new Error(`Unhandled event ${(exhaustive as DomainEvent).type}`);
    }
  }
}

export function applyEvents(
  state: GameState,
  events: readonly DomainEvent[],
): GameState {
  return events.reduce(applyEvent, state);
}

export function replay(initial: GameState, events: readonly DomainEvent[]): GameState {
  return applyEvents(initial, events);
}
