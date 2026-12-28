----------------------------- MODULE CoupFast -----------------------------
(***************************************************************************)
(* Bounded wrapper around Coup.tla for the fast CI gate.                   *)
(* MaxSteps caps the number of engine transitions TLC explores.             *)
(* Coup2.cfg / --full still model-checks the unbounded Coup spec.           *)
(***************************************************************************)
EXTENDS Coup

CONSTANT MaxSteps

ASSUME MaxSteps \in Nat /\ MaxSteps >= 1

VARIABLE stepCount

fastVars == <<vars, stepCount>>

FastInit ==
  /\ Init
  /\ stepCount = 0

FastNext ==
  \/ /\ stepCount < MaxSteps
     /\ Next
     /\ stepCount' = stepCount + 1
  \/ /\ stepCount >= MaxSteps
     /\ UNCHANGED fastVars

FastSpec == FastInit /\ [][FastNext]_fastVars

=============================================================================
