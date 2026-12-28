---------------------------- MODULE CoupTiming ----------------------------
(* Timed-transition model of one Coup response window.

   Time is discrete. A window opens at now=0 with deadline=TMax.
   AFK / disconnected seats send no legal action. A reconnect may occur
   but cannot extend the deadline on the clean design.

   Mutant = TRUE drops the atomic phase-version check, so a timeout
   scheduled for version V can still fire after a client action advanced
   the room to V+1.
*)
EXTENDS Naturals, TLC

CONSTANTS TMax, Mutant, ReconnectResets

VARIABLES
  now,
  phaseVersion,
  scheduledVersion,
  deadline,
  windowOpen,
  actionApplied,
  timeoutApplied,
  staleTimeout,
  timeoutQueued,
  resolvedBy

vars == << now, phaseVersion, scheduledVersion, deadline, windowOpen,
           actionApplied, timeoutApplied, staleTimeout, timeoutQueued,
           resolvedBy >>

Init ==
  /\ now = 0
  /\ phaseVersion = 1
  /\ scheduledVersion = 1
  /\ deadline = TMax
  /\ windowOpen = TRUE
  /\ actionApplied = FALSE
  /\ timeoutApplied = FALSE
  /\ staleTimeout = FALSE
  /\ timeoutQueued = FALSE
  /\ resolvedBy = "none"

Tick ==
  /\ ~timeoutQueued
  /\ now < TMax + 2
  /\ now' = now + 1
  /\ timeoutQueued' = (now + 1 >= deadline)
  /\ UNCHANGED << phaseVersion, scheduledVersion, deadline, windowOpen,
                  actionApplied, timeoutApplied, staleTimeout, resolvedBy >>

Reconnect ==
  /\ windowOpen
  /\ deadline' = IF ReconnectResets THEN now + TMax ELSE deadline
  /\ now' = now
  /\ UNCHANGED << phaseVersion, scheduledVersion, windowOpen,
                  actionApplied, timeoutApplied, staleTimeout, timeoutQueued,
                  resolvedBy >>

ClientAction ==
  /\ windowOpen
  /\ ~actionApplied
  /\ actionApplied' = TRUE
  /\ windowOpen' = FALSE
  /\ phaseVersion' = phaseVersion + 1
  /\ resolvedBy' = IF timeoutApplied THEN "both" ELSE "action"
  /\ UNCHANGED << now, scheduledVersion, deadline, timeoutApplied,
                  staleTimeout, timeoutQueued >>

TimeoutHandle ==
  /\ timeoutQueued
  /\ LET versionOk == scheduledVersion = phaseVersion
         fire == IF Mutant THEN TRUE ELSE versionOk
     IN
       /\ fire
       /\ timeoutApplied' = TRUE
       /\ staleTimeout' = (staleTimeout \/ ~versionOk \/ actionApplied)
       /\ windowOpen' = FALSE
       /\ phaseVersion' = phaseVersion + 1
       /\ resolvedBy' = IF actionApplied THEN "both" ELSE "timeout"
       /\ timeoutQueued' = FALSE
       /\ UNCHANGED << now, scheduledVersion, deadline, actionApplied >>

TimeoutDropStale ==
  /\ timeoutQueued
  /\ ~Mutant
  /\ scheduledVersion /= phaseVersion
  /\ timeoutQueued' = FALSE
  /\ UNCHANGED << now, phaseVersion, scheduledVersion, deadline, windowOpen,
                  actionApplied, timeoutApplied, staleTimeout, resolvedBy >>

Next ==
  \/ Tick
  \/ Reconnect
  \/ ClientAction
  \/ TimeoutHandle
  \/ TimeoutDropStale

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ now \in 0..(TMax + 2)
  /\ phaseVersion \in 1..4
  /\ scheduledVersion \in 1..2
  /\ deadline \in 0..(2 * TMax + 2)
  /\ resolvedBy \in {"none", "action", "timeout", "both"}

NoTimerRace ==
  /\ resolvedBy /= "both"
  /\ ~staleTimeout
  /\ ~(actionApplied /\ timeoutApplied)

BoundedWindowDuration ==
  \/ ~windowOpen
  \/ now <= TMax

AFKCloses ==
  \/ actionApplied
  \/ timeoutApplied
  \/ windowOpen
  \/ now < TMax

=============================================================================
