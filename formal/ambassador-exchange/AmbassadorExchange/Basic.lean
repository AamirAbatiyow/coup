/-
  Card model matching `@coup/engine`.

  The TypeScript engine represents a card as `{ id, role }` and identifies
  cards during Ambassador Exchange by `id`. Roles are retained so the Lean
  model stays faithful to duplicate-role edge cases (two Dukes in hand+draw).
-/

namespace AmbassadorExchange

inductive Role where
  | duke
  | assassin
  | captain
  | ambassador
  | contessa
  deriving DecidableEq, Repr, Inhabited

instance : BEq Role where
  beq a b := decide (a = b)

instance : LawfulBEq Role where
  eq_of_beq h := of_decide_eq_true h
  rfl := decide_eq_true rfl

structure Card where
  id : Nat
  role : Role
  deriving DecidableEq, Repr, Inhabited

instance : BEq Card where
  beq a b := decide (a = b)

instance : LawfulBEq Card where
  eq_of_beq h := of_decide_eq_true h
  rfl := decide_eq_true rfl

def cardIds (cards : List Card) : List Nat :=
  cards.map (·.id)

/-- Engine invariant: every card id in play is unique. Role duplicates are legal. -/
def WellFormed (cards : List Card) : Prop :=
  (cardIds cards).Nodup

def findById (cards : List Card) (id : Nat) : Option Card :=
  cards.find? (fun c => c.id == id)

/-- Same filter the engine uses in `applyReturnCards`. -/
def keepAfterReturn (pool : List Card) (id1 id2 : Nat) : List Card :=
  pool.filter (fun c => c.id != id1 && c.id != id2)

theorem cardIds_length (cards : List Card) : (cardIds cards).length = cards.length :=
  List.length_map _

theorem mem_cardIds {cards : List Card} {c : Card} (h : c ∈ cards) : c.id ∈ cardIds cards :=
  List.mem_map.2 ⟨c, h, rfl⟩

theorem findById_mem {cards : List Card} {id : Nat} {c : Card}
    (h : findById cards id = some c) : c ∈ cards := by
  unfold findById at h
  exact List.mem_of_find?_eq_some h

theorem findById_id {cards : List Card} {id : Nat} {c : Card}
    (h : findById cards id = some c) : c.id = id := by
  unfold findById at h
  have hp : (c.id == id) = true :=
    @List.find?_some Card (fun d => d.id == id) c cards h
  exact eq_of_beq hp

theorem findById_none_iff {cards : List Card} {id : Nat} :
    findById cards id = none ↔ ∀ c, c ∈ cards → c.id ≠ id := by
  unfold findById
  constructor
  · intro h c hc hid
    have := (List.find?_eq_none).1 h c hc
    simp [hid] at this
  · intro h
    refine (List.find?_eq_none).2 ?_
    intro c hc
    have : c.id ≠ id := h c hc
    simp [this]

theorem findById_isSome_of_mem {cards : List Card} {c : Card} (hc : c ∈ cards) :
    (findById cards c.id).isSome = true := by
  unfold findById
  exact (List.find?_isSome).2 ⟨c, hc, by simp⟩

theorem nodup_count_le_one {α : Type} [BEq α] [LawfulBEq α] {xs : List α}
    (hn : xs.Nodup) (a : α) : xs.count a ≤ 1 := by
  induction xs with
  | nil => simp
  | cons x xs ih =>
    have hx : x ∉ xs ∧ xs.Nodup := List.nodup_cons.1 hn
    by_cases h : x = a
    · subst h
      have hz : xs.count x = 0 := List.count_eq_zero.2 hx.1
      simp [hz]
    · have hb : (x == a) = false := by simp [h]
      simpa [List.count_cons, hb] using ih hx.2

theorem wellFormed_id_count_le_one {cards : List Card} (hw : WellFormed cards)
    (id : Nat) : (cardIds cards).count id ≤ 1 :=
  nodup_count_le_one hw id

theorem count_id_eq_countP (cards : List Card) (id : Nat) :
    (cardIds cards).count id = cards.countP (fun c => c.id == id) := by
  induction cards with
  | nil =>
    simp [cardIds]
  | cons c cs ih =>
    unfold cardIds
    simp [List.count_cons, List.countP_cons]
    exact ih

theorem filter_id_eq_nil_of_not_mem {cards : List Card} {id : Nat}
    (h : id ∉ cardIds cards) :
    cards.filter (fun d => d.id == id) = [] := by
  refine List.filter_eq_nil_iff.2 ?_
  intro d hd
  have : d.id ≠ id := by
    intro hid
    exact h (hid ▸ mem_cardIds hd)
  simp [this]

theorem wellFormed_filter_id {cards : List Card} (hw : WellFormed cards)
    {c : Card} (hc : c ∈ cards) :
    cards.filter (fun d => d.id == c.id) = [c] := by
  induction cards generalizing c with
  | nil =>
    cases hc
  | cons x xs ih =>
    have hx : x.id ∉ cardIds xs ∧ (cardIds xs).Nodup := by
      simpa [WellFormed, cardIds] using (List.nodup_cons.1 hw)
    have hmem : c = x ∨ c ∈ xs := List.mem_cons.1 hc
    cases hmem with
    | inl heq =>
      subst heq
      have htail : xs.filter (fun d => d.id == c.id) = [] :=
        filter_id_eq_nil_of_not_mem hx.1
      simp [List.filter, htail]
    | inr hin =>
      have hne : x.id ≠ c.id := by
        intro hid
        exact hx.1 (hid ▸ mem_cardIds hin)
      have ih' := ih hx.2 hin
      have hbeq : (x.id == c.id) = false := by simp [hne]
      simp [List.filter, hbeq, ih']

theorem mem_keepAfterReturn {pool : List Card} {id1 id2 : Nat} {c : Card} :
    c ∈ keepAfterReturn pool id1 id2 ↔ c ∈ pool ∧ c.id ≠ id1 ∧ c.id ≠ id2 := by
  simp [keepAfterReturn, List.mem_filter, bne_iff_ne]

theorem wellFormed_nodup {cards : List Card} (hw : WellFormed cards) : cards.Nodup := by
  induction cards with
  | nil => exact List.nodup_nil
  | cons c cs ih =>
    have hx : c.id ∉ cardIds cs ∧ (cardIds cs).Nodup := by
      simpa [WellFormed, cardIds] using (List.nodup_cons.1 hw)
    refine List.nodup_cons.2 ⟨?_, ih hx.2⟩
    intro hmem
    exact hx.1 (mem_cardIds hmem)

theorem wellFormed_eq_of_id {cards : List Card} (hw : WellFormed cards)
    {c d : Card} (hc : c ∈ cards) (hd : d ∈ cards) (hid : c.id = d.id) : c = d := by
  have hfilter := wellFormed_filter_id hw hc
  have : d ∈ cards.filter (fun x => x.id == c.id) := by
    simp [List.mem_filter, hd, hid]
  have hd' : d = c := by
    simpa [hfilter] using this
  exact hd'.symm

theorem wellFormed_append {xs ys : List Card}
    (h : WellFormed (xs ++ ys)) : WellFormed xs ∧ WellFormed ys := by
  have hn : (cardIds xs ++ cardIds ys).Nodup := by
    simpa [WellFormed, cardIds, List.map_append] using h
  have := List.nodup_append.1 hn
  exact ⟨this.1, this.2.1⟩

theorem wellFormed_take_drop {cards : List Card} (hw : WellFormed cards) (n : Nat) :
    WellFormed (cards.take n) ∧ WellFormed (cards.drop n) := by
  have : WellFormed (cards.take n ++ cards.drop n) := by
    simpa [List.take_append_drop] using hw
  exact wellFormed_append this

theorem findById_eq_of_wellFormed {cards : List Card} (hw : WellFormed cards)
    {id : Nat} {c d : Card}
    (hf : findById cards id = some c) (hd : d ∈ cards) (hid : d.id = id) : d = c := by
  have hc := findById_mem hf
  have hidc := findById_id hf
  exact wellFormed_eq_of_id hw hd hc (hid.trans hidc.symm)

end AmbassadorExchange
