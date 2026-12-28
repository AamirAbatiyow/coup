/-
Well-formedness of a Coup table and of each resolution phase.
A successful transition must preserve this predicate.
-/

import CoupResolution.Model

namespace CoupResolution

def idsInRange (n : Nat) (ids : List Nat) : Bool :=
  ids.all (· < n)

def allLiving (g : Game) (ids : List Nat) : Bool :=
  ids.all fun i =>
    match g.player? i with
    | some p => p.living
    | none => false

def targetWellFormed (g : Game) (actor : Nat) (action : Action) : Bool :=
  match actionTarget action with
  | none => true
  | some t =>
    t != actor && t < g.players.length &&
      match g.player? t with
      | some p => p.living
      | none => false

/-- A continuation that names an actor must name the current turn actor. -/
def continuationActorMatches (g : Game) : Continuation → Bool
  | .endTurn | .blockSucceeded => true
  | .openBlockOrResolve _ actor
  | .resolveAction _ actor
  | .cancelAction _ actor
  | .afterFailedBlockChallenge _ actor => actor == g.actor

def continuationWellFormed (g : Game) (c : Continuation) : Bool :=
  match c with
  | .endTurn | .blockSucceeded => true
  | .openBlockOrResolve action actor
  | .resolveAction action actor
  | .cancelAction action actor
  | .afterFailedBlockChallenge action actor =>
    actor < g.players.length && targetWellFormed g actor action ||
      -- A target may already have been eliminated by a failed challenge.
      (actor < g.players.length &&
        match actionTarget action with
        | none => true
        | some t => t != actor && t < g.players.length)

/-- Phase-local well-formedness, independent of coin conservation. -/
def phaseWellFormed (g : Game) : Bool :=
  match g.phase with
  | .awaitAction actor =>
    actor == g.actor &&
      actor < g.players.length &&
      match g.player? actor with
      | some p => p.living
      | none => false
  | .awaitActionChallenge actor action claimed pending =>
    actor == g.actor &&
      actor < g.players.length &&
      isChallengeable action &&
      claimedRoleForAction action == some claimed &&
      targetWellFormed g actor action &&
      nodupB pending &&
      idsInRange g.players.length pending &&
      allLiving g pending &&
      pending.all (· != actor) &&
      match g.player? actor with
      | some p => p.living
      | none => false
  | .awaitProve claimant challenger claimed source action actor =>
    actor == g.actor &&
      claimant < g.players.length &&
      challenger < g.players.length &&
      claimant != challenger &&
      targetWellFormed g actor action &&
      (match source with
        | .action =>
          claimant == actor &&
            isChallengeable action &&
            claimedRoleForAction action == some claimed
        | .block =>
          isBlockable action &&
            canBlockWith action claimed &&
            claimant != actor) &&
      match g.player? actor with
      | some p => p.living
      | none => false
  | .awaitBlock actor action pending =>
    actor == g.actor &&
      actor < g.players.length &&
      isBlockable action &&
      targetWellFormed g actor action &&
      nodupB pending &&
      idsInRange g.players.length pending &&
      allLiving g pending &&
      pending.all (fun i => g.eligibleBlockers actor action |>.contains i) &&
      match g.player? actor with
      | some p => p.living
      | none => false
  | .awaitBlockChallenge actor action blocker claimed pending =>
    actor == g.actor &&
      actor < g.players.length &&
      blocker < g.players.length &&
      blocker != actor &&
      isBlockable action &&
      canBlockWith action claimed &&
      targetWellFormed g actor action &&
      nodupB pending &&
      idsInRange g.players.length pending &&
      allLiving g pending &&
      pending.all (· != blocker) &&
      (match g.player? blocker with
        | some p => p.living
        | none => false) &&
      match g.player? actor with
      | some p => p.living
      | none => false
  | .awaitLoseInfluence actor loser next =>
    actor == g.actor &&
      actor < g.players.length &&
      loser < g.players.length &&
      continuationWellFormed g next &&
      continuationActorMatches g next &&
      (match g.player? actor with
        | some p => p.living
        | none => false) &&
      match g.player? loser with
      | some p => p.influences.length == 2
      | none => false
  | .awaitExchange actor drawn =>
    actor == g.actor &&
      actor < g.players.length &&
      drawn.length == 2 &&
      match g.player? actor with
      | some p => p.living
      | none => false
  | .gameOver winner =>
    g.livingWinner == some winner

/-- Non-terminal tables still have at least two living players. -/
def livingCountWellFormed (g : Game) : Bool :=
  match g.phase with
  | .gameOver _ => g.livingIds.length == 1
  | _ => 2 ≤ g.livingIds.length

/-- Table-level well-formedness. -/
def wellFormedB (g : Game) : Bool :=
  let n := g.players.length
  (2 ≤ n) && (n ≤ 6) &&
    g.actor < n &&
    g.players.all (fun p => p.influences.length ≤ 2) &&
    (g.playerCoins + g.treasury == g.bank) &&
    livingCountWellFormed g &&
    phaseWellFormed g

/-- Propositional well-formedness used by the theorems. -/
def WellFormed (g : Game) : Prop :=
  wellFormedB g = true

instance (g : Game) : Decidable (WellFormed g) :=
  inferInstanceAs (Decidable (wellFormedB g = true))

/-- Assassinate is in flight: coins have been paid and the action is unresolved. -/
def assassinateInFlight (g : Game) : Bool :=
  match g.phase with
  | .awaitActionChallenge _ (.assassinate _) _ _ => true
  | .awaitProve _ _ _ _ (.assassinate _) _ => true
  | .awaitBlock _ (.assassinate _) _ => true
  | .awaitBlockChallenge _ (.assassinate _) _ _ _ => true
  | .awaitLoseInfluence _ _ next =>
    match next with
    | .openBlockOrResolve (.assassinate _) _
    | .resolveAction (.assassinate _) _
    | .cancelAction (.assassinate _) _
    | .afterFailedBlockChallenge (.assassinate _) _ => true
    | _ => false
  | _ => false

end CoupResolution
