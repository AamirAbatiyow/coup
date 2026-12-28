/-
  Mutant: buggy return-index check.

  The correct engine accepts a return only when both card ids are in
  `hand ++ drawn`. This mutant widens the check to `hand ++ drawn ++ deck`
  (the remaining Court deck) and drops the keep-length guard. Returning a
  remaining-deck card then duplicates that card and changes the player's
  influence count.

  This file is *not* part of the trusted library. It exists so the mutation
  harness can exhibit a counter-example and confirm the conservation
  theorems do not survive the bug.
-/

import AmbassadorExchange.Exchange

namespace AmbassadorExchange.Mutant

open AmbassadorExchange

/-- Buggy return: membership is checked against pool ∪ remaining deck. -/
def buggyReturnCards
    (hand drawn deck : List Card)
    (id1 id2 : Nat)
    (seeds : List Nat) : Option (List Card × List Card) :=
  if id1 = id2 then
    none
  else
    let pool := hand ++ drawn
    let widened := pool ++ deck
    match findById widened id1, findById widened id2 with
    | some c1, some c2 =>
      let keep := keepAfterReturn pool id1 id2
      some (keep, fisherYates (deck ++ [c1, c2]) seeds)
    | _, _ =>
      none

def buggyCompleteExchange
    (hand deck : List Card)
    (id1 id2 : Nat)
    (seeds : List Nat) : Option (List Card × List Card) :=
  match drawCards deck 2 with
  | none => none
  | some (drawn, rest) => buggyReturnCards hand drawn rest id1 id2 seeds

/-- Concrete 1-influence counter-example.
    Hand: card 0. Drawn: cards 1 and 2. Remaining deck: card 3.
    The mutant accepts returning card 1 (drawn) and card 3 (still in the deck).
-/
def c0 : Card := ⟨0, .ambassador⟩
def c1 : Card := ⟨1, .duke⟩
def c2 : Card := ⟨2, .captain⟩
def c3 : Card := ⟨3, .contessa⟩

def beforeHand : List Card := [c0]
def beforeDeck : List Card := [c1, c2, c3]
def afterHand : List Card := [c0, c2]
def afterDeck : List Card := [c3, c1, c3]

def mutantResult : Option (List Card × List Card) :=
  buggyCompleteExchange beforeHand beforeDeck 1 3 []

theorem mutant_accepts_deck_card :
    mutantResult = some (afterHand, afterDeck) := by
  decide

theorem mutant_breaks_multiset :
    ¬ (afterHand ++ afterDeck).Perm (beforeHand ++ beforeDeck) := by
  intro h
  have hlen := h.length_eq
  simp [afterHand, afterDeck, beforeHand, beforeDeck] at hlen

theorem mutant_breaks_hand_size :
    afterHand.length ≠ beforeHand.length := by
  decide

/-- The same ids are rejected by the verified model. -/
theorem verified_rejects_deck_card :
    completeExchange beforeHand beforeDeck 1 3 [] = none := by
  decide

end AmbassadorExchange.Mutant
