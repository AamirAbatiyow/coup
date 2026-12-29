---------------------------- MODULE CoupRoom ----------------------------
(***************************************************************************)
(* Concurrent multiplayer Coup room: WebSocket command handling.           *)
(*                                                                         *)
(* Faithful abstraction of src/server/index.ts:                            *)
(*   - enqueue(room, task): per-room Promise chain serializes hello,       *)
(*     command, disconnect, bot, and timeout work.                         *)
(*   - processed: Map keyed by occupantId:commandId caches ok/error and    *)
(*     ignores retries.                                                    *)
(*   - applySeatCommand -> engine apply(), which enforces phase legality.  *)
(*   - hello with session token rebinds a seat; reconnect does not replay. *)
(*   - response timeout auto-passes waiting humans.                        *)
(*   - commands carry windowId and turnId; a delayed first delivery from   *)
(*     an earlier window is rejected even if it later becomes legal.       *)
(*                                                                         *)
(* CONSTANTS Serialize / CacheResults / BindWindow select the real design  *)
(* (TRUE/TRUE/TRUE) or a scratch mutant that drops the room lock, the      *)
(* idempotency cache, or the window/turn binding.                          *)
(***************************************************************************)
EXTENDS Naturals, FiniteSets, Sequences, TLC

CONSTANTS
    Players,          \* finite set of seat ids
    Actor0,           \* first actor
    Serialize,        \* TRUE: room.queue; FALSE: unserialized RMW handlers
    CacheResults,     \* TRUE: processed commandId cache
    BindWindow,       \* TRUE: reject commands whose windowId/turnId are stale
    MaxWindow,        \* bound on phase/window generation
    MaxNet,           \* bound on in-flight network messages
    MaxQueue,         \* bound on serialized inbox
    MaxIssued,        \* bound on unique commandIds issued
    MaxMsg,           \* bound on unique network message ids
    MaxCid,           \* bound on per-player command counter
    Workers,          \* handler ids used only when Serialize = FALSE
    Scenario          \* challenge | block | idem | reconnect

ASSUME Actor0 \in Players
ASSUME Serialize \in BOOLEAN
ASSUME CacheResults \in BOOLEAN
ASSUME BindWindow \in BOOLEAN
ASSUME MaxWindow \in Nat /\ MaxWindow >= 1
ASSUME MaxNet \in Nat /\ MaxNet >= 1
ASSUME MaxQueue \in Nat /\ MaxQueue >= 1
ASSUME MaxIssued \in Nat /\ MaxIssued >= 1
ASSUME MaxMsg \in Nat /\ MaxMsg >= 1
ASSUME MaxCid \in Nat /\ MaxCid >= 1
ASSUME Scenario \in {"challenge", "block", "idem", "reconnect", "stale"}

None == "none"
Kinds == {"income", "tax", "foreignAid", "challenge", "block", "pass"}
WindowPhases == {"awaitActionChallenge", "awaitBlock", "awaitBlockChallenge"}
Phases == {"awaitAction", "awaitProve"} \cup WindowPhases

VARIABLES
    game,            \* server game snapshot
    ghost,           \* sequential replay of unique accepted commands
    conn,            \* [Players -> BOOLEAN] seat connected
    processed,       \* set of <<player, commandId>> cached by the room
    applyCount,      \* [Keys -> Nat] successful effect applications
    windowWinners,   \* [1..MaxWindow -> SUBSET {"challenge", "block"}]
    net,             \* in-flight messages (set; reorder by nondeterministic deliver)
    inbox,           \* serialized room queue (Seq of messages)
    ready,           \* delivered but unserialized messages (mutant)
    issued,          \* unique commands the clients have sent
    copies,          \* [command keys -> Nat] retransmit budget
    nextCid,         \* [Players -> Nat]
    nextMsg,         \* next unique network id
    worker,          \* [Workers -> handler records] mutant only
    timeoutUsed,     \* [1..MaxWindow -> BOOLEAN]
    staleMutated,    \* TRUE if a guarded stale command mutated game
    strictStale,     \* TRUE if any prior-window command mutated a later window
    dropUsed,        \* disconnect budget
    lastEvent        \* diagnostic string for traces

gameVars == <<game, ghost, conn, processed, applyCount, windowWinners>>
netVars == <<net, inbox, ready, issued, copies, nextCid, nextMsg>>
auxVars == <<worker, timeoutUsed, staleMutated, strictStale, dropUsed, lastEvent>>
vars == <<gameVars, netVars, auxVars>>

(* ---------------------------------------------------------------------- *)
(* Game abstraction matching packages/coup-engine apply() phase rules.    *)
(* ---------------------------------------------------------------------- *)

Others(p) == Players \ {p}

NextActor(p) ==
    CASE p = "A" -> "B"
      [] p = "B" -> "C"
      [] OTHER   -> "A"

BaseGame ==
    [ phase     |-> "awaitAction",
      window    |-> 1,
      actor     |-> Actor0,
      pending   |-> {},
      action    |-> "none",
      coins     |-> [p \in Players |-> 2],
      challenger|-> None,
      blocker   |-> None,
      turn      |-> 1 ]

InitGame ==
    CASE Scenario \in {"challenge", "reconnect"} ->
            [BaseGame EXCEPT
                !.phase = "awaitActionChallenge",
                !.pending = Others(Actor0),
                !.action = "tax"]
      [] Scenario = "block" ->
            [BaseGame EXCEPT
                !.phase = "awaitBlock",
                !.pending = Others(Actor0),
                !.action = "foreignAid"]
      [] OTHER -> BaseGame

Bump(g) == [g EXCEPT !.window = g.window + 1]

EndTurn(g) ==
    [Bump(g) EXCEPT
        !.phase = "awaitAction",
        !.actor = NextActor(g.actor),
        !.pending = {},
        !.action = "none",
        !.challenger = None,
        !.blocker = None,
        !.turn = g.turn + 1]

AddCoins(g, p, n) == [g EXCEPT !.coins[p] = g.coins[p] + n]

ResolveAction(g) ==
    LET paid ==
            CASE g.action = "income"     -> AddCoins(g, g.actor, 1)
              [] g.action = "foreignAid" -> AddCoins(g, g.actor, 2)
              [] g.action = "tax"        -> AddCoins(g, g.actor, 3)
              [] OTHER                   -> g
    IN EndTurn(paid)

OpenChallenge(g, act) ==
    [Bump(g) EXCEPT
        !.phase = "awaitActionChallenge",
        !.pending = Others(g.actor),
        !.action = act,
        !.challenger = None,
        !.blocker = None]

OpenBlock(g, act) ==
    [Bump(g) EXCEPT
        !.phase = "awaitBlock",
        !.pending = Others(g.actor),
        !.action = act,
        !.challenger = None,
        !.blocker = None]

ApplyPass(g, p) ==
    IF g.phase = "awaitActionChallenge" THEN
        IF g.actor = p \/ p \notin g.pending THEN
            [ok |-> FALSE, game |-> g, winner |-> None]
        ELSE
            LET pending == g.pending \ {p} IN
            IF pending # {} THEN
                [ok |-> TRUE, game |-> [g EXCEPT !.pending = pending], winner |-> None]
            ELSE IF g.action = "tax" THEN
                [ok |-> TRUE, game |-> ResolveAction([g EXCEPT !.pending = {}]), winner |-> None]
            ELSE
                [ok |-> TRUE, game |-> OpenBlock([g EXCEPT !.pending = {}], g.action), winner |-> None]
    ELSE IF g.phase = "awaitBlock" THEN
        IF p \notin g.pending THEN
            [ok |-> FALSE, game |-> g, winner |-> None]
        ELSE
            LET pending == g.pending \ {p} IN
            IF pending # {} THEN
                [ok |-> TRUE, game |-> [g EXCEPT !.pending = pending], winner |-> None]
            ELSE
                [ok |-> TRUE, game |-> ResolveAction([g EXCEPT !.pending = {}]), winner |-> None]
    ELSE IF g.phase = "awaitBlockChallenge" THEN
        IF g.blocker = p \/ p \notin g.pending THEN
            [ok |-> FALSE, game |-> g, winner |-> None]
        ELSE
            LET pending == g.pending \ {p} IN
            IF pending # {} THEN
                [ok |-> TRUE, game |-> [g EXCEPT !.pending = pending], winner |-> None]
            ELSE
                [ok |-> TRUE, game |-> EndTurn([g EXCEPT !.pending = {}]), winner |-> None]
    ELSE
        [ok |-> FALSE, game |-> g, winner |-> None]

ApplyChallenge(g, p) ==
    IF g.phase = "awaitActionChallenge" THEN
        IF g.actor = p \/ p \notin g.pending THEN
            [ok |-> FALSE, game |-> g, winner |-> None]
        ELSE
            [ok |-> TRUE,
             game |-> [Bump(g) EXCEPT
                         !.phase = "awaitProve",
                         !.pending = {},
                         !.challenger = p],
             winner |-> ("challenge:" \o p)]
    ELSE IF g.phase = "awaitBlockChallenge" THEN
        IF g.blocker = p \/ p \notin g.pending THEN
            [ok |-> FALSE, game |-> g, winner |-> None]
        ELSE
            [ok |-> TRUE,
             game |-> [Bump(g) EXCEPT
                         !.phase = "awaitProve",
                         !.pending = {},
                         !.challenger = p],
             winner |-> ("challenge:" \o p)]
    ELSE
        [ok |-> FALSE, game |-> g, winner |-> None]

ApplyBlock(g, p) ==
    IF g.phase # "awaitBlock" \/ p \notin g.pending THEN
        [ok |-> FALSE, game |-> g, winner |-> None]
    ELSE
        [ok |-> TRUE,
         game |-> [Bump(g) EXCEPT
                     !.phase = "awaitBlockChallenge",
                     !.pending = Others(p),
                     !.blocker = p],
         winner |-> ("block:" \o p)]

ApplyAction(g, p, kind) ==
    IF g.phase # "awaitAction" \/ g.actor # p THEN
        [ok |-> FALSE, game |-> g, winner |-> None]
    ELSE IF kind = "income" THEN
        [ok |-> TRUE, game |-> ResolveAction([g EXCEPT !.action = "income"]), winner |-> None]
    ELSE IF kind = "tax" THEN
        [ok |-> TRUE, game |-> OpenChallenge(g, "tax"), winner |-> None]
    ELSE IF kind = "foreignAid" THEN
        [ok |-> TRUE, game |-> OpenBlock(g, "foreignAid"), winner |-> None]
    ELSE
        [ok |-> FALSE, game |-> g, winner |-> None]

Apply(g, p, kind) ==
    CASE kind = "pass"      -> ApplyPass(g, p)
      [] kind = "challenge" -> ApplyChallenge(g, p)
      [] kind = "block"     -> ApplyBlock(g, p)
      [] kind \in {"income", "tax", "foreignAid"} -> ApplyAction(g, p, kind)
      [] OTHER              -> [ok |-> FALSE, game |-> g, winner |-> None]

RECURSIVE PassAll(_, _)
\* timeoutCommand prefers pass for every waiting human.
PassAll(g, S) ==
    IF S = {} THEN g
    ELSE
        LET p == CHOOSE x \in S : TRUE
            stepped == ApplyPass(g, p)
            next == IF stepped.ok THEN stepped.game ELSE g
        IN PassAll(next, S \ {p})

ApplyTimeout(g) ==
    IF g.phase \notin WindowPhases \/ g.pending = {} THEN
        g
    ELSE
        PassAll(g, g.pending)

(* ---------------------------------------------------------------------- *)
(* Keys, messages, idle worker.                                           *)
(* ---------------------------------------------------------------------- *)

CmdKey(p, cid) == <<p, cid>>

IdleWorker ==
    [ pc     |-> "idle",
      msg    |-> None,
      snap   |-> InitGame,
      cache  |-> {},
      result |-> [ok |-> FALSE, game |-> InitGame, winner |-> None] ]

MsgIds == 1..MaxMsg

IsCmd(m) == m.type = "cmd"
IsHello(m) == m.type = "hello"
IsDrop(m) == m.type = "drop"

IssuedCount == Cardinality(issued)

CommandKeys == { CmdKey(p, <<p, n>>) : p \in Players, n \in 1..MaxCid }

(* ---------------------------------------------------------------------- *)
(* Init                                                                   *)
(* ---------------------------------------------------------------------- *)

Init ==
    /\ game = InitGame
    /\ ghost = InitGame
    /\ conn = [p \in Players |-> TRUE]
    /\ processed = {}
    /\ applyCount = [k \in CommandKeys |-> 0]
    /\ windowWinners = [w \in 1..MaxWindow |-> {}]
    /\ net = {}
    /\ inbox = <<>>
    /\ ready = {}
    /\ issued = {}
    /\ copies = [k \in CommandKeys |-> 0]
    /\ nextCid = [p \in Players |-> 1]
    /\ nextMsg = 1
    /\ worker = [w \in Workers |-> IdleWorker]
    /\ timeoutUsed = [w \in 1..MaxWindow |-> FALSE]
    /\ staleMutated = FALSE
    /\ strictStale = FALSE
    /\ dropUsed = 0
    /\ lastEvent = "init"

(* ---------------------------------------------------------------------- *)
(* Clients and the reordering / duplicating network.                      *)
(* ---------------------------------------------------------------------- *)

FreshMsgId == nextMsg <= MaxMsg

CanSend(p, kind) ==
    \/ /\ Scenario = "idem"
       /\ game.phase = "awaitAction"
       /\ p = game.actor
       /\ kind = "income"
    \/ /\ Scenario = "stale"
       /\ game.phase = "awaitAction"
       /\ kind = "income"
    \/ /\ Scenario \notin {"idem", "stale"}
       /\ game.phase = "awaitAction"
       /\ \/ /\ p = game.actor /\ kind \in {"income", "tax", "foreignAid"}
          \/ /\ p # game.actor /\ kind = "income"
    \/ /\ game.phase = "awaitActionChallenge"
       /\ p # game.actor
       /\ kind \in {"challenge", "pass", "block"}
    \/ /\ game.phase = "awaitBlock"
       /\ p \in game.pending
       /\ kind \in {"block", "pass", "challenge"}
    \/ /\ game.phase = "awaitBlockChallenge"
       /\ p # game.blocker
       /\ kind \in {"challenge", "pass"}

ClientSend(p, kind) ==
    /\ p \in Players
    /\ kind \in Kinds
    /\ conn[p]
    /\ CanSend(p, kind)
    /\ game.window <= MaxWindow
    /\ nextCid[p] <= MaxCid
    /\ IssuedCount < MaxIssued
    /\ Cardinality(net) < MaxNet
    /\ FreshMsgId
    \* One fresh command per seat per window; retries reuse that commandId.
    /\ ~\E m \in issued : m.player = p /\ m.obsWindow = game.window
    /\ LET cid == <<p, nextCid[p]>>
           msg == [ type      |-> "cmd",
                    msgId     |-> nextMsg,
                    player    |-> p,
                    commandId |-> cid,
                    kind      |-> kind,
                    obsWindow |-> game.window,
                    windowId  |-> game.window,
                    turnId    |-> game.turn,
                    token     |-> p ]
       IN /\ issued' = issued \cup {msg}
          /\ copies' = [copies EXCEPT ![CmdKey(p, cid)] = 1]
          /\ nextCid' = [nextCid EXCEPT ![p] = nextCid[p] + 1]
          /\ net' = net \cup {msg}
          /\ nextMsg' = nextMsg + 1
          /\ lastEvent' = "event"
          /\ UNCHANGED <<gameVars, inbox, ready, worker, timeoutUsed, staleMutated, strictStale, dropUsed>>

Retransmit(m) ==
    /\ m \in issued
    /\ copies[CmdKey(m.player, m.commandId)] = 1
    /\ Cardinality(net) < MaxNet
    /\ FreshMsgId
    /\ LET dup == [m EXCEPT !.msgId = nextMsg]
       IN /\ net' = net \cup {dup}
          /\ copies' = [copies EXCEPT ![CmdKey(m.player, m.commandId)] = 2]
          /\ nextMsg' = nextMsg + 1
          /\ lastEvent' = "event"
          /\ UNCHANGED <<gameVars, inbox, ready, issued, nextCid, worker, timeoutUsed, staleMutated, strictStale, dropUsed>>

Disconnect(p) ==
    /\ p \in Players
    /\ conn[p]
    /\ Scenario = "reconnect"
    /\ dropUsed < 1
    /\ Cardinality(net) < MaxNet
    /\ FreshMsgId
    /\ LET msg == [ type |-> "drop", msgId |-> nextMsg, player |-> p,
                    commandId |-> <<"drop", p>>, kind |-> "drop",
                    obsWindow |-> game.window, windowId |-> game.window,
                    turnId |-> game.turn, token |-> p ]
       IN /\ net' = net \cup {msg}
          /\ nextMsg' = nextMsg + 1
          /\ dropUsed' = dropUsed + 1
          /\ lastEvent' = "event"
          /\ UNCHANGED <<gameVars, inbox, ready, issued, copies, nextCid, worker, timeoutUsed, staleMutated, strictStale>>

Reconnect(p, token) ==
    /\ p \in Players
    /\ ~conn[p]
    /\ token \in {p, "bad"}
    /\ ~\E m \in net : IsHello(m) /\ m.player = p
    /\ Cardinality(net) < MaxNet
    /\ FreshMsgId
    /\ LET msg == [ type |-> "hello", msgId |-> nextMsg, player |-> p,
                    commandId |-> <<"hello", p, nextMsg>>, kind |-> "hello",
                    obsWindow |-> game.window, windowId |-> game.window,
                    turnId |-> game.turn, token |-> token ]
       IN /\ net' = net \cup {msg}
          /\ nextMsg' = nextMsg + 1
          /\ lastEvent' = "event"
          /\ UNCHANGED <<gameVars, inbox, ready, issued, copies, nextCid, worker, timeoutUsed, staleMutated, strictStale, dropUsed>>

Deliver(m) ==
    /\ m \in net
    /\ IF Serialize
          THEN Len(inbox) < MaxQueue
          ELSE Cardinality(ready) < MaxQueue
    /\ net' = net \ {m}
    /\ IF Serialize
          THEN /\ inbox' = Append(inbox, m)
               /\ UNCHANGED ready
          ELSE /\ ready' = ready \cup {m}
               /\ UNCHANGED inbox
    /\ lastEvent' = "event"
    /\ UNCHANGED <<gameVars, issued, copies, nextCid, nextMsg, worker, timeoutUsed, staleMutated, strictStale, dropUsed>>

(* ---------------------------------------------------------------------- *)
(* Room handlers.                                                         *)
(* ---------------------------------------------------------------------- *)

RecordWin(winners, w, winner) ==
    IF w \in 1..MaxWindow /\ winner # None
    THEN [winners EXCEPT ![w] = winners[w] \cup {winner}]
    ELSE winners

BoundOk(g, windowId, turnId) ==
    ~BindWindow \/ (windowId = g.window /\ turnId = g.turn)

ApplyCommandEffects(g, gst, cache, counts, winners, proc, p, cid, kind, obsW, turnId) ==
    LET key == CmdKey(p, cid)
        cached == CacheResults /\ key \in cache
        bound == BoundOk(g, obsW, turnId)
        outcome == IF ~cached /\ ~bound
                   THEN [ok |-> FALSE, game |-> g, winner |-> None]
                   ELSE Apply(g, p, kind)
        ghostOut == IF ~cached /\ ~bound
                    THEN [ok |-> FALSE, game |-> gst, winner |-> None]
                    ELSE Apply(gst, p, kind)
        accepted == ~cached /\ outcome.ok
        newGame == IF cached THEN g ELSE outcome.game
        newGhost == IF accepted /\ ghostOut.ok THEN ghostOut.game ELSE gst
        newCounts == IF accepted
                     THEN [counts EXCEPT ![key] = counts[key] + 1]
                     ELSE counts
        newProc == IF CacheResults /\ ~cached THEN proc \cup {key} ELSE proc
        newWins == IF accepted THEN RecordWin(winners, g.window, outcome.winner) ELSE winners
        staleHit == obsW < g.window /\ newGame # g
    IN [ game |-> newGame,
         ghost |-> newGhost,
         applyCount |-> newCounts,
         processed |-> newProc,
         windowWinners |-> newWins,
         stale |-> staleHit,
         accepted |-> accepted ]

HandleConn(m) ==
    /\ IF IsDrop(m)
          THEN conn' = [conn EXCEPT ![m.player] = FALSE]
          ELSE IF IsHello(m) /\ m.token = m.player
                  THEN conn' = [conn EXCEPT ![m.player] = TRUE]
                  ELSE UNCHANGED conn
    /\ UNCHANGED <<game, ghost, processed, applyCount, windowWinners, staleMutated>>

HandleSerialized ==
    /\ Serialize
    /\ inbox # <<>>
    /\ LET m == Head(inbox)
           key == CmdKey(m.player, m.commandId)
           cached == CacheResults /\ key \in processed
           bound == ~IsCmd(m) \/ BoundOk(game, m.windowId, m.turnId)
           outcome == IF IsCmd(m) /\ ~cached /\ ~bound
                         THEN [ok |-> FALSE, game |-> game, winner |-> None]
                         ELSE Apply(game, m.player, m.kind)
           ghostOut == IF IsCmd(m) /\ ~cached /\ ~bound
                          THEN [ok |-> FALSE, game |-> ghost, winner |-> None]
                          ELSE Apply(ghost, m.player, m.kind)
           accepted == IsCmd(m) /\ ~cached /\ outcome.ok
           newGame == IF ~IsCmd(m) \/ cached THEN game ELSE outcome.game
           guarded == IsCmd(m) /\ m.obsWindow < game.window /\ (cached \/ ~outcome.ok)
       IN /\ inbox' = Tail(inbox)
          /\ lastEvent' = "event"
          /\ game' = newGame
          /\ ghost' = IF accepted /\ ghostOut.ok THEN ghostOut.game ELSE ghost
          /\ applyCount' = IF accepted
                              THEN [applyCount EXCEPT ![key] = applyCount[key] + 1]
                              ELSE applyCount
          /\ processed' = IF IsCmd(m) /\ CacheResults /\ ~cached
                             THEN processed \cup {key}
                             ELSE processed
          /\ windowWinners' = IF accepted
                                 THEN RecordWin(windowWinners, game.window, outcome.winner)
                                 ELSE windowWinners
          /\ conn' = IF IsDrop(m)
                        THEN [conn EXCEPT ![m.player] = FALSE]
                        ELSE IF IsHello(m) /\ m.token = m.player
                                THEN [conn EXCEPT ![m.player] = TRUE]
                                ELSE conn
          /\ staleMutated' = IF guarded /\ newGame # game THEN TRUE ELSE staleMutated
          /\ strictStale' = IF IsCmd(m) /\ m.obsWindow < game.window /\ newGame # game
                               THEN TRUE
                               ELSE strictStale
          /\ UNCHANGED <<net, ready, issued, copies, nextCid, nextMsg, worker, timeoutUsed, dropUsed>>

TimeoutSerialized ==
    /\ Serialize
    /\ inbox = <<>>
    /\ game.phase \in WindowPhases
    /\ game.pending # {}
    /\ game.window \in 1..MaxWindow
    /\ ~timeoutUsed[game.window]
    /\ LET g2 == ApplyTimeout(game)
           h2 == ApplyTimeout(ghost)
       IN /\ game' = g2
          /\ ghost' = h2
          /\ timeoutUsed' = [timeoutUsed EXCEPT ![game.window] = TRUE]
          /\ lastEvent' = "event"
          /\ UNCHANGED <<conn, processed, applyCount, windowWinners, net, inbox, ready,
                         issued, copies, nextCid, nextMsg, worker, staleMutated, strictStale, dropUsed>>

(* Unserialized mutant: two workers read-modify-write without a room lock. *)

WorkerIdle(w) == worker[w].pc = "idle"

StartWorker(w, m) ==
    /\ ~Serialize
    /\ w \in Workers
    /\ WorkerIdle(w)
    /\ m \in ready
    /\ ready' = ready \ {m}
    /\ worker' = [worker EXCEPT ![w] =
                    [ pc     |-> "exec",
                      msg    |-> m,
                      snap   |-> game,
                      cache  |-> processed,
                      result |-> IdleWorker.result ]]
    /\ lastEvent' = "event"
    /\ UNCHANGED <<gameVars, net, inbox, issued, copies, nextCid, nextMsg, timeoutUsed, staleMutated, strictStale, dropUsed>>

CommitWorker(w) ==
    /\ ~Serialize
    /\ w \in Workers
    /\ worker[w].pc = "exec"
    /\ LET m == worker[w].msg
       IN /\ IF IsCmd(m)
                THEN
                  LET fx == ApplyCommandEffects(
                                worker[w].snap, ghost, worker[w].cache, applyCount,
                                windowWinners, processed, m.player, m.commandId,
                                m.kind, m.windowId, m.turnId)
                      \* Lost update: write the snapshot-based next game over
                      \* whatever concurrent workers have committed.
                      committed == fx.game
                      \* Idempotency mutant writes processed from the stale cache
                      \* union; real cache is irrelevant when CacheResults=FALSE.
                      newProc == IF CacheResults
                                 THEN processed \cup fx.processed
                                 ELSE processed
                      \* Count every successful apply against the snapshot, even
                      \* when a concurrent writer later overwrites coins/phase.
                      snapBound == BoundOk(worker[w].snap, m.windowId, m.turnId)
                      snapOutcome == IF ~snapBound
                                     THEN [ok |-> FALSE, game |-> worker[w].snap, winner |-> None]
                                     ELSE Apply(worker[w].snap, m.player, m.kind)
                      cached == CacheResults /\ CmdKey(m.player, m.commandId) \in worker[w].cache
                      dupApply == ~cached /\ snapOutcome.ok
                      newCounts == IF dupApply
                                   THEN [applyCount EXCEPT
                                           ![CmdKey(m.player, m.commandId)] =
                                             applyCount[CmdKey(m.player, m.commandId)] + 1]
                                   ELSE applyCount
                      newWins == IF dupApply
                                 THEN RecordWin(windowWinners, worker[w].snap.window, snapOutcome.winner)
                                 ELSE windowWinners
                      newGhost == IF dupApply /\ Apply(ghost, m.player, m.kind).ok
                                  THEN Apply(ghost, m.player, m.kind).game
                                  ELSE ghost
                      staleHit == m.obsWindow < worker[w].snap.window
                                  /\ committed # worker[w].snap
                                  /\ (cached \/ ~snapOutcome.ok)
                  IN /\ game' = committed
                     /\ ghost' = newGhost
                     /\ applyCount' = newCounts
                     /\ processed' = newProc
                     /\ windowWinners' = newWins
                     /\ staleMutated' = IF staleHit THEN TRUE ELSE staleMutated
                     /\ strictStale' = IF m.obsWindow < worker[w].snap.window /\ committed # worker[w].snap
                                          THEN TRUE
                                          ELSE strictStale
                     /\ UNCHANGED conn
                ELSE
                  /\ conn' = IF IsDrop(m)
                                THEN [conn EXCEPT ![m.player] = FALSE]
                                ELSE IF IsHello(m) /\ m.token = m.player
                                        THEN [conn EXCEPT ![m.player] = TRUE]
                                        ELSE conn
                  /\ UNCHANGED <<game, ghost, processed, applyCount, windowWinners, staleMutated, strictStale>>
          /\ worker' = [worker EXCEPT ![w] = IdleWorker]
          /\ lastEvent' = "event"
          /\ UNCHANGED <<net, inbox, ready, issued, copies, nextCid, nextMsg, timeoutUsed, dropUsed>>

TimeoutMutant ==
    /\ ~Serialize
    /\ ready = {}
    /\ \A w \in Workers : WorkerIdle(w)
    /\ game.phase \in WindowPhases
    /\ game.pending # {}
    /\ game.window \in 1..MaxWindow
    /\ ~timeoutUsed[game.window]
    /\ LET g2 == ApplyTimeout(game)
           h2 == ApplyTimeout(ghost)
       IN /\ game' = g2
          /\ ghost' = h2
          /\ timeoutUsed' = [timeoutUsed EXCEPT ![game.window] = TRUE]
          /\ lastEvent' = "event"
          /\ UNCHANGED <<conn, processed, applyCount, windowWinners, net, inbox, ready,
                         issued, copies, nextCid, nextMsg, worker, staleMutated, strictStale, dropUsed>>

Quiescent ==
    /\ net = {}
    /\ inbox = <<>>
    /\ ready = {}
    /\ \A w \in Workers : WorkerIdle(w)
    /\ \/ game.window > MaxWindow
       \/ /\ nextMsg > MaxMsg
          /\ IssuedCount >= MaxIssued
       \/ /\ game.phase = "awaitProve"
          /\ IssuedCount >= MaxIssued

Halt ==
    /\ Quiescent
    /\ UNCHANGED vars

Next ==
    \/ \E p \in Players, k \in Kinds : ClientSend(p, k)
    \/ \E m \in issued : Retransmit(m)
    \/ \E p \in Players : Disconnect(p)
    \/ \E p \in Players : Reconnect(p, p)
    \/ \E p \in Players : Reconnect(p, "bad")
    \/ \E m \in net : Deliver(m)
    \/ HandleSerialized
    \/ TimeoutSerialized
    \/ \E w \in Workers, m \in ready : StartWorker(w, m)
    \/ \E w \in Workers : CommitWorker(w)
    \/ TimeoutMutant
    \/ Halt

Spec == Init /\ [][Next]_vars

(* ---------------------------------------------------------------------- *)
(* Invariants                                                             *)
(* ---------------------------------------------------------------------- *)

TypeOK ==
    /\ game.phase \in Phases
    /\ ghost.phase \in Phases
    /\ game.actor \in Players
    /\ conn \in [Players -> BOOLEAN]
    /\ staleMutated \in BOOLEAN
    /\ strictStale \in BOOLEAN
    /\ Serialize \in BOOLEAN
    /\ BindWindow \in BOOLEAN

SingleWindowResolution ==
    \A w \in 1..MaxWindow : Cardinality(windowWinners[w]) <= 1

CommandIdempotency ==
    \A k \in CommandKeys : applyCount[k] <= 1

Linearizability ==
    /\ game.phase = ghost.phase
    /\ game.window = ghost.window
    /\ game.actor = ghost.actor
    /\ game.pending = ghost.pending
    /\ game.action = ghost.action
    /\ game.coins = ghost.coins
    /\ game.challenger = ghost.challenger
    /\ game.blocker = ghost.blocker
    /\ game.turn = ghost.turn

NoStalePhaseMutation ==
    \* A delayed command from an earlier window cannot mutate the current
    \* window when it is a processed commandId retry or illegal in this phase.
    ~staleMutated

StrictDelayedWindow ==
    \* A first delivery observed in an earlier window cannot mutate a later
    \* window. BindWindow makes this hold: windowId/turnId must match.
    ~strictStale

Safety ==
    /\ TypeOK
    /\ SingleWindowResolution
    /\ CommandIdempotency
    /\ Linearizability
    /\ NoStalePhaseMutation

StateConstraint ==
    /\ game.window <= MaxWindow + 1
    /\ ghost.window <= MaxWindow + 1
    /\ Cardinality(net) <= MaxNet
    /\ Len(inbox) <= MaxQueue
    /\ Cardinality(ready) <= MaxQueue
    /\ nextMsg <= MaxMsg + 1
    /\ IssuedCount <= MaxIssued

=============================================================================
