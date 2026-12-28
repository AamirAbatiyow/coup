/-!
Exact Lean 4 model of `packages/coup-engine/src/types.ts`.
-/

namespace Coup

inductive Role where
  | duke | assassin | captain | ambassador | contessa
  deriving DecidableEq, BEq, Repr, Inhabited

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

def roles : List Role :=
  [.duke, .assassin, .captain, .ambassador, .contessa]

def copiesPerRole : Nat := 3
def cardCount : Nat := 15
def defaultBank : Nat := 50
def startingInfluence : Nat := 2
def coupCost : Nat := 7
def assassinateCost : Nat := 3
def mustCoupCoins : Nat := 10

structure Card where
  id : String
  role : Role
  deriving DecidableEq, BEq, Repr, Inhabited

structure PlayerState where
  id : String
  coins : Nat
  influences : List Card
  revealed : List Card
  deriving DecidableEq, BEq, Repr, Inhabited

def isAlive (p : PlayerState) : Bool :=
  !p.influences.isEmpty

inductive Action where
  | income
  | foreignAid
  | coup (target : String)
  | tax
  | assassinate (target : String)
  | steal (target : String)
  | exchange
  deriving DecidableEq, BEq, Repr, Inhabited

def Action.kind : Action → String
  | .income => "income"
  | .foreignAid => "foreignAid"
  | .coup _ => "coup"
  | .tax => "tax"
  | .assassinate _ => "assassinate"
  | .steal _ => "steal"
  | .exchange => "exchange"

inductive ChallengeSource where
  | action | block
  deriving DecidableEq, BEq, Repr, Inhabited

def ChallengeSource.toString : ChallengeSource → String
  | .action => "action"
  | .block => "block"

inductive Continuation where
  | endTurn
  | openBlockOrResolve (action : Action) (actor : String)
  | resolveAction (action : Action) (actor : String)
  | cancelAction (action : Action) (actor : String)
  | blockSucceeded
  | afterFailedBlockChallenge (action : Action) (actor : String)
  deriving DecidableEq, BEq, Repr, Inhabited

inductive Phase where
  | awaitAction (actor : String)
  | awaitActionChallenge (actor : String) (action : Action) (claimedRole : Role)
      (pending : List String)
  | awaitProve (claimant challenger : String) (claimedRole : Role)
      (source : ChallengeSource) (action : Action) (actor : String)
  | awaitBlock (actor : String) (action : Action) (pending : List String)
  | awaitBlockChallenge (actor : String) (action : Action) (blocker : String)
      (claimedRole : Role) (pending : List String)
  | awaitLoseInfluence (actor player : String) («then» : Continuation)
  | awaitExchange (actor : String) (drawn : List Card)
  | gameOver (winner : String)
  deriving DecidableEq, BEq, Repr, Inhabited

structure GameState where
  players : List PlayerState
  deck : List Card
  treasury : Nat
  bank : Nat
  phase : Phase
  actor : String
  turn : Nat
  deriving DecidableEq, BEq, Repr, Inhabited

inductive Command where
  | income
  | foreignAid
  | coup (target : String)
  | tax
  | assassinate (target : String)
  | steal (target : String)
  | exchange
  | challenge
  | pass
  | block (role : Role)
  | prove (influenceIndex : Nat)
  | concede
  | reveal (influenceIndex : Nat)
  | returnCards (cardId0 cardId1 : String)
  deriving DecidableEq, BEq, Repr, Inhabited

inductive ErrorCode where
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
  | invalidSetup
  deriving DecidableEq, BEq, Repr, Inhabited

def ErrorCode.toString : ErrorCode → String
  | .gameOver => "gameOver"
  | .unknownPlayer => "unknownPlayer"
  | .eliminated => "eliminated"
  | .wrongPhase => "wrongPhase"
  | .notActor => "notActor"
  | .mustCoup => "mustCoup"
  | .insufficientCoins => "insufficientCoins"
  | .invalidTarget => "invalidTarget"
  | .cannotTargetSelf => "cannotTargetSelf"
  | .alreadyResponded => "alreadyResponded"
  | .cannotChallengeSelf => "cannotChallengeSelf"
  | .invalidBlockRole => "invalidBlockRole"
  | .notEligibleToBlock => "notEligibleToBlock"
  | .cannotProve => "cannotProve"
  | .invalidInfluenceIndex => "invalidInfluenceIndex"
  | .invalidReturnCards => "invalidReturnCards"
  | .invalidSetup => "invalidSetup"

inductive ApplyResult where
  | ok (state : GameState) (rng : UInt32)
  | err (code : ErrorCode)
  deriving DecidableEq, BEq, Repr

def standardDeck : List Card :=
  let rec go (rs : List Role) (n : Nat) (acc : List Card) : List Card :=
    match rs with
    | [] => acc.reverse
    | r :: rest =>
      let rec copies (k : Nat) (n : Nat) (acc : List Card) : Nat × List Card :=
        match k with
        | 0 => (n, acc)
        | k + 1 => copies k (n + 1) ({ id := s!"card-{n}", role := r } :: acc)
      let (n', acc') := copies copiesPerRole n acc
      go rest n' acc'
  go roles 0 []

end Coup
