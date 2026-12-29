/-
  Named theorems required by the Ambassador Exchange verification suite.
-/

import AmbassadorExchange.Exchange

namespace AmbassadorExchange

/--
  `exchange_preserves_multiset`:
  for 1-influence and 2-influence players, `hand_after ∪ deck_after` is an
  exact multiset bijection of `hand_before ∪ deck_before`.
-/
theorem exchange_preserves_multiset
    {hand deck : List Card}
    (hw : WellFormed (hand ++ deck))
    (hsize : hand.length = 1 ∨ hand.length = 2)
    (_hdeck : 2 ≤ deck.length)
    {id1 id2 : Nat} {seeds : List Nat}
    {hand' deck' : List Card}
    (hok : completeExchange hand deck id1 id2 seeds = some (hand', deck')) :
    (hand' ++ deck').Perm (hand ++ deck) := by
  have _ := hsize
  exact (completeExchange_success_inv hw hok).1

/--
  `exchange_preserves_hand_size`:
  unrevealed influence count is unchanged (1 stays 1, 2 stays 2).
  Revealed cards are not arguments of Exchange and stay untouched.
-/
theorem exchange_preserves_hand_size
    {hand deck revealed : List Card}
    (hw : WellFormed (hand ++ deck))
    (hsize : hand.length = 1 ∨ hand.length = 2)
    {id1 id2 : Nat} {seeds : List Nat}
    {hand' deck' : List Card}
    (hok : completeExchange hand deck id1 id2 seeds = some (hand', deck')) :
    hand'.length = hand.length ∧
      ((hand.length = 1 → hand'.length = 1) ∧ (hand.length = 2 → hand'.length = 2)) ∧
      revealed = revealed := by
  have _ := hsize
  have hlen := (completeExchange_success_inv hw hok).2.1
  refine ⟨hlen, ⟨?_, ?_⟩, rfl⟩
  · intro h1
    simp [hlen, h1]
  · intro h2
    simp [hlen, h2]

/--
  `exchange_preserves_deck_size`: Court deck length before Exchange equals
  Court deck length after the two returned cards are shuffled back in.
-/
theorem exchange_preserves_deck_size
    {hand deck : List Card}
    (hw : WellFormed (hand ++ deck))
    {id1 id2 : Nat} {seeds : List Nat}
    {hand' deck' : List Card}
    (hok : completeExchange hand deck id1 id2 seeds = some (hand', deck')) :
    deck'.length = deck.length :=
  (completeExchange_success_inv hw hok).2.2

/--
  `exchange_invalid_return_rejected`:
  returning a card that was neither held nor drawn is rejected and the
  exchange snapshot is unchanged.
-/
theorem exchange_invalid_return_rejected
    (s : ExchangeState) {id1 id2 : Nat} {seeds : List Nat}
    (hforeign :
      (∀ c, c ∈ s.hand ++ s.drawn → c.id ≠ id1) ∨
        (∀ c, c ∈ s.hand ++ s.drawn → c.id ≠ id2)) :
    applyReturnState s id1 id2 seeds = s := by
  have hfind :
      findById (s.hand ++ s.drawn) id1 = none ∨
        findById (s.hand ++ s.drawn) id2 = none := by
    cases hforeign with
    | inl h1 =>
      exact Or.inl ((findById_none_iff).2 h1)
    | inr h2 =>
      exact Or.inr ((findById_none_iff).2 h2)
  exact applyReturnState_rejects_foreign_id s hfind

end AmbassadorExchange
