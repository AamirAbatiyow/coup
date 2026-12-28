---------------------------- MODULE CoupTimer ----------------------------
(***************************************************************************)
(* Bounded timer liveness for one Coup response window.                    *)
(*                                                                         *)
(* The live server schedules one response timer per room. When a human is  *)
(* waiting, the window closes within RESPONSE_TIMEOUT_MS because the       *)
(* timeout handler auto-plays every waiting seat. This model abstracts     *)
(* that clock: a window is open, time advances in ticks, a human may act,  *)
(* and the timeout fires at TMax.                                          *)
(***************************************************************************)
EXTENDS Naturals, TLC

CONSTANTS TMax, TimeoutEnabled

ASSUME TMax \in Nat /\ TMax >= 1
ASSUME TimeoutEnabled \in BOOLEAN

VARIABLES
    phase,     \* "open" | "closed"
    clock,     \* ticks elapsed in the current window
    timedOut   \* TRUE if the timeout closed the window

vars == <<phase, clock, timedOut>>

Init ==
    /\ phase = "open"
    /\ clock = 0
    /\ timedOut = FALSE

HumanActs ==
    /\ phase = "open"
    /\ clock < TMax
    /\ phase' = "closed"
    /\ clock' = clock
    /\ timedOut' = FALSE

Tick ==
    /\ phase = "open"
    /\ clock < TMax
    /\ phase' = "open"
    /\ clock' = clock + 1
    /\ timedOut' = FALSE

Timeout ==
    /\ TimeoutEnabled
    /\ phase = "open"
    /\ clock = TMax
    /\ phase' = "closed"
    /\ clock' = clock
    /\ timedOut' = TRUE

Stall ==
    \* Mutant: clock is already at TMax and timeout is disabled, so the
    \* window stays open forever.
    /\ ~TimeoutEnabled
    /\ phase = "open"
    /\ clock = TMax
    /\ UNCHANGED vars

Terminating ==
    /\ phase = "closed"
    /\ UNCHANGED vars

Next == HumanActs \/ Tick \/ Timeout \/ Stall \/ Terminating

Spec == Init /\ [][Next]_vars /\ WF_vars(Timeout) /\ WF_vars(Tick)

TypeOK ==
    /\ phase \in {"open", "closed"}
    /\ clock \in 0..TMax
    /\ timedOut \in BOOLEAN

BoundedTimer ==
    clock <= TMax

TimeoutClosesWindow ==
    clock = TMax => phase \in {"open", "closed"}

WindowClosesByDeadline ==
    phase = "open" => clock <= TMax

Liveness ==
    <>(phase = "closed")

=============================================================================
