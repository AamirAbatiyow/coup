---------------------- MODULE NonInterferenceTour ----------------------
(***************************************************************************)
(* Deterministic coverage tour through every projection-relevant phase.    *)
(* TLC dumps this tour as JSON so the TypeScript conformance test can      *)
(* replay each god's-eye state through the real buildSnapshot /            *)
(* projectStateForPlayer boundary.                                         *)
(***************************************************************************)
EXTENDS NonInterference

VARIABLES step

tourVars == <<room, g1, g2, perm, depth, step>>

TourLen == 14

TourInit ==
  /\ perm = "swapB_revDeck"
  /\ depth = 0
  /\ step = 0
  /\ g1 = Absent
  /\ g2 = Absent
  /\ room = [ started |-> FALSE,
              seats |-> <<
                [id |-> "A", name |-> "Ada", connected |-> TRUE, bot |-> FALSE],
                [id |-> "B", name |-> "Bea", connected |-> TRUE, bot |-> FALSE]>>,
              spec |-> TRUE,
              connS |-> TRUE,
              didReconnect |-> FALSE,
              didDisconnect |-> FALSE,
              didSpectate |-> FALSE ]

TourApply(pid, cmd) ==
  /\ room.started
  /\ g1' = ApplyOn(g1, pid, cmd)
  /\ g2' = ApplyOn(g2, pid, cmd)
  /\ g1' # g1
  /\ g2' # g2
  /\ UNCHANGED <<room, perm>>

TourNext ==
  \/ /\ step = 0
     /\ room' = [room EXCEPT !.didSpectate = TRUE]
     /\ step' = 1
     /\ depth' = depth + 1
     /\ UNCHANGED <<g1, g2, perm>>
  \/ /\ step = 1
     /\ ~room.started
     /\ g1' = DealGame(CanonicalDeal)
     /\ g2' = DealGame(ApplyPerm(CanonicalDeal, perm))
     /\ room' = [room EXCEPT !.started = TRUE]
     /\ step' = 2
     /\ depth' = depth + 1
     /\ UNCHANGED perm
  \/ /\ step = 2 /\ TourApply("A", [kind |-> "tax"])
     /\ step' = 3 /\ depth' = depth + 1
  \/ /\ step = 3 /\ TourApply("B", [kind |-> "challenge"])
     /\ step' = 4 /\ depth' = depth + 1
  \/ /\ step = 4 /\ TourApply("A", [kind |-> "prove", cardId |-> "card-0"])
     /\ step' = 5 /\ depth' = depth + 1
  \/ /\ step = 5 /\ TourApply("B", [kind |-> "reveal", cardId |-> "card-2"])
     /\ step' = 6 /\ depth' = depth + 1
  \/ /\ step = 6 /\ TourApply("B", [kind |-> "foreignAid"])
     /\ step' = 7 /\ depth' = depth + 1
  \/ /\ step = 7 /\ TourApply("A", [kind |-> "block", role |-> "duke"])
     /\ step' = 8 /\ depth' = depth + 1
  \/ /\ step = 8 /\ TourApply("B", [kind |-> "pass"])
     /\ step' = 9 /\ depth' = depth + 1
  \/ /\ step = 9 /\ TourApply("A", [kind |-> "exchange"])
     /\ step' = 10 /\ depth' = depth + 1
  \/ /\ step = 10 /\ TourApply("B", [kind |-> "pass"])
     /\ step' = 11 /\ depth' = depth + 1
  \/ /\ step = 11
     /\ room' = [room EXCEPT !.didReconnect = TRUE]
     /\ step' = 12
     /\ depth' = depth + 1
     /\ UNCHANGED <<g1, g2, perm>>
  \/ /\ step = 12 /\ TourApply("A", [kind |-> "returnCards"])
     /\ step' = 13 /\ depth' = depth + 1
  \/ /\ step = 13
     /\ room' = [room EXCEPT !.didDisconnect = TRUE,
                            !.seats = [i \in 1..Len(room.seats) |->
                              IF room.seats[i].id = "B"
                              THEN [room.seats[i] EXCEPT !.connected = FALSE]
                              ELSE room.seats[i]]]
     /\ step' = 14
     /\ depth' = depth + 1
     /\ UNCHANGED <<g1, g2, perm>>
  \/ /\ step = TourLen
     /\ UNCHANGED tourVars

TourSpec == TourInit /\ [][TourNext]_tourVars

\* Fails on the completed tour so TLC emits a JSON trace of every phase.
TourIncomplete == step < TourLen

=============================================================================
