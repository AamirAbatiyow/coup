------------------------- MODULE ChallengeBlockRace -------------------------
(*
  Challenge / block race safety for the unified Coup table.

  Code this describes:
    packages/coup-engine/src/apply.ts
      applyChallenge, applyPass, applyBlock, removePending
    src/server/index.ts
      enqueue, applySeatCommand, processed commandId map

  The server serializes every command for a room onto one queue.
  The engine accepts the first valid challenge or block in a window
  and rejects later duplicates. Duplicate commandId values from the
  same seat are ignored.

  Bounds: 3 seats (actor A, responders B and C), at most 4 submitted
  commands, queue length <= 2, two command ids. Counters saturate so
  the state space stays finite. TLC explores every interleaving of
  submits and serialized applies inside those bounds.
*)
EXTENDS Naturals, Sequences, FiniteSets, TLC

CONSTANTS Players, Actor, CommandIds

ASSUME Actor \in Players
ASSUME Cardinality(Players) = 3
ASSUME Cardinality(CommandIds) = 2

Responders == Players \ {Actor}

VARIABLES
  phase,
  pending,
  winner,
  queue,
  processed,
  applied,
  submitted,
  sawLateReject,
  sawDupIgnore

vars == <<phase, pending, winner, queue, processed, applied, submitted,
          sawLateReject, sawDupIgnore>>

Kinds == {"challenge", "pass", "block"}

Msg == [player: Responders, kind: Kinds, id: CommandIds]

Init ==
  /\ phase = "challenge"
  /\ pending = Responders
  /\ winner = "none"
  /\ queue = << >>
  /\ processed = {}
  /\ applied = 0
  /\ submitted = 0
  /\ sawLateReject = FALSE
  /\ sawDupIgnore = FALSE

Submit(p, kind, id) ==
  /\ submitted < 4
  /\ Len(queue) < 2
  /\ queue' = Append(queue, [player |-> p, kind |-> kind, id |-> id])
  /\ submitted' = submitted + 1
  /\ UNCHANGED <<phase, pending, winner, processed, applied, sawLateReject, sawDupIgnore>>

ApplyHead ==
  LET msg == Head(queue)
      key == <<msg.player, msg.id>>
  IN
    /\ queue' = Tail(queue)
    /\ IF key \in processed THEN
         /\ sawDupIgnore' = TRUE
         /\ UNCHANGED <<phase, pending, winner, processed, applied, submitted, sawLateReject>>
       ELSE
         /\ processed' = processed \cup {key}
         /\ IF phase = "challenge" /\ msg.kind = "challenge" /\ msg.player \in pending THEN
              /\ phase' = "prove"
              /\ pending' = {}
              /\ winner' = msg.player
              /\ applied' = applied + 1
              /\ UNCHANGED <<submitted, sawLateReject, sawDupIgnore>>
            ELSE IF phase = "challenge" /\ msg.kind = "pass" /\ msg.player \in pending THEN
              /\ pending' = pending \ {msg.player}
              /\ phase' = IF pending' = {} THEN "block" ELSE "challenge"
              /\ UNCHANGED <<winner, applied, submitted, sawLateReject, sawDupIgnore>>
            ELSE IF phase = "block" /\ msg.kind = "block" /\ msg.player \in pending THEN
              /\ phase' = "blockChallenge"
              /\ pending' = Responders \ {msg.player}
              /\ winner' = msg.player
              /\ applied' = applied + 1
              /\ UNCHANGED <<submitted, sawLateReject, sawDupIgnore>>
            ELSE IF phase = "block" /\ msg.kind = "pass" /\ msg.player \in pending THEN
              /\ pending' = pending \ {msg.player}
              /\ phase' = IF pending' = {} THEN "resolved" ELSE "block"
              /\ UNCHANGED <<winner, applied, submitted, sawLateReject, sawDupIgnore>>
            ELSE
              /\ sawLateReject' = TRUE
              /\ UNCHANGED <<phase, pending, winner, applied, submitted, sawDupIgnore>>

Process ==
  /\ queue /= << >>
  /\ ApplyHead

Done ==
  /\ phase \in {"prove", "blockChallenge", "resolved"}
  /\ queue = << >>
  /\ UNCHANGED vars

IdleBound ==
  /\ submitted = 4
  /\ queue = << >>
  /\ UNCHANGED vars

Next ==
  \/ \E p \in Responders, k \in Kinds, id \in CommandIds: Submit(p, k, id)
  \/ Process
  \/ Done
  \/ IdleBound

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ phase \in {"challenge", "prove", "block", "blockChallenge", "resolved"}
  /\ pending \subseteq Responders
  /\ winner \in (Responders \cup {"none"})
  /\ Len(queue) <= 2
  /\ \A i \in 1..Len(queue): queue[i] \in Msg
  /\ processed \subseteq (Responders \X CommandIds)
  /\ applied \in 0..1
  /\ submitted \in 0..4
  /\ sawLateReject \in BOOLEAN
  /\ sawDupIgnore \in BOOLEAN

(* At most one challenge or block wins a window. A challenge ends the
   challenge window, so a later block cannot also win that turn. *)
AtMostOneWindowWinner ==
  applied <= 1

FirstChallengeWins ==
  phase = "prove" =>
    /\ winner \in Responders
    /\ pending = {}
    /\ applied = 1

FirstBlockWins ==
  phase = "blockChallenge" =>
    /\ winner \in Responders
    /\ applied = 1

ResolvedOnlyAfterPasses ==
  phase = "resolved" =>
    /\ winner = "none"
    /\ applied = 0

PendingOnlyInOpenWindows ==
  phase \in {"prove", "blockChallenge", "resolved"} => pending = {}

=============================================================================
