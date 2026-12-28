---------------------------- MODULE QueueBounds ----------------------------
(* Token-bucket admission plus a hard pending-task cap. Adversarial arrivals
   may be arbitrarily large in one step; accepts are limited by tokens and
   remaining client queue slots. *)
EXTENDS Naturals, TLC

CONSTANTS Capacity, QueueMax, Processors

VARIABLES tokens, pending, now

vars == << tokens, pending, now >>

Init ==
  /\ tokens = Capacity
  /\ pending = 0
  /\ now = 0

AcceptBurst ==
  /\ now < 6
  /\ \E k \in 0..Capacity:
       /\ k <= tokens
       /\ pending + k <= QueueMax
       /\ tokens' = tokens - k
       /\ pending' = pending + k
  /\ now' = now

RejectOverflow ==
  /\ pending = QueueMax
  /\ tokens' = tokens
  /\ pending' = pending
  /\ now' = now

Process ==
  /\ pending > 0
  /\ pending' = pending - 1
  /\ tokens' = tokens
  /\ now' = now

Refill ==
  /\ now < 6
  /\ now' = now + 1
  /\ tokens' = IF tokens + 1 > Capacity THEN Capacity ELSE tokens + 1
  /\ pending' = pending

Next == AcceptBurst \/ RejectOverflow \/ Process \/ Refill

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ tokens \in 0..Capacity
  /\ pending \in 0..QueueMax
  /\ now \in 0..6

BoundedCommandQueue ==
  /\ pending <= QueueMax
  /\ tokens <= Capacity

=============================================================================
