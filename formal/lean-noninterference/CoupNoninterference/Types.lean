/-
  Coup engine types, matching `packages/coup-engine/src/types.ts`.

  Hidden information lives in:
  * face-down `influences`
  * Court `deck` order and contents
  * Ambassador `awaitExchange.drawn` cards
-/

set_option autoImplicit false

namespace Coup

inductive Role where
  | duke
  | assassin
  | captain
  | ambassador
  | contessa
  deriving DecidableEq, Repr, BEq, Inhabited

def Role.toString : Role → String
  | .duke => "duke"
  | .assassin => "assassin"
  | .captain => "captain"
  | .ambassador => "ambassador"
  | .contessa => "contessa"

def Role.ofString? : String → Option Role
  | "duke" => some .duke
  | "assassin" => some .assassin
  | "captain" => some .captain
  | "ambassador" => some .ambassador
  | "contessa" => some .contessa
  | _ => none

structure Card where
  id : String
  role : Role
  deriving DecidableEq, Repr, BEq, Inhabited

abbrev Seat := String

structure PlayerState where
  id : Seat
  coins : Nat
  influences : List Card
  revealed : List Card
  deriving DecidableEq, Repr, BEq, Inhabited

def isAlive (player : PlayerState) : Bool :=
  player.influences.length > 0

inductive Action where
  | income
  | foreignAid
  | coup (target : Seat)
  | tax
  | assassinate (target : Seat)
  | steal (target : Seat)
  | exchange
  deriving DecidableEq, Repr, BEq, Inhabited

inductive ChallengeSource where
  | action
  | block
  deriving DecidableEq, Repr, BEq, Inhabited

inductive Continuation where
  | endTurn
  | openBlockOrResolve (action : Action) (actor : Seat)
  | resolveAction (action : Action) (actor : Seat)
  | cancelAction (action : Action) (actor : Seat)
  | blockSucceeded
  | afterFailedBlockChallenge (action : Action) (actor : Seat)
  deriving DecidableEq, Repr, BEq, Inhabited

inductive Phase where
  | awaitAction (actor : Seat)
  | awaitActionChallenge (actor : Seat) (action : Action) (claimedRole : Role)
      (pending : List Seat)
  | awaitProve (claimant : Seat) (challenger : Seat) (claimedRole : Role)
      (source : ChallengeSource) (action : Action) (actor : Seat)
  | awaitBlock (actor : Seat) (action : Action) (pending : List Seat)
  | awaitBlockChallenge (actor : Seat) (action : Action) (blocker : Seat)
      (claimedRole : Role) (pending : List Seat)
  | awaitLoseInfluence (actor : Seat) (player : Seat) (thenCont : Continuation)
  | awaitExchange (actor : Seat) (drawn : List Card)
  | gameOver (winner : Seat)
  deriving DecidableEq, Repr, BEq, Inhabited

def Phase.isAwaitExchange : Phase → Bool
  | .awaitExchange _ _ => true
  | _ => false

structure GameState where
  players : List PlayerState
  deck : List Card
  treasury : Nat
  bank : Nat
  phase : Phase
  actor : Seat
  turn : Nat
  deriving DecidableEq, Repr, BEq, Inhabited

/-- Viewer is `Player Seat | Spectator`, matching table seats and watchers. -/
inductive Viewer where
  | Player (seat : Seat)
  | Spectator
  deriving DecidableEq, Repr, BEq, Inhabited

inductive ProjectedCard where
  | visible (id : String) (role : Role)
  | hidden
  deriving DecidableEq, Repr, BEq, Inhabited

structure ProjectedPlayer where
  id : Seat
  coins : Nat
  influenceCount : Nat
  influences : List ProjectedCard
  revealed : List Card
  eliminated : Bool
  deriving DecidableEq, Repr, BEq, Inhabited

/--
  Client phase view. Non-exchange phases are fully public.
  Exchange draws become `ProjectedCard`s and carry `drawnCount`, matching
  `ProjectedPhase` in `types.ts`.
-/
inductive ProjectedPhase where
  | awaitAction (actor : Seat)
  | awaitActionChallenge (actor : Seat) (action : Action) (claimedRole : Role)
      (pending : List Seat)
  | awaitProve (claimant : Seat) (challenger : Seat) (claimedRole : Role)
      (source : ChallengeSource) (action : Action) (actor : Seat)
  | awaitBlock (actor : Seat) (action : Action) (pending : List Seat)
  | awaitBlockChallenge (actor : Seat) (action : Action) (blocker : Seat)
      (claimedRole : Role) (pending : List Seat)
  | awaitLoseInfluence (actor : Seat) (player : Seat) (thenCont : Continuation)
  | awaitExchange (actor : Seat) (drawn : List ProjectedCard) (drawnCount : Nat)
  | gameOver (winner : Seat)
  deriving DecidableEq, Repr, BEq, Inhabited

/-- Player-facing (or spectator-facing) projection. Matches `ProjectedState`. -/
structure ClientView where
  players : List ProjectedPlayer
  deckCount : Nat
  treasury : Nat
  bank : Nat
  phase : ProjectedPhase
  actor : Seat
  turn : Nat
  deriving DecidableEq, Repr, BEq, Inhabited

end Coup
