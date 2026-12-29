/-
  Ambassador Exchange model matching `apply.ts`:

  1. `resolveAction` for `exchange` draws 2 cards from the front of the Court deck.
  2. `applyReturnCards` rebuilds `pool = influences ++ drawn`.
  3. Two distinct card ids must both be found in that pool.
  4. `keep = pool.filter (id ≠ id1 ∧ id ≠ id2)` must have the same length as the
     player's current unrevealed influence count.
  5. The two returned cards are appended to the remaining deck and Fisher–Yates
     shuffled.

  Revealed cards are not part of the pool and are never rewritten.
-/

import AmbassadorExchange.Basic
import AmbassadorExchange.Shuffle

namespace AmbassadorExchange

/-- Draw the first `n` cards, matching `drawCards` in `rng.ts`. -/
def drawCards (deck : List Card) (n : Nat) : Option (List Card × List Card) :=
  if deck.length < n then none
  else some (deck.take n, deck.drop n)

inductive ReturnResult where
  | rejected
  | accepted (hand : List Card) (deck : List Card)
  deriving Repr, DecidableEq

/--
  Return two cards by id from `hand ++ drawn`, then shuffle them into `deck`.
  This is the pure core of `applyReturnCards`.
-/
def returnCards
    (hand drawn deck : List Card)
    (id1 id2 : Nat)
    (seeds : List Nat) : ReturnResult :=
  if id1 = id2 then
    .rejected
  else
    let pool := hand ++ drawn
    match findById pool id1, findById pool id2 with
    | some c1, some c2 =>
      let keep := keepAfterReturn pool id1 id2
      if keep.length ≠ hand.length then
        .rejected
      else
        .accepted keep (fisherYates (deck ++ [c1, c2]) seeds)
    | _, _ =>
      .rejected

/-- Full Exchange: draw 2, then return 2. `deck` is the Court deck *before* the draw. -/
def completeExchange
    (hand deck : List Card)
    (id1 id2 : Nat)
    (seeds : List Nat) : Option (List Card × List Card) :=
  match drawCards deck 2 with
  | none => none
  | some (drawn, rest) =>
    match returnCards hand drawn rest id1 id2 seeds with
    | .rejected => none
    | .accepted hand' deck' => some (hand', deck')

/-- Snapshot used to state "rejected without mutating state". -/
structure ExchangeState where
  hand : List Card
  revealed : List Card
  deck : List Card
  drawn : List Card
  deriving Repr, DecidableEq

def applyReturnState (s : ExchangeState) (id1 id2 : Nat) (seeds : List Nat) : ExchangeState :=
  match returnCards s.hand s.drawn s.deck id1 id2 seeds with
  | .rejected => s
  | .accepted hand' deck' =>
    { s with hand := hand', deck := deck', drawn := [] }

theorem drawCards_two {deck drawn rest : List Card}
    (h : drawCards deck 2 = some (drawn, rest)) :
    drawn.length = 2 ∧ rest.length = deck.length - 2 ∧ drawn ++ rest = deck := by
  unfold drawCards at h
  split at h
  · cases h
  · rename_i hlen
    cases h
    have hle : 2 ≤ deck.length := Nat.not_lt.1 hlen
    refine ⟨?_, ?_, List.take_append_drop 2 deck⟩
    · simp [List.length_take]
      omega
    · simp [List.length_drop]

theorem filter_id_ne_eq_erase
    {pool : List Card} (hw : WellFormed pool)
    {c : Card} (hc : c ∈ pool) :
    pool.filter (fun d => d.id != c.id) = pool.erase c := by
  have hnodup : pool.Nodup := wellFormed_nodup hw
  have hcongr :
      pool.filter (fun d => d.id != c.id) = pool.filter (fun d => d != c) := by
    apply List.filter_congr
    intro d hd
    by_cases heq : d = c
    · subst heq
      simp
    · have hid : d.id ≠ c.id := by
        intro hidEq
        exact heq (wellFormed_eq_of_id hw hd hc hidEq)
      have h1 : (d.id != c.id) = true := bne_iff_ne.2 hid
      have h2 : (d != c) = true := bne_iff_ne.2 heq
      simp [h1, h2]
  rw [hcongr]
  exact (List.Nodup.erase_eq_filter hnodup c).symm

theorem keepAfterReturn_eq_erase
    {pool : List Card} (hw : WellFormed pool)
    {id1 id2 : Nat} {c1 c2 : Card}
    (hne : id1 ≠ id2)
    (hf1 : findById pool id1 = some c1)
    (hf2 : findById pool id2 = some c2) :
    keepAfterReturn pool id1 id2 = (pool.erase c1).erase c2 := by
  have hc1 : c1 ∈ pool := findById_mem hf1
  have hc2 : c2 ∈ pool := findById_mem hf2
  have hid1 : c1.id = id1 := findById_id hf1
  have hid2 : c2.id = id2 := findById_id hf2
  have hneCards : c1 ≠ c2 := by
    intro h
    apply hne
    calc
      id1 = c1.id := hid1.symm
      _ = c2.id := by simp [h]
      _ = id2 := hid2
  have hnodup : pool.Nodup := wellFormed_nodup hw
  have hkeep :
      keepAfterReturn pool id1 id2 =
        (pool.filter (fun d => d.id != id1)).filter (fun d => d.id != id2) := by
    simp [keepAfterReturn, List.filter_filter, Bool.and_comm]
  have hf1' : pool.filter (fun d => d.id != id1) = pool.erase c1 := by
    simpa [hid1] using filter_id_ne_eq_erase hw hc1
  have hc2erase : c2 ∈ pool.erase c1 :=
    (List.mem_erase_of_ne hneCards.symm).2 hc2
  have hwErase : WellFormed (pool.erase c1) := by
    -- ids of erase c1 are a sublist of ids, hence Nodup
    have hsub : (cardIds (pool.erase c1)).Sublist (cardIds pool) := by
      -- erase removes one card, so ids lose one occurrence
      have : (pool.erase c1).Sublist pool := List.erase_sublist
      exact List.Sublist.map (·.id) this
    exact List.Nodup.sublist hsub hw
  have hf2' :
      (pool.erase c1).filter (fun d => d.id != id2) = (pool.erase c1).erase c2 := by
    simpa [hid2] using filter_id_ne_eq_erase hwErase hc2erase
  calc
    keepAfterReturn pool id1 id2
        = (pool.filter (fun d => d.id != id1)).filter (fun d => d.id != id2) := hkeep
    _ = (pool.erase c1).filter (fun d => d.id != id2) := by simp [hf1']
    _ = (pool.erase c1).erase c2 := hf2'

theorem keep_append_returned_perm
    {pool : List Card} (hw : WellFormed pool)
    {id1 id2 : Nat} {c1 c2 : Card}
    (hne : id1 ≠ id2)
    (hf1 : findById pool id1 = some c1)
    (hf2 : findById pool id2 = some c2) :
    (keepAfterReturn pool id1 id2 ++ [c1, c2]).Perm pool := by
  have hc1 : c1 ∈ pool := findById_mem hf1
  have hc2 : c2 ∈ pool := findById_mem hf2
  have hneCards : c1 ≠ c2 := by
    intro h
    apply hne
    have := congrArg Card.id h
    exact (findById_id hf1).symm.trans (this.trans (findById_id hf2))
  have hc2erase : c2 ∈ pool.erase c1 :=
    (List.mem_erase_of_ne hneCards.symm).2 hc2
  have hkeep := keepAfterReturn_eq_erase hw hne hf1 hf2
  have p1 : pool.Perm (c1 :: pool.erase c1) := List.perm_cons_erase hc1
  have p2 : (pool.erase c1).Perm (c2 :: (pool.erase c1).erase c2) :=
    List.perm_cons_erase hc2erase
  have p3 : pool.Perm (c1 :: c2 :: (pool.erase c1).erase c2) :=
    p1.trans (p2.cons c1)
  have p4 : (c1 :: c2 :: (pool.erase c1).erase c2).Perm
      ((pool.erase c1).erase c2 ++ [c1, c2]) := by
    -- [c1,c2] ++ rest  ~  rest ++ [c1,c2]
    have : (c1 :: c2 :: (pool.erase c1).erase c2) =
        [c1, c2] ++ (pool.erase c1).erase c2 := rfl
    rw [this]
    exact List.perm_append_comm
  have p5 : ((pool.erase c1).erase c2 ++ [c1, c2]).Perm
      (keepAfterReturn pool id1 id2 ++ [c1, c2]) := by
    simp [hkeep]
  exact (p5.symm.trans p4.symm).trans p3.symm

theorem keepAfterReturn_length_of_wellFormed
    {hand drawn : List Card} (hw : WellFormed (hand ++ drawn))
    {id1 id2 : Nat} {c1 c2 : Card}
    (hdrawn : drawn.length = 2)
    (hne : id1 ≠ id2)
    (hf1 : findById (hand ++ drawn) id1 = some c1)
    (hf2 : findById (hand ++ drawn) id2 = some c2) :
    (keepAfterReturn (hand ++ drawn) id1 id2).length = hand.length := by
  have hperm := keep_append_returned_perm hw hne hf1 hf2
  have hlen := hperm.length_eq
  simp [List.length_append] at hlen
  have hpool : (hand ++ drawn).length = hand.length + 2 := by
    simp [List.length_append, hdrawn]
  omega

theorem returnCards_success_perm
    {hand drawn deck : List Card}
    (hw : WellFormed (hand ++ drawn ++ deck))
    {id1 id2 : Nat} {seeds : List Nat} {hand' deck' : List Card}
    (_hdrawn : drawn.length = 2)
    (hok : returnCards hand drawn deck id1 id2 seeds = .accepted hand' deck') :
    (hand' ++ deck').Perm (hand ++ drawn ++ deck) ∧
      hand'.length = hand.length ∧
      deck'.length = deck.length + 2 := by
  unfold returnCards at hok
  by_cases hne : id1 = id2
  · simp [hne] at hok
  · simp [hne] at hok
    cases hf1 : findById (hand ++ drawn) id1 with
    | none =>
      simp [hf1] at hok
    | some c1 =>
      cases hf2 : findById (hand ++ drawn) id2 with
      | none =>
        simp [hf1, hf2] at hok
      | some c2 =>
        simp [hf1, hf2] at hok
        by_cases hkeepNe : (keepAfterReturn (hand ++ drawn) id1 id2).length ≠ hand.length
        · simp [hkeepNe] at hok
        · have hkeepLen : (keepAfterReturn (hand ++ drawn) id1 id2).length = hand.length := by
            omega
          simp [hkeepLen] at hok
          cases hok with
          | intro hhand hdeck =>
            subst hhand
            subst hdeck
            have hwPool : WellFormed (hand ++ drawn) :=
              (wellFormed_append (xs := hand ++ drawn) (ys := deck) (by
                simpa [List.append_assoc] using hw)).1
            have hpermKeep := keep_append_returned_perm hwPool hne hf1 hf2
            have hshuf := fisherYates_perm (deck ++ [c1, c2]) seeds
            have hlenShuf := fisherYates_length (deck ++ [c1, c2]) seeds
            refine ⟨?_, hkeepLen, ?_⟩
            · have p1 :
                  (keepAfterReturn (hand ++ drawn) id1 id2 ++
                      fisherYates (deck ++ [c1, c2]) seeds).Perm
                    (keepAfterReturn (hand ++ drawn) id1 id2 ++ (deck ++ [c1, c2])) :=
                hshuf.append_left _
              have p2 :
                  (keepAfterReturn (hand ++ drawn) id1 id2 ++ (deck ++ [c1, c2])).Perm
                    (keepAfterReturn (hand ++ drawn) id1 id2 ++ ([c1, c2] ++ deck)) :=
                (List.perm_append_comm (l₁ := deck) (l₂ := [c1, c2])).append_left _
              have p3 :
                  (keepAfterReturn (hand ++ drawn) id1 id2 ++ ([c1, c2] ++ deck)).Perm
                    ((keepAfterReturn (hand ++ drawn) id1 id2 ++ [c1, c2]) ++ deck) :=
                List.Perm.of_eq (by simp [List.append_assoc])
              have p4 :
                  ((keepAfterReturn (hand ++ drawn) id1 id2 ++ [c1, c2]) ++ deck).Perm
                    ((hand ++ drawn) ++ deck) :=
                hpermKeep.append_right _
              exact ((p1.trans p2).trans p3).trans p4
            · simp [hlenShuf, List.length_append]

theorem completeExchange_success_inv
    {hand deck : List Card}
    (hw : WellFormed (hand ++ deck))
    {id1 id2 : Nat} {seeds : List Nat} {hand' deck' : List Card}
    (hok : completeExchange hand deck id1 id2 seeds = some (hand', deck')) :
    (hand' ++ deck').Perm (hand ++ deck) ∧
      hand'.length = hand.length ∧
      deck'.length = deck.length := by
  unfold completeExchange at hok
  cases hd : drawCards deck 2 with
  | none =>
    simp [hd] at hok
  | some pair =>
    cases pair with
    | mk drawn rest =>
      simp [hd] at hok
      have hdraw := drawCards_two hd
      have hw' : WellFormed (hand ++ drawn ++ rest) := by
        simpa [List.append_assoc, hdraw.2.2] using hw
      cases hr : returnCards hand drawn rest id1 id2 seeds with
      | rejected =>
        simp [hr] at hok
      | accepted h d =>
        simp [hr] at hok
        cases hok with
        | intro hh hdck =>
          subst hh
          subst hdck
          have hs := returnCards_success_perm hw' hdraw.1 hr
          refine ⟨?_, hs.2.1, ?_⟩
          · simpa [hdraw.2.2, List.append_assoc] using hs.1
          · have hrest : rest.length = deck.length - 2 := hdraw.2.1
            have hdeck2 : 2 ≤ deck.length := by
              have happ : drawn ++ rest = deck := hdraw.2.2
              have hlen := congrArg List.length happ
              simp [List.length_append, hdraw.1] at hlen
              omega
            have hdeckLen : d.length = rest.length + 2 := hs.2.2
            omega

/-- Returning a card id that is neither held nor drawn is rejected. -/
theorem returnCards_rejects_foreign_id
    {hand drawn deck : List Card} {id1 id2 : Nat} {seeds : List Nat}
    (hforeign : findById (hand ++ drawn) id1 = none ∨
      findById (hand ++ drawn) id2 = none) :
    returnCards hand drawn deck id1 id2 seeds = .rejected := by
  unfold returnCards
  split
  · rfl
  · cases hforeign with
    | inl h1 =>
      simp [h1]
    | inr h2 =>
      cases hf1 : findById (hand ++ drawn) id1 <;> simp [hf1, h2]

theorem applyReturnState_rejects_foreign_id
    (s : ExchangeState) {id1 id2 : Nat} {seeds : List Nat}
    (hforeign : findById (s.hand ++ s.drawn) id1 = none ∨
      findById (s.hand ++ s.drawn) id2 = none) :
    applyReturnState s id1 id2 seeds = s := by
  unfold applyReturnState
  simp [returnCards_rejects_foreign_id hforeign]

theorem returnCards_rejects_duplicate_ids
    {hand drawn deck : List Card} {id : Nat} {seeds : List Nat} :
    returnCards hand drawn deck id id seeds = .rejected := by
  simp [returnCards]

end AmbassadorExchange
