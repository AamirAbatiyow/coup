/-
  List and player-update lemmas used by the conservation proofs.
-/

import CoupConservation.State

namespace Coup

theorem perm_eraseIdx_getElem {α : Type} (l : List α) (i : Nat) (h : i < l.length) :
    (l.eraseIdx i ++ [l[i]]).Perm l := by
  have hdrop : l.drop i = l[i] :: l.drop (i + 1) := List.drop_eq_getElem_cons h
  have hl : l.take i ++ l[i] :: l.drop (i + 1) = l := by
    rw [← hdrop, List.take_append_drop]
  rw [List.eraseIdx_eq_take_drop_succ]
  have hassoc :
      l.take i ++ l.drop (i + 1) ++ [l[i]] =
        l.take i ++ (l.drop (i + 1) ++ [l[i]]) := by
    simp [List.append_assoc]
  rw [hassoc]
  have hswap : (l.drop (i + 1) ++ [l[i]]).Perm ([l[i]] ++ l.drop (i + 1)) :=
    List.perm_append_comm
  have hperm := List.Perm.append_left (l.take i) hswap
  have hcons :
      l.take i ++ ([l[i]] ++ l.drop (i + 1)) =
        l.take i ++ l[i] :: l.drop (i + 1) :=
    rfl
  rw [hcons, hl] at hperm
  exact hperm

theorem perm_eraseIdx_card (l : List Card) (i : Nat) (c : Card)
    (h : l[i]? = some c) :
    (l.eraseIdx i ++ [c]).Perm l := by
  have hi : i < l.length := (List.getElem?_eq_some_iff.mp h).1
  have hc : l[i] = c := (List.getElem?_eq_some_iff.mp h).2
  simpa [hc] using perm_eraseIdx_getElem l i hi

theorem packedPlayers_set (ps : List Player) (i : Nat) (p : Player) (h : i < ps.length) :
    packedPlayers (ps.set i p) =
      packedPlayers (ps.take i) ++ (p.influences ++ p.revealed) ++ packedPlayers (ps.drop (i + 1)) := by
  induction ps generalizing i p with
  | nil => cases h
  | cons q qs ih =>
    cases i with
    | zero =>
      simp [List.set, List.take, List.drop, packedPlayers]
    | succ i =>
      have hi : i < qs.length := Nat.lt_of_succ_lt_succ h
      simp [List.set, List.take, List.drop, packedPlayers, ih i p hi, List.append_assoc]

theorem packedPlayers_split (ps : List Player) (i : Nat) (h : i < ps.length) :
    packedPlayers ps =
      packedPlayers (ps.take i) ++ (ps[i].influences ++ ps[i].revealed) ++
        packedPlayers (ps.drop (i + 1)) := by
  induction ps generalizing i with
  | nil => cases h
  | cons q qs ih =>
    cases i with
    | zero =>
      simp [List.take, List.drop, packedPlayers]
    | succ i =>
      have hi : i < qs.length := Nat.lt_of_succ_lt_succ h
      simp [List.take, List.drop, packedPlayers, ih i hi, List.append_assoc]

theorem influencesOf_set (ps : List Player) (i : Nat) (p : Player) (h : i < ps.length) :
    influencesOf (ps.set i p) =
      influencesOf (ps.take i) ++ p.influences ++ influencesOf (ps.drop (i + 1)) := by
  induction ps generalizing i p with
  | nil => cases h
  | cons q qs ih =>
    cases i with
    | zero =>
      simp [List.set, List.take, List.drop, influencesOf]
    | succ i =>
      have hi : i < qs.length := Nat.lt_of_succ_lt_succ h
      simp [List.set, List.take, List.drop, influencesOf, ih i p hi, List.append_assoc]

theorem revealedOf_set (ps : List Player) (i : Nat) (p : Player) (h : i < ps.length) :
    revealedOf (ps.set i p) =
      revealedOf (ps.take i) ++ p.revealed ++ revealedOf (ps.drop (i + 1)) := by
  induction ps generalizing i p with
  | nil => cases h
  | cons q qs ih =>
    cases i with
    | zero =>
      simp [List.set, List.take, List.drop, revealedOf]
    | succ i =>
      have hi : i < qs.length := Nat.lt_of_succ_lt_succ h
      simp [List.set, List.take, List.drop, revealedOf, ih i p hi, List.append_assoc]

theorem influencesOf_split (ps : List Player) (i : Nat) (h : i < ps.length) :
    influencesOf ps =
      influencesOf (ps.take i) ++ ps[i].influences ++ influencesOf (ps.drop (i + 1)) := by
  induction ps generalizing i with
  | nil => cases h
  | cons q qs ih =>
    cases i with
    | zero =>
      simp [List.take, List.drop, influencesOf]
    | succ i =>
      have hi : i < qs.length := Nat.lt_of_succ_lt_succ h
      simp [List.take, List.drop, influencesOf, ih i hi, List.append_assoc]

theorem revealedOf_split (ps : List Player) (i : Nat) (h : i < ps.length) :
    revealedOf ps =
      revealedOf (ps.take i) ++ ps[i].revealed ++ revealedOf (ps.drop (i + 1)) := by
  induction ps generalizing i with
  | nil => cases h
  | cons q qs ih =>
    cases i with
    | zero =>
      simp [List.take, List.drop, revealedOf]
    | succ i =>
      have hi : i < qs.length := Nat.lt_of_succ_lt_succ h
      simp [List.take, List.drop, revealedOf, ih i hi, List.append_assoc]

theorem getElem?_eq_getElem' {α : Type} {l : List α} {i : Nat} (h : i < l.length) :
    l[i]? = some l[i] :=
  List.getElem?_eq_getElem h

theorem length_set_eq (ps : List Player) (i : Nat) (p : Player) :
    (ps.set i p).length = ps.length :=
  List.length_set

theorem mem_set_cases {ps : List Player} {i : Nat} {p q : Player}
    (hi : i < ps.length) (hq : q ∈ ps.set i p) :
    q = p ∨ q ∈ ps := by
  induction ps generalizing i with
  | nil => cases hi
  | cons r rs ih =>
    cases i with
    | zero =>
      simp [List.set] at hq
      cases hq with
      | inl h => exact Or.inl h
      | inr h => exact Or.inr (List.mem_cons_of_mem r h)
    | succ i =>
      have hi' : i < rs.length := Nat.lt_of_succ_lt_succ hi
      simp [List.set] at hq
      cases hq with
      | inl h =>
        subst h
        exact Or.inr List.mem_cons_self
      | inr h =>
        cases ih hi' h with
        | inl hp => exact Or.inl hp
        | inr hm => exact Or.inr (List.mem_cons_of_mem r hm)

theorem coins_nonneg_set {ps : List Player} {i : Nat} {p : Player}
    (hnn : ∀ q ∈ ps, 0 ≤ q.coins) (hp : 0 ≤ p.coins) :
    ∀ q ∈ ps.set i p, 0 ≤ q.coins := by
  intro q hq
  by_cases hi : i < ps.length
  · cases mem_set_cases hi hq with
    | inl heq => simpa [heq] using hp
    | inr hmem => exact hnn q hmem
  · have : ps.set i p = ps := List.set_eq_of_length_le (Nat.le_of_not_gt hi)
    simpa [this] using hnn q (by simpa [this] using hq)

theorem sum_set_le {xs : List Nat} {i v : Nat}
    (hi : i < xs.length) (hle : v ≤ xs[i]) :
    (xs.set i v).sum ≤ xs.sum := by
  induction xs generalizing i with
  | nil => cases hi
  | cons x xs ih =>
    cases i with
    | zero =>
      have hle0 : v ≤ x := by simpa using hle
      change (v :: xs).sum ≤ (x :: xs).sum
      rw [List.sum_cons, List.sum_cons]
      exact Nat.add_le_add_right hle0 xs.sum
    | succ i =>
      have hi' : i < xs.length := Nat.lt_of_succ_lt_succ hi
      have hle' : v ≤ xs[i] := by simpa using hle
      change (x :: xs.set i v).sum ≤ (x :: xs).sum
      rw [List.sum_cons, List.sum_cons]
      exact Nat.add_le_add_left (ih hi' hle') x

theorem sum_set_eq {xs : List Nat} {i v : Nat}
    (hi : i < xs.length) (heq : v = xs[i]) :
    (xs.set i v).sum = xs.sum := by
  induction xs generalizing i with
  | nil => cases hi
  | cons x xs ih =>
    cases i with
    | zero =>
      have heq0 : v = x := by simpa using heq
      change (v :: xs).sum = (x :: xs).sum
      rw [List.sum_cons, List.sum_cons, heq0]
    | succ i =>
      have hi' : i < xs.length := Nat.lt_of_succ_lt_succ hi
      have heq' : v = xs[i] := by simpa using heq
      change (x :: xs.set i v).sum = (x :: xs).sum
      rw [List.sum_cons, List.sum_cons, ih hi' heq']

theorem live_sum_set_le {ps : List Player} {i : Nat} {p : Player}
    (hi : i < ps.length)
    (hle : p.influences.length ≤ ps[i].influences.length) :
    ((ps.set i p).map fun q => q.influences.length).sum ≤
      (ps.map fun q => q.influences.length).sum := by
  have hmap : (ps.set i p).map (fun q => q.influences.length) =
      (ps.map fun q => q.influences.length).set i p.influences.length :=
    List.map_set
  rw [hmap]
  have hi' : i < (ps.map fun q => q.influences.length).length := by
    simpa using hi
  have hle' : p.influences.length ≤ (ps.map fun q => q.influences.length)[i] := by
    simpa using hle
  exact sum_set_le hi' hle'

theorem live_sum_set_eq {ps : List Player} {i : Nat} {p : Player}
    (hi : i < ps.length)
    (heq : p.influences.length = ps[i].influences.length) :
    ((ps.set i p).map fun q => q.influences.length).sum =
      (ps.map fun q => q.influences.length).sum := by
  have hmap : (ps.set i p).map (fun q => q.influences.length) =
      (ps.map fun q => q.influences.length).set i p.influences.length :=
    List.map_set
  rw [hmap]
  have hi' : i < (ps.map fun q => q.influences.length).length := by
    simpa using hi
  have heq' : p.influences.length = (ps.map fun q => q.influences.length)[i] := by
    simpa using heq
  exact sum_set_eq hi' heq'

theorem min_nonneg_of_nonneg {a b : Int} (ha : 0 ≤ a) (hb : 0 ≤ b) : 0 ≤ min a b :=
  Int.le_min.mpr ⟨ha, hb⟩

theorem take_min_bounds {treasury want : Int} (ht : 0 ≤ treasury) (hw : 0 ≤ want) :
    0 ≤ min want treasury ∧ min want treasury ≤ treasury :=
  ⟨min_nonneg_of_nonneg hw ht, Int.min_le_right _ _⟩

theorem treasury_after_take {treasury want : Int} (ht : 0 ≤ treasury) (hw : 0 ≤ want) :
    0 ≤ treasury - min want treasury := by
  have h := take_min_bounds ht hw
  exact Int.sub_nonneg.mpr h.2

/-- Deal `n` hands of two cards from the front of the deck. -/
def dealHands : Nat → List Card → List (List Card) × List Card
  | 0, deck => ([], deck)
  | n + 1, deck =>
    let hand := deck.take startingInfluence
    let rest := deck.drop startingInfluence
    let (hands, leftover) := dealHands n rest
    (hand :: hands, leftover)

theorem dealHands_perm (n : Nat) (deck : List Card) :
    ((dealHands n deck).1.flatten ++ (dealHands n deck).2).Perm deck := by
  induction n generalizing deck with
  | zero =>
    simp [dealHands]
  | succ n ih =>
    simp [dealHands]
    have hrest := ih (deck.drop startingInfluence)
    have hsplit : (deck.take startingInfluence ++ deck.drop startingInfluence).Perm deck := by
      simp [List.take_append_drop]
    have hmid :
        (deck.take startingInfluence ++
            ((dealHands n (deck.drop startingInfluence)).1.flatten ++
              (dealHands n (deck.drop startingInfluence)).2)).Perm
          (deck.take startingInfluence ++ deck.drop startingInfluence) :=
      List.Perm.append_left _ hrest
    simpa [List.append_assoc] using hmid.trans hsplit

theorem dealHands_length_hands (n : Nat) (deck : List Card) :
    (dealHands n deck).1.length = n := by
  induction n generalizing deck with
  | zero => simp [dealHands]
  | succ n ih => simp [dealHands, ih]

theorem dealHands_hand_length (n : Nat) (deck : List Card)
    (h : startingInfluence * n ≤ deck.length) :
    ∀ hand ∈ (dealHands n deck).1, hand.length = startingInfluence := by
  induction n generalizing deck with
  | zero =>
    intro hand hmem
    simp [dealHands] at hmem
  | succ n ih =>
    intro hand hmem
    simp [dealHands] at hmem
    cases hmem with
    | inl hhead =>
      subst hhead
      have hpos : 1 ≤ n + 1 := Nat.succ_le_succ (Nat.zero_le n)
      have hmul : startingInfluence ≤ startingInfluence * (n + 1) := by
        simpa using Nat.mul_le_mul_left startingInfluence hpos
      have hlen : startingInfluence ≤ deck.length := Nat.le_trans hmul h
      simp [List.length_take, hlen]
    | inr htail =>
      have hdrop : startingInfluence * n ≤ (deck.drop startingInfluence).length := by
        have hsum : startingInfluence * n + startingInfluence ≤ deck.length := by
          simpa [Nat.mul_succ, Nat.add_comm] using h
        have hlen : startingInfluence ≤ deck.length :=
          Nat.le_trans (Nat.le_add_left startingInfluence (startingInfluence * n)) hsum
        simp [List.length_drop]
        exact Nat.le_sub_of_add_le hsum
      exact ih (deck.drop startingInfluence) hdrop hand htail

def startingCoins (nPlayers index startIndex : Nat) : Int :=
  if nPlayers = 2 ∧ index = startIndex then 1 else 2

theorem startingCoins_nonneg (nPlayers index startIndex : Nat) :
    0 ≤ startingCoins nPlayers index startIndex := by
  unfold startingCoins
  split <;> omega

def mkPlayersFrom (hands : List (List Card)) (nPlayers startIndex index : Nat) : List Player :=
  match hands with
  | [] => []
  | hand :: rest =>
    { id := index
      coins := startingCoins nPlayers index startIndex
      influences := hand
      revealed := [] } :: mkPlayersFrom rest nPlayers startIndex (index + 1)

def mkPlayers (hands : List (List Card)) (nPlayers startIndex : Nat) : List Player :=
  mkPlayersFrom hands nPlayers startIndex 0

theorem mkPlayersFrom_length (hands : List (List Card)) (n start index : Nat) :
    (mkPlayersFrom hands n start index).length = hands.length := by
  induction hands generalizing index with
  | nil => simp [mkPlayersFrom]
  | cons h hs ih => simp [mkPlayersFrom, ih]

theorem mkPlayers_length (hands : List (List Card)) (n start : Nat) :
    (mkPlayers hands n start).length = hands.length :=
  mkPlayersFrom_length hands n start 0

theorem mkPlayersFrom_coins_nonneg (hands : List (List Card)) (n start index : Nat) :
    ∀ p ∈ mkPlayersFrom hands n start index, 0 ≤ p.coins := by
  induction hands generalizing index with
  | nil =>
    intro p hp
    simp [mkPlayersFrom] at hp
  | cons h hs ih =>
    intro p hp
    simp [mkPlayersFrom] at hp
    cases hp with
    | inl heq =>
      subst heq
      exact startingCoins_nonneg n index start
    | inr hmem =>
      exact ih (index + 1) p hmem

theorem mkPlayers_coins_nonneg (hands : List (List Card)) (n start : Nat) :
    ∀ p ∈ mkPlayers hands n start, 0 ≤ p.coins :=
  mkPlayersFrom_coins_nonneg hands n start 0

theorem revealedOf_mkPlayersFrom (hands : List (List Card)) (n start index : Nat) :
    revealedOf (mkPlayersFrom hands n start index) = [] := by
  induction hands generalizing index with
  | nil => simp [mkPlayersFrom, revealedOf]
  | cons h hs ih => simp [mkPlayersFrom, revealedOf, ih]

theorem mkPlayers_revealed_nil (hands : List (List Card)) (n start : Nat) :
    revealedOf (mkPlayers hands n start) = [] :=
  revealedOf_mkPlayersFrom hands n start 0

theorem influencesOf_mkPlayersFrom (hands : List (List Card)) (n start index : Nat) :
    influencesOf (mkPlayersFrom hands n start index) = hands.flatten := by
  induction hands generalizing index with
  | nil => simp [mkPlayersFrom, influencesOf]
  | cons h hs ih => simp [mkPlayersFrom, influencesOf, ih]

theorem influencesOf_mkPlayers (hands : List (List Card)) (n start : Nat) :
    influencesOf (mkPlayers hands n start) = hands.flatten :=
  influencesOf_mkPlayersFrom hands n start 0

def paidCoinsFrom (nPlayers startIndex index : Nat) : Nat → Int
  | 0 => 0
  | k + 1 => startingCoins nPlayers index startIndex + paidCoinsFrom nPlayers startIndex (index + 1) k

def paidCoins (n start : Nat) : Int :=
  paidCoinsFrom n start 0 n

theorem paidCoinsFrom_nonneg (n start index k : Nat) :
    0 ≤ paidCoinsFrom n start index k := by
  induction k generalizing index with
  | zero => simp [paidCoinsFrom]
  | succ k ih =>
    simp [paidCoinsFrom]
    exact Int.add_nonneg (startingCoins_nonneg n index start) (ih (index + 1))

theorem paidCoins_nonneg (n start : Nat) : 0 ≤ paidCoins n start :=
  paidCoinsFrom_nonneg n start 0 n

theorem mkPlayersFrom_coins_sum (hands : List (List Card)) (n start index : Nat) :
    ((mkPlayersFrom hands n start index).map fun p => p.coins).sum =
      paidCoinsFrom n start index hands.length := by
  induction hands generalizing index with
  | nil => simp [mkPlayersFrom, paidCoinsFrom]
  | cons h hs ih =>
    simp [mkPlayersFrom, paidCoinsFrom, List.sum_cons, ih]

theorem mkPlayers_coins_sum (hands : List (List Card)) (n start : Nat) :
    ((mkPlayers hands n start).map fun p => p.coins).sum = paidCoinsFrom n start 0 hands.length :=
  mkPlayersFrom_coins_sum hands n start 0

/-- Replace seat `i` while leaving every other player unchanged. -/
theorem allCards_set_players
    (s : GameState) (i : Nat) (p : Player)
    (hi : i < s.players.length) :
    allCards { s with players := s.players.set i p } =
      influencesOf (s.players.take i) ++ p.influences ++ influencesOf (s.players.drop (i + 1)) ++
        pendingCards s.phase ++
        revealedOf (s.players.take i) ++ p.revealed ++ revealedOf (s.players.drop (i + 1)) ++
        s.deck := by
  simp [allCards, handCards, revealedCards, influencesOf_set s.players i p hi,
    revealedOf_set s.players i p hi, List.append_assoc]

theorem allCards_split_player (s : GameState) (i : Nat) (hi : i < s.players.length) :
    allCards s =
      influencesOf (s.players.take i) ++ s.players[i].influences ++
        influencesOf (s.players.drop (i + 1)) ++ pendingCards s.phase ++
        revealedOf (s.players.take i) ++ s.players[i].revealed ++
        revealedOf (s.players.drop (i + 1)) ++ s.deck := by
  simp [allCards, handCards, revealedCards, influencesOf_split s.players i hi,
    revealedOf_split s.players i hi, List.append_assoc]

end Coup
