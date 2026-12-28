/-
Game model for the Coup action → challenge → block → block-challenge
resolution tree. Seats are list indices. Cards are roles; unique ids are
irrelevant to resolution soundness.
-/

import CoupResolution.Rules

namespace CoupResolution

/-- Whether a challenge is aimed at an action claim or a block claim. -/
inductive ChallengeSource where
  | action
  | block
  deriving DecidableEq, Repr, BEq, Inhabited

/-- What happens after a player finishes losing influence. -/
inductive Continuation where
  | endTurn
  | openBlockOrResolve (action : Action) (actor : Nat)
  | resolveAction (action : Action) (actor : Nat)
  | cancelAction (action : Action) (actor : Nat)
  | blockSucceeded
  | afterFailedBlockChallenge (action : Action) (actor : Nat)
  deriving DecidableEq, Repr, BEq, Inhabited

/-- Public turn phase. Mirrors `@coup/engine` phase kinds. -/
inductive Phase where
  | awaitAction (actor : Nat)
  | awaitActionChallenge (actor : Nat) (action : Action) (claimedRole : Role) (pending : List Nat)
  | awaitProve (claimant challenger : Nat) (claimedRole : Role) (source : ChallengeSource)
      (action : Action) (actor : Nat)
  | awaitBlock (actor : Nat) (action : Action) (pending : List Nat)
  | awaitBlockChallenge (actor : Nat) (action : Action) (blocker : Nat) (claimedRole : Role)
      (pending : List Nat)
  | awaitLoseInfluence (actor loser : Nat) (next : Continuation)
  | awaitExchange (actor : Nat) (drawn : List Role)
  | gameOver (winner : Nat)
  deriving DecidableEq, Repr, BEq, Inhabited

/-- Player commands, including resolution responses. -/
inductive Command where
  | income
  | foreignAid
  | coup (target : Nat)
  | tax
  | assassinate (target : Nat)
  | steal (target : Nat)
  | exchange
  | challenge
  | pass
  | block (role : Role)
  | prove (influenceIndex : Nat)
  | concede
  | reveal (influenceIndex : Nat)
  | returnCards (i j : Nat)
  deriving DecidableEq, Repr, BEq, Inhabited

/-- Rejection reasons. A successful step never produces these. -/
inductive Err where
  | gameOver
  | unknownPlayer
  | eliminated
  | wrongPhase
  | notActor
  | mustCoup
  | insufficientCoins
  | invalidTarget
  | cannotTargetSelf
  | alreadyResponded
  | cannotChallengeSelf
  | invalidBlockRole
  | notEligibleToBlock
  | cannotProve
  | invalidInfluenceIndex
  | invalidReturnCards
  deriving DecidableEq, Repr, BEq, Inhabited

/-- One seat: coins, face-down influences, and face-up lost influences. -/
structure Player where
  coins : Nat
  influences : List Role
  revealed : List Role
  deriving DecidableEq, Repr, BEq, Inhabited

/-- Full table state. `actor` is the player whose turn it is. -/
structure Game where
  players : List Player
  deck : List Role
  treasury : Nat
  bank : Nat
  phase : Phase
  actor : Nat
  turn : Nat
  deriving DecidableEq, Repr, BEq, Inhabited

/-- Convert a declare-command into an action, if it is one. -/
def Command.toAction : Command → Option Action
  | .income => some .income
  | .foreignAid => some .foreignAid
  | .coup t => some (.coup t)
  | .tax => some .tax
  | .assassinate t => some (.assassinate t)
  | .steal t => some (.steal t)
  | .exchange => some .exchange
  | _ => none

/-- The seat whose turn-phase names an acting player, if any. -/
def Phase.actingPlayer : Phase → Option Nat
  | .awaitAction a => some a
  | .awaitActionChallenge a _ _ _ => some a
  | .awaitProve _ _ _ _ _ a => some a
  | .awaitBlock a _ _ => some a
  | .awaitBlockChallenge a _ _ _ _ => some a
  | .awaitLoseInfluence a _ _ => some a
  | .awaitExchange a _ => some a
  | .gameOver _ => none

/-- True when the phase is an action-claim challenge window. -/
def Phase.isActionChallenge : Phase → Bool
  | .awaitActionChallenge _ _ _ _ => true
  | _ => false

/-- True when the phase is a block window. -/
def Phase.isBlockWindow : Phase → Bool
  | .awaitBlock _ _ _ => true
  | _ => false

/-- True when the phase is a block-claim challenge window. -/
def Phase.isBlockChallenge : Phase → Bool
  | .awaitBlockChallenge _ _ _ _ _ => true
  | _ => false

def Player.living (p : Player) : Bool :=
  !p.influences.isEmpty

def Player.holds (p : Player) (r : Role) : Bool :=
  p.influences.contains r

def Game.player? (g : Game) (i : Nat) : Option Player :=
  g.players[i]?

def Game.livingIds (g : Game) : List Nat :=
  (List.range g.players.length).filter fun i =>
    match g.players[i]? with
    | some p => p.living
    | none => false

def Game.otherLiving (g : Game) (except : Nat) : List Nat :=
  g.livingIds.filter (· != except)

def Game.playerCoins (g : Game) : Nat :=
  g.players.foldl (fun acc p => acc + p.coins) 0

def Game.influenceCount (g : Game) (i : Nat) : Nat :=
  match g.player? i with
  | some p => p.influences.length
  | none => 0

def Game.coinsOf (g : Game) (i : Nat) : Nat :=
  match g.player? i with
  | some p => p.coins
  | none => 0

/-- Unique living winner, if exactly one living player remains. -/
def Game.livingWinner (g : Game) : Option Nat :=
  match g.livingIds with
  | [w] => some w
  | _ => none

/-- Eligible blockers for an action, matching the engine. -/
def Game.eligibleBlockers (g : Game) (actor : Nat) (action : Action) : List Nat :=
  match action with
  | .foreignAid => g.otherLiving actor
  | .steal t | .assassinate t =>
    match g.player? t with
    | some p => if p.living then [t] else []
    | none => []
  | _ => []

/-- Nodup checker that does not require `DecidableEq` on the index type beyond `BEq`. -/
def nodupB [BEq α] (xs : List α) : Bool :=
  xs.eraseDups.length == xs.length

end CoupResolution
