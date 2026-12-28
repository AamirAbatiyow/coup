/-
  Coup game state.

  Maps to:
  - packages/coup-engine/src/types.ts (`PlayerState`, `Phase`, `GameState`)
  - packages/coup-engine/src/query.ts (`collectAllCards`, `pendingExchangeCards`)

  Players are identified by seat index `0 .. n-1`. Engine player ids are unique
  strings; seat indices are isomorphic because ids never change after setup.
-/

import CoupConservation.Basic

namespace Coup

structure Player where
  id : Nat
  coins : Int
  influences : List Card
  revealed : List Card
  deriving DecidableEq, Repr, Inhabited

inductive Action where
  | income
  | foreignAid
  | coup (target : Nat)
  | tax
  | assassinate (target : Nat)
  | steal (target : Nat)
  | exchange
  deriving DecidableEq, Repr, Inhabited

inductive ChallengeSource where
  | action
  | block
  deriving DecidableEq, Repr, Inhabited

inductive Continuation where
  | endTurn
  | openBlockOrResolve (action : Action) (actor : Nat)
  | resolveAction (action : Action) (actor : Nat)
  | cancelAction (action : Action) (actor : Nat)
  | blockSucceeded
  | afterFailedBlockChallenge (action : Action) (actor : Nat)
  deriving DecidableEq, Repr, Inhabited

inductive Phase where
  | awaitAction (actor : Nat)
  | awaitActionChallenge (actor : Nat) (action : Action) (claimedRole : Role) (pending : List Nat)
  | awaitProve (claimant challenger : Nat) (claimedRole : Role) (source : ChallengeSource)
      (action : Action) (actor : Nat)
  | awaitBlock (actor : Nat) (action : Action) (pending : List Nat)
  | awaitBlockChallenge (actor : Nat) (action : Action) (blocker : Nat) (claimedRole : Role)
      (pending : List Nat)
  | awaitLoseInfluence (actor player : Nat) (thenDo : Continuation)
  | awaitExchange (actor : Nat) (drawn : List Card)
  | gameOver (winner : Nat)
  deriving DecidableEq, Repr, Inhabited

structure GameState where
  players : List Player
  deck : List Card
  treasury : Int
  bank : Int
  phase : Phase
  actor : Nat
  turn : Nat
  deriving DecidableEq, Repr, Inhabited

def isAlive (p : Player) : Bool :=
  decide (0 < p.influences.length)

def pendingCards : Phase → List Card
  | .awaitExchange _ drawn => drawn
  | _ => []

def influencesOf : List Player → List Card
  | [] => []
  | p :: ps => p.influences ++ influencesOf ps

def revealedOf : List Player → List Card
  | [] => []
  | p :: ps => p.revealed ++ revealedOf ps

/-- Live influences plus any pending Ambassador Exchange draws. -/
def handCards (s : GameState) : List Card :=
  influencesOf s.players ++ pendingCards s.phase

def revealedCards (s : GameState) : List Card :=
  revealedOf s.players

/-- Partition used by `collectAllCards`: hands, revealed, Court deck. -/
def allCards (s : GameState) : List Card :=
  handCards s ++ revealedCards s ++ s.deck

/-- Same cards as `allCards`, grouped by player so local hand updates are permutations. -/
def packedPlayers : List Player → List Card
  | [] => []
  | p :: ps => p.influences ++ p.revealed ++ packedPlayers ps

def packedCards (s : GameState) : List Card :=
  packedPlayers s.players ++ pendingCards s.phase ++ s.deck

def totalCards (s : GameState) : Nat :=
  (handCards s).length + (revealedCards s).length + s.deck.length

def liveInfluenceCount (s : GameState) : Nat :=
  (s.players.map fun p => p.influences.length).sum

def playerCoinsNonneg (s : GameState) : Prop :=
  ∀ p ∈ s.players, 0 ≤ p.coins

def coinsNonneg (s : GameState) : Prop :=
  playerCoinsNonneg s ∧ 0 ≤ s.treasury

def playerCountOK (s : GameState) : Prop :=
  2 ≤ s.players.length ∧ s.players.length ≤ 6

def cardCountOK (s : GameState) : Prop :=
  totalCards s = cardCount

def roleMultisetOK (s : GameState) : Prop :=
  ∀ r : Role, roleCount r (allCards s) = copiesPerRole

theorem totalCards_eq_allCards_length (s : GameState) :
    totalCards s = (allCards s).length := by
  simp [totalCards, allCards, handCards, revealedCards, List.length_append]
  omega

theorem packedPlayers_append (ps qs : List Player) :
    packedPlayers (ps ++ qs) = packedPlayers ps ++ packedPlayers qs := by
  induction ps with
  | nil => simp [packedPlayers]
  | cons p ps ih => simp [packedPlayers, ih, List.append_assoc]

theorem packedPlayers_perm_split (ps : List Player) :
    (packedPlayers ps).Perm (influencesOf ps ++ revealedOf ps) := by
  induction ps with
  | nil => simp [packedPlayers, influencesOf, revealedOf]
  | cons p ps ih =>
    simp [packedPlayers, influencesOf, revealedOf, List.append_assoc]
    -- Goal: (p.inf ++ (p.rev ++ packed)).Perm (p.inf ++ (infs ++ (p.rev ++ revs)))
    have hpack :
        (p.revealed ++ packedPlayers ps).Perm
          (p.revealed ++ (influencesOf ps ++ revealedOf ps)) :=
      List.Perm.append_left _ ih
    have hswap :
        (p.revealed ++ influencesOf ps ++ revealedOf ps).Perm
          (influencesOf ps ++ (p.revealed ++ revealedOf ps)) := by
      have hcomm : (p.revealed ++ influencesOf ps).Perm (influencesOf ps ++ p.revealed) :=
        List.perm_append_comm
      simpa [List.append_assoc] using List.Perm.append_right (revealedOf ps) hcomm
    have hmid :
        (p.revealed ++ packedPlayers ps).Perm
          (influencesOf ps ++ (p.revealed ++ revealedOf ps)) := by
      have := hpack.trans (by
        simpa [List.append_assoc] using hswap)
      exact this
    exact List.Perm.append_left p.influences hmid

theorem packedCards_perm_allCards (s : GameState) :
    (packedCards s).Perm (allCards s) := by
  have hp := packedPlayers_perm_split s.players
  -- packed ++ pending ++ deck  ~  infs ++ revs ++ pending ++ deck
  -- allCards = infs ++ pending ++ revs ++ deck
  have h1 :
      (packedPlayers s.players ++ pendingCards s.phase ++ s.deck).Perm
        (influencesOf s.players ++ revealedOf s.players ++ pendingCards s.phase ++ s.deck) := by
    simpa [List.append_assoc] using
      List.Perm.append_right (pendingCards s.phase ++ s.deck) hp
  have h2 :
      (revealedOf s.players ++ pendingCards s.phase).Perm
        (pendingCards s.phase ++ revealedOf s.players) :=
    List.perm_append_comm
  have h3 :
      (influencesOf s.players ++ revealedOf s.players ++ pendingCards s.phase ++ s.deck).Perm
        (influencesOf s.players ++ pendingCards s.phase ++ revealedOf s.players ++ s.deck) := by
    have := List.Perm.append_left (influencesOf s.players)
      (List.Perm.append_right s.deck h2)
    simpa [List.append_assoc] using this
  simpa [packedCards, allCards, handCards, revealedCards, List.append_assoc] using h1.trans h3

theorem influencesOf_append (ps qs : List Player) :
    influencesOf (ps ++ qs) = influencesOf ps ++ influencesOf qs := by
  induction ps with
  | nil => simp [influencesOf]
  | cons p ps ih => simp [influencesOf, ih, List.append_assoc]

theorem revealedOf_append (ps qs : List Player) :
    revealedOf (ps ++ qs) = revealedOf ps ++ revealedOf qs := by
  induction ps with
  | nil => simp [revealedOf]
  | cons p ps ih => simp [revealedOf, ih, List.append_assoc]

theorem influencesOf_length (ps : List Player) :
    (influencesOf ps).length = (ps.map fun p => p.influences.length).sum := by
  induction ps with
  | nil => simp [influencesOf]
  | cons p ps ih => simp [influencesOf, List.length_append, ih]

theorem liveInfluenceCount_eq (s : GameState) :
    liveInfluenceCount s = (influencesOf s.players).length := by
  simp [liveInfluenceCount, influencesOf_length]

end Coup
