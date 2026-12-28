--------------------------- MODULE RoomLifecycle ---------------------------
(***************************************************************************
  Room lifecycle model for the online Coup server in src/server/index.ts.

  Modeled operations, matching the implementation:
    CreateRoom, JoinHuman, Spectate, Connect, Disconnect,
    AddBot, RemoveBot, Start, Play (abstract match progress),
    Finish, Rematch, TransferHost, Shutdown.

  Game internals are abstracted to coins, influence, a 15-card partition,
  challenge/block windows, and a deal epoch. Seat order, host identity,
  started/phase, and spectator membership follow the server.

  Mutation flags (clean model leaves both FALSE):
    MutateSkipHostTransfer  -- host disconnect does not reassign host
    MutateDirtyRematch      -- rematch reopens Playing without a clean reset
 ***************************************************************************)
EXTENDS Integers, Sequences, FiniteSets, TLC

CONSTANTS
  Humans,
  Bots,
  Watchers,
  MaxSeats,
  MinPlay,
  MaxEpoch,
  RoomCode,
  Creator,
  MutateSkipHostTransfer,
  MutateDirtyRematch

ASSUME /\ Creator \in Humans
       /\ MaxSeats = 6
       /\ MinPlay = 2
       /\ MaxEpoch \in Nat \ {0}
       /\ Humans \cap Bots = {}
       /\ Humans \cap Watchers = {}
       /\ Bots \cap Watchers = {}
       /\ MutateSkipHostTransfer \in BOOLEAN
       /\ MutateDirtyRematch \in BOOLEAN

NoHost == "none"
NoCode == "----"
Ids == Humans \cup Bots
LivePhases == {"Lobby", "Playing", "GameOver"}
Windows == {"none", "challenge", "block", "prove", "exchange", "lose"}

VARIABLES
  phase,
  roomCode,
  seats,
  watchers,
  host,
  started,
  gameEpoch,
  coins,
  influence,
  revealed,
  deckSize,
  deckEpoch,
  cardEpoch,
  window,
  freshDeal,
  rosterAtStart,
  codeAtStart

vars == << phase, roomCode, seats, watchers, host, started, gameEpoch,
          coins, influence, revealed, deckSize, deckEpoch, cardEpoch,
          window, freshDeal, rosterAtStart, codeAtStart >>

-----------------------------------------------------------------------------
\* Helpers

SeatIds == { seats[i].id : i \in DOMAIN seats }

HumanSeatIds ==
  { seats[i].id : i \in { j \in DOMAIN seats : ~seats[j].bot } }

BotSeatIds ==
  { seats[i].id : i \in { j \in DOMAIN seats : seats[j].bot } }

ConnectedHumanIds ==
  { seats[i].id :
      i \in { j \in DOMAIN seats : ~seats[j].bot /\ seats[j].connected } }

WatcherIds == { w.id : w \in watchers }

ConnectedWatcherIds ==
  { w.id : w \in { r \in watchers : r.connected } }

RECURSIVE SeqFromFun(_, _)
SeqFromFun(f, n) ==
  IF n = 0 THEN << >>
  ELSE Append(SeqFromFun(f, n - 1), f[n])

SetSeatConnected(seq, id, flag) ==
  SeqFromFun([i \in DOMAIN seq |->
                IF seq[i].id = id
                THEN [ seq[i] EXCEPT !.connected = flag ]
                ELSE seq[i]],
             Len(seq))

SeatIndex(id) ==
  CHOOSE i \in DOMAIN seats : seats[i].id = id

HostSeatConnected ==
  /\ host \in SeatIds
  /\ LET i == SeatIndex(host)
     IN /\ seats[i].connected
        /\ ~seats[i].bot

ConnectedHumanSeq ==
  SelectSeq(seats, LAMBDA s : ~s.bot /\ s.connected)

\* Matches transferHost() in src/server/index.ts: keep a connected human host;
\* otherwise assign the first connected human in seat order; if none exist,
\* leave hostId unchanged.
NextHost(seq, current) ==
  LET hostIdxs == { i \in DOMAIN seq : seq[i].id = current }
      hostOk == /\ hostIdxs # {}
                /\ LET i == CHOOSE j \in hostIdxs : TRUE
                   IN seq[i].connected /\ ~seq[i].bot
      connected == SelectSeq(seq, LAMBDA s : ~s.bot /\ s.connected)
  IN IF hostOk THEN current
     ELSE IF connected = << >> THEN current
     ELSE Head(connected).id

ApplyHostTransfer(seq, current) ==
  IF MutateSkipHostTransfer THEN current ELSE NextHost(seq, current)

HostIsConnectedHuman ==
  /\ host \in ConnectedHumanIds

StartCoins(n, i) ==
  IF n = 2 /\ i = 1 THEN 1 ELSE 2

ZeroMap == [ id \in Ids |-> 0 ]

UnusedBots == Bots \ BotSeatIds

UnusedHumans == Humans \ HumanSeatIds

UnusedWatchers == Watchers \ WatcherIds

-----------------------------------------------------------------------------
\* Initial state: no room allocated.

Init ==
  /\ phase = "Idle"
  /\ roomCode = NoCode
  /\ seats = << >>
  /\ watchers = {}
  /\ host = NoHost
  /\ started = FALSE
  /\ gameEpoch = 0
  /\ coins = ZeroMap
  /\ influence = ZeroMap
  /\ revealed = ZeroMap
  /\ deckSize = 0
  /\ deckEpoch = 0
  /\ cardEpoch = ZeroMap
  /\ window = "none"
  /\ freshDeal = FALSE
  /\ rosterAtStart = << >>
  /\ codeAtStart = NoCode

-----------------------------------------------------------------------------
\* Deal a fresh match from the current seat roster. Mirrors startMatch() +
\* createGame(): 15-card deck, 2 influence each, published 2-player coin rule.

DealFromSeats ==
  LET n == Len(seats)
      dealt == 2 * n
  IN /\ n >= MinPlay
     /\ n <= MaxSeats
     /\ deckSize' = 15 - dealt
     /\ deckEpoch' = gameEpoch'
     /\ coins' = [ id \in Ids |->
                     IF id \in SeatIds
                     THEN StartCoins(n, SeatIndex(id))
                     ELSE 0 ]
     /\ influence' = [ id \in Ids |-> IF id \in SeatIds THEN 2 ELSE 0 ]
     /\ revealed' = ZeroMap
     /\ cardEpoch' = [ id \in Ids |-> IF id \in SeatIds THEN gameEpoch' ELSE 0 ]
     /\ window' = "none"
     /\ freshDeal' = TRUE
     /\ rosterAtStart' = SeqFromFun([ i \in DOMAIN seats |-> seats[i].id ], n)
     /\ codeAtStart' = roomCode

-----------------------------------------------------------------------------
\* Actions

CreateRoom ==
  /\ phase = "Idle"
  /\ phase' = "Lobby"
  /\ roomCode' = RoomCode
  /\ seats' = << [ id |-> Creator, bot |-> FALSE, connected |-> FALSE ] >>
  /\ watchers' = {}
  /\ host' = Creator
  /\ started' = FALSE
  /\ gameEpoch' = 0
  /\ UNCHANGED << coins, influence, revealed, deckSize, deckEpoch, cardEpoch,
                  window, freshDeal, rosterAtStart, codeAtStart >>

JoinHuman(h) ==
  /\ phase = "Lobby"
  /\ ~started
  /\ h \in UnusedHumans
  /\ Len(seats) < MaxSeats
  /\ seats' = Append(seats, [ id |-> h, bot |-> FALSE, connected |-> FALSE ])
  /\ UNCHANGED << phase, roomCode, watchers, host, started, gameEpoch, coins,
                  influence, revealed, deckSize, deckEpoch, cardEpoch, window,
                  freshDeal, rosterAtStart, codeAtStart >>

\* Join as player after start is rejected by the server; spectators may enter
\* in Lobby, Playing, or GameOver.
Spectate(w) ==
  /\ phase \in LivePhases
  /\ w \in UnusedWatchers
  /\ watchers' = watchers \cup { [ id |-> w, connected |-> FALSE ] }
  /\ UNCHANGED << phase, roomCode, seats, host, started, gameEpoch, coins,
                  influence, revealed, deckSize, deckEpoch, cardEpoch, window,
                  freshDeal, rosterAtStart, codeAtStart >>

ConnectSeat(id) ==
  /\ phase \in LivePhases
  /\ id \in SeatIds
  /\ LET i == SeatIndex(id)
     IN /\ ~seats[i].bot
        /\ ~seats[i].connected
        /\ seats' = SetSeatConnected(seats, id, TRUE)
        /\ host' = ApplyHostTransfer(seats', host)
  /\ UNCHANGED << phase, roomCode, watchers, started, gameEpoch, coins,
                  influence, revealed, deckSize, deckEpoch, cardEpoch, window,
                  freshDeal, rosterAtStart, codeAtStart >>

ConnectWatcher(w) ==
  /\ phase \in LivePhases
  /\ w \in WatcherIds
  /\ \E rec \in watchers : rec.id = w /\ ~rec.connected
  /\ watchers' = { IF rec.id = w
                   THEN [ rec EXCEPT !.connected = TRUE ]
                   ELSE rec
                 : rec \in watchers }
  /\ UNCHANGED << phase, roomCode, seats, host, started, gameEpoch, coins,
                  influence, revealed, deckSize, deckEpoch, cardEpoch, window,
                  freshDeal, rosterAtStart, codeAtStart >>

DisconnectSeat(id) ==
  /\ phase \in LivePhases
  /\ id \in SeatIds
  /\ LET i == SeatIndex(id)
     IN /\ ~seats[i].bot
        /\ seats[i].connected
        /\ seats' = SetSeatConnected(seats, id, FALSE)
        /\ host' = ApplyHostTransfer(seats', host)
  /\ UNCHANGED << phase, roomCode, watchers, started, gameEpoch, coins,
                  influence, revealed, deckSize, deckEpoch, cardEpoch, window,
                  freshDeal, rosterAtStart, codeAtStart >>

DisconnectWatcher(w) ==
  /\ phase \in LivePhases
  /\ w \in ConnectedWatcherIds
  /\ watchers' = { IF rec.id = w
                   THEN [ rec EXCEPT !.connected = FALSE ]
                   ELSE rec
                 : rec \in watchers }
  /\ UNCHANGED << phase, roomCode, seats, host, started, gameEpoch, coins,
                  influence, revealed, deckSize, deckEpoch, cardEpoch, window,
                  freshDeal, rosterAtStart, codeAtStart >>

AddBot(b) ==
  /\ phase = "Lobby"
  /\ ~started
  /\ HostIsConnectedHuman
  /\ b \in UnusedBots
  /\ Len(seats) < MaxSeats
  /\ seats' = Append(seats, [ id |-> b, bot |-> TRUE, connected |-> TRUE ])
  /\ UNCHANGED << phase, roomCode, watchers, host, started, gameEpoch, coins,
                  influence, revealed, deckSize, deckEpoch, cardEpoch, window,
                  freshDeal, rosterAtStart, codeAtStart >>

RemoveBot(b) ==
  /\ phase = "Lobby"
  /\ ~started
  /\ HostIsConnectedHuman
  /\ b \in BotSeatIds
  /\ seats' = SelectSeq(seats, LAMBDA s : s.id # b)
  /\ UNCHANGED << phase, roomCode, watchers, host, started, gameEpoch, coins,
                  influence, revealed, deckSize, deckEpoch, cardEpoch, window,
                  freshDeal, rosterAtStart, codeAtStart >>

Start ==
  /\ phase = "Lobby"
  /\ ~started
  /\ HostIsConnectedHuman
  /\ Len(seats) >= MinPlay
  /\ Len(seats) <= MaxSeats
  /\ phase' = "Playing"
  /\ started' = TRUE
  /\ gameEpoch' = 1
  /\ DealFromSeats
  /\ UNCHANGED << roomCode, seats, watchers, host >>

\* Abstract in-match progress. One dirtying step is enough to make rematch
\* reset observable: coins leave the deal, a challenge or block window opens,
\* and a seat loses influence. Branching over every seat and coin value is
\* omitted so TLC can exhaust the lifecycle graph.
DirtyMatch(win) ==
  /\ phase = "Playing"
  /\ win \in {"challenge", "block"}
  /\ window' = win
  /\ freshDeal' = FALSE
  /\ LET first == seats[1].id
         last == seats[Len(seats)].id
     IN /\ coins' = [ coins EXCEPT ![first] = IF coins[first] > 0 THEN @ - 1 ELSE @ ]
        /\ influence' = [ influence EXCEPT ![last] = IF influence[last] > 0 THEN @ - 1 ELSE @ ]
        /\ revealed' = [ revealed EXCEPT ![last] = IF influence[last] > 0 THEN @ + 1 ELSE @ ]
  /\ UNCHANGED << phase, roomCode, seats, watchers, host, started, gameEpoch,
                  deckSize, deckEpoch, cardEpoch, rosterAtStart, codeAtStart >>

Finish ==
  /\ phase = "Playing"
  /\ phase' = "GameOver"
  /\ window' = "none"
  /\ freshDeal' = FALSE
  /\ UNCHANGED << roomCode, seats, watchers, host, started, gameEpoch, coins,
                  influence, revealed, deckSize, deckEpoch, cardEpoch,
                  rosterAtStart, codeAtStart >>

CleanRematch ==
  /\ phase = "GameOver"
  /\ HostIsConnectedHuman
  /\ gameEpoch < MaxEpoch
  /\ phase' = "Playing"
  /\ started' = TRUE
  /\ gameEpoch' = gameEpoch + 1
  /\ DealFromSeats
  /\ UNCHANGED << roomCode, seats, watchers, host >>

\* Scratch mutation: rematch reopens play, keeps room code and seats, but
\* leaves coins, windows, deck epoch, and prior-game card epochs dirty.
DirtyRematch ==
  /\ phase = "GameOver"
  /\ HostIsConnectedHuman
  /\ gameEpoch < MaxEpoch
  /\ phase' = "Playing"
  /\ started' = TRUE
  /\ gameEpoch' = gameEpoch + 1
  \* Claim a fresh deal without actually resetting match state.
  /\ freshDeal' = TRUE
  /\ window' = IF window = "none" THEN "challenge" ELSE window
  /\ deckEpoch' = deckEpoch
  /\ UNCHANGED << roomCode, seats, watchers, host, coins, influence, revealed,
                  deckSize, cardEpoch, rosterAtStart, codeAtStart >>

Rematch ==
  IF MutateDirtyRematch THEN DirtyRematch ELSE CleanRematch

\* Process restart drops live games (README). Closed is the GC state.
Shutdown ==
  /\ phase \in LivePhases
  /\ phase' = "Closed"
  /\ roomCode' = NoCode
  /\ seats' = << >>
  /\ watchers' = {}
  /\ host' = NoHost
  /\ started' = FALSE
  /\ gameEpoch' = 0
  /\ coins' = ZeroMap
  /\ influence' = ZeroMap
  /\ revealed' = ZeroMap
  /\ deckSize' = 0
  /\ deckEpoch' = 0
  /\ cardEpoch' = ZeroMap
  /\ window' = "none"
  /\ freshDeal' = FALSE
  /\ rosterAtStart' = << >>
  /\ codeAtStart' = NoCode

Done ==
  /\ phase = "Closed"
  /\ UNCHANGED vars

Next ==
  \/ CreateRoom
  \/ \E h \in Humans : JoinHuman(h)
  \/ \E w \in Watchers : Spectate(w)
  \/ \E id \in Humans : ConnectSeat(id)
  \/ \E w \in Watchers : ConnectWatcher(w)
  \/ \E id \in Humans : DisconnectSeat(id)
  \/ \E w \in Watchers : DisconnectWatcher(w)
  \/ \E b \in Bots : AddBot(b)
  \/ \E b \in Bots : RemoveBot(b)
  \/ Start
  \/ \E win \in {"challenge", "block"} : DirtyMatch(win)
  \/ Finish
  \/ Rematch
  \/ Shutdown
  \/ Done

Fairness ==
  /\ WF_vars(Finish)
  /\ WF_vars(Rematch)
  /\ WF_vars(Shutdown)

Spec == Init /\ [][Next]_vars /\ Fairness

-----------------------------------------------------------------------------
\* Invariants

TypeOK ==
  /\ phase \in {"Idle", "Lobby", "Playing", "GameOver", "Closed"}
  /\ roomCode \in { RoomCode, NoCode }
  /\ seats \in Seq([ id : Ids, bot : BOOLEAN, connected : BOOLEAN ])
  /\ watchers \subseteq [ id : Watchers, connected : BOOLEAN ]
  /\ host \in (Humans \cup { NoHost })
  /\ started \in BOOLEAN
  /\ gameEpoch \in 0 .. MaxEpoch
  /\ coins \in [ Ids -> 0 .. 2 ]
  /\ influence \in [ Ids -> 0 .. 2 ]
  /\ revealed \in [ Ids -> 0 .. 2 ]
  /\ deckSize \in 0 .. 15
  /\ deckEpoch \in 0 .. MaxEpoch
  /\ cardEpoch \in [ Ids -> 0 .. MaxEpoch ]
  /\ window \in Windows
  /\ freshDeal \in BOOLEAN
  /\ rosterAtStart \in Seq(Ids)
  /\ codeAtStart \in { RoomCode, NoCode }
  /\ Len(seats) <= MaxSeats
  /\ Cardinality(WatcherIds) = Cardinality(watchers)
  /\ Cardinality(SeatIds) = Len(seats)

\* Whenever a live room has at least one human seat, hostId names exactly one
\* human seat. If any human is connected, the host is a connected human, chosen
\* by the deterministic transferHost rule. Host privilege is never a bot or
\* spectator. After create, and while every human is offline, the named host
\* may be disconnected; that matches the server.
HostAlwaysValid ==
  phase \in LivePhases =>
    /\ HumanSeatIds # {}
    /\ host \in HumanSeatIds
    /\ host \notin BotSeatIds
    /\ host \notin WatcherIds
    /\ Cardinality({ id \in SeatIds : id = host }) = 1
    /\ ConnectedHumanIds # {} => host \in ConnectedHumanIds
    /\ host = NextHost(seats, host) \/ MutateSkipHostTransfer

\* After Start or Rematch, the table is a fresh deal: published coin counts,
\* 15-card partition, cleared windows, same room code and seat roster, and
\* every dealt card tagged with the current epoch (no prior-game cards).
RematchCleanReset ==
  freshDeal =>
    /\ phase = "Playing"
    /\ started
    /\ window = "none"
    /\ roomCode = codeAtStart
    /\ roomCode = RoomCode
    /\ Len(rosterAtStart) = Len(seats)
    /\ \A i \in DOMAIN seats : seats[i].id = rosterAtStart[i]
    /\ deckEpoch = gameEpoch
    /\ deckSize = 15 - 2 * Len(seats)
    /\ \A i \in DOMAIN seats :
         /\ influence[seats[i].id] = 2
         /\ revealed[seats[i].id] = 0
         /\ cardEpoch[seats[i].id] = gameEpoch
         /\ coins[seats[i].id] = StartCoins(Len(seats), i)
    /\ \A id \in Ids :
         id \notin SeatIds =>
           /\ coins[id] = 0
           /\ influence[id] = 0
           /\ cardEpoch[id] = 0

\* Active match card epochs stay current: a rematch that forgets to redeal
\* leaves a seat holding a prior epoch.
NoPriorGameCards ==
  phase \in {"Playing", "GameOver"} =>
    /\ deckEpoch = gameEpoch
    /\ \A i \in DOMAIN seats : cardEpoch[seats[i].id] = gameEpoch

SpectatorNeverSeatedMidGame ==
  /\ WatcherIds \cap SeatIds = {}
  /\ phase \in {"Playing", "GameOver"} =>
       /\ started
       /\ Len(rosterAtStart) = Len(seats)
       /\ \A i \in DOMAIN seats : seats[i].id = rosterAtStart[i]
       /\ \A w \in WatcherIds :
            w \notin { rosterAtStart[i] : i \in DOMAIN rosterAtStart }
  /\ phase = "Playing" =>
       /\ window \in Windows
       /\ \A i \in DOMAIN seats : seats[i].id \notin WatcherIds

NoZombieRoom ==
  /\ phase \in {"Idle", "Closed"} =>
       /\ seats = << >>
       /\ watchers = {}
       /\ host = NoHost
       /\ roomCode = NoCode
       /\ started = FALSE
       /\ window = "none"
       /\ deckSize = 0
       /\ freshDeal = FALSE
       /\ rosterAtStart = << >>
  /\ phase \in LivePhases =>
       /\ roomCode = RoomCode
       /\ Len(seats) >= 1
       /\ Creator \in HumanSeatIds \/ phase # "Lobby" \/ started
       /\ host \in HumanSeatIds

BotSeatBounded ==
  /\ Len(seats) <= MaxSeats
  /\ phase \in {"Playing", "GameOver"} =>
       /\ Len(seats) >= MinPlay
       /\ Len(seats) <= MaxSeats
       /\ started
  /\ BotSeatIds \subseteq Bots
  /\ HumanSeatIds \subseteq Humans
  /\ BotSeatIds \cap HumanSeatIds = {}

RosterFrozenAfterStart ==
  started /\ phase \in LivePhases =>
    /\ Len(seats) = Len(rosterAtStart)
    /\ SeatIds = { rosterAtStart[i] : i \in DOMAIN rosterAtStart }

-----------------------------------------------------------------------------
\* Liveness

HostFailoverLive ==
  [] ( /\ phase \in LivePhases
       /\ ConnectedHumanIds # {}
       /\ host \notin ConnectedHumanIds
       => <> (host \in ConnectedHumanIds \/ phase = "Closed") )

RematchLive ==
  [] ( /\ phase = "GameOver"
       /\ HostIsConnectedHuman
       /\ gameEpoch < MaxEpoch
       => <> (phase \in {"Playing", "Closed"}) )

FinishLive ==
  [] ( phase = "Playing" => <> (phase \in {"GameOver", "Closed"}) )

CloseLive ==
  [] ( phase \in LivePhases => <> (phase = "Closed") )

=============================================================================
