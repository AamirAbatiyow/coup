# Room lifecycle statechart

This chart follows `src/server/index.ts`. HTTP create/join/spectate allocate seats and sessions. WebSocket `hello` marks an occupant connected. Socket close marks them disconnected and runs `transferHost`. Host-only messages are `start`, `rematch`, `addBot`, and `removeBot`.

```mermaid
stateDiagram-v2
  [*] --> Idle

  Idle --> Lobby: POST /api/rooms\ncreator seated, host assigned,\ncreator not yet connected

  Lobby --> Lobby: join as player\n(seats < 6, not started)
  Lobby --> Lobby: spectate
  Lobby --> Lobby: connect / disconnect\ntransferHost
  Lobby --> Lobby: host addBot / removeBot\n(seats stay in 1..6)
  Lobby --> Playing: host start\nseats in 2..6\nfresh 15-card deal

  Playing --> Playing: connect / disconnect\ntransferHost
  Playing --> Playing: spectate\n(never seated)
  Playing --> Playing: match progress\nchallenge / block windows
  Playing --> GameOver: last influence standing

  GameOver --> GameOver: connect / disconnect\ntransferHost
  GameOver --> GameOver: spectate
  GameOver --> Playing: host rematch\nstartMatch clean reset\nsame code and roster

  Lobby --> Closed: process shutdown
  Playing --> Closed: process shutdown
  GameOver --> Closed: process shutdown
  Closed --> [*]
```

## Host failover

```mermaid
stateDiagram-v2
  [*] --> HostConnected: connected human holds hostId

  HostConnected --> HostConnected: host stays connected
  HostConnected --> Transfer: host disconnects\nor host is a bot / missing
  Transfer --> HostConnected: first connected human\nin seat order becomes host
  Transfer --> HostOffline: no connected human remains\nhostId stays on a human seat
  HostOffline --> HostConnected: a human reconnects\ntransferHost runs
```

## Spectator admission

```mermaid
flowchart TD
  Join["POST /api/rooms/CODE/join"] --> Started{"room.started?"}
  Started -->|yes| Reject["409 join as spectator"]
  Started -->|no| Full{"seats.length >= 6?"}
  Full -->|yes| RejectFull["409 room is full"]
  Full -->|no| Seat["append human seat"]

  Spectate["POST /api/rooms/CODE/spectate"] --> Watch["append spectator\nnever enters seats or turn order"]
```
