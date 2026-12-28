/-
  Fisher–Yates shuffle matching `packages/coup-engine/src/rng.ts`.

  TypeScript:
    for i from length-1 down to 1:
      j = randomInt(rng, i+1)   -- j ∈ [0, i]
      swap i and j

  The Lean model consumes an arbitrary finite seed sequence. Each seed is
  reduced modulo the current prefix length, so every seed sequence is a
  well-defined shuffle. Extra seeds are ignored; a short seed list leaves
  the remaining prefix unshuffled. Both cases remain permutations.
-/

namespace AmbassadorExchange

variable {α : Type}

/-- Swap two in-range indices. Out-of-range indices leave the list unchanged. -/
def swapAt (xs : List α) (i j : Nat) : List α :=
  if hi : i < xs.length then
    if hj : j < xs.length then
      (xs.set i xs[j]).set j xs[i]
    else
      xs
  else
    xs

theorem swapAt_length (xs : List α) (i j : Nat) :
    (swapAt xs i j).length = xs.length := by
  unfold swapAt
  split
  · split
    · simp [List.length_set]
    · rfl
  · rfl

theorem swapAt_perm (xs : List α) (i j : Nat) :
    (swapAt xs i j).Perm xs := by
  unfold swapAt
  split
  · rename_i hi
    split
    · rename_i hj
      exact List.set_set_perm hi hj
    · exact List.Perm.refl _
  · exact List.Perm.refl _

/-- Fuel-driven Fisher–Yates. `fuel` is initialized to `xs.length`. -/
def fisherYatesFuel : Nat → List α → List Nat → List α
  | 0, xs, _ => xs
  | _ + 1, xs, [] => xs
  | n + 1, xs, s :: ss =>
    if xs.length ≤ 1 then
      xs
    else
      let i := xs.length - 1
      let j := s % xs.length
      let swapped := swapAt xs i j
      fisherYatesFuel n (swapped.take i) ss ++ swapped.drop i

/-- Shuffle `xs` with a finite seed sequence. -/
def fisherYates (xs : List α) (seeds : List Nat) : List α :=
  fisherYatesFuel xs.length xs seeds

theorem fisherYatesFuel_length (fuel : Nat) (xs : List α) (seeds : List Nat) :
    (fisherYatesFuel fuel xs seeds).length = xs.length := by
  induction fuel generalizing xs seeds with
  | zero =>
    simp [fisherYatesFuel]
  | succ n ih =>
    cases seeds with
    | nil =>
      simp [fisherYatesFuel]
    | cons s ss =>
      by_cases hlen : xs.length ≤ 1
      · simp [fisherYatesFuel, hlen]
      · have hswap :
            (swapAt xs (xs.length - 1) (s % xs.length)).length = xs.length :=
          swapAt_length _ _ _
        have htake :
            ((swapAt xs (xs.length - 1) (s % xs.length)).take (xs.length - 1)).length
              = xs.length - 1 := by
          rw [List.length_take, hswap]
          exact Nat.min_eq_left (Nat.sub_le xs.length 1)
        have hdrop :
            ((swapAt xs (xs.length - 1) (s % xs.length)).drop (xs.length - 1)).length
              = 1 := by
          rw [List.length_drop, hswap]
          omega
        simp [fisherYatesFuel, hlen, List.length_append, ih, htake, hdrop]
        omega

theorem fisherYatesFuel_perm (fuel : Nat) (xs : List α) (seeds : List Nat) :
    (fisherYatesFuel fuel xs seeds).Perm xs := by
  induction fuel generalizing xs seeds with
  | zero =>
    simp [fisherYatesFuel]
  | succ n ih =>
    cases seeds with
    | nil =>
      simp [fisherYatesFuel]
    | cons s ss =>
      by_cases hlen : xs.length ≤ 1
      · simp [fisherYatesFuel, hlen]
      · let i := xs.length - 1
        let j := s % xs.length
        let swapped := swapAt xs i j
        have hswap : swapped.Perm xs := swapAt_perm xs i j
        have hsplit : swapped.take i ++ swapped.drop i = swapped :=
          List.take_append_drop i swapped
        have hpref :
            (fisherYatesFuel n (swapped.take i) ss).Perm (swapped.take i) :=
          ih (swapped.take i) ss
        have happ :
            (fisherYatesFuel n (swapped.take i) ss ++ swapped.drop i).Perm
              (swapped.take i ++ swapped.drop i) :=
          List.Perm.append_right _ hpref
        have hstep :
            (fisherYatesFuel (n + 1) xs (s :: ss)).Perm swapped := by
          simp [fisherYatesFuel, hlen]
          exact happ.trans (List.Perm.of_eq hsplit)
        exact hstep.trans hswap

theorem fisherYates_length (xs : List α) (seeds : List Nat) :
    (fisherYates xs seeds).length = xs.length :=
  fisherYatesFuel_length xs.length xs seeds

theorem fisherYates_perm (xs : List α) (seeds : List Nat) :
    (fisherYates xs seeds).Perm xs :=
  fisherYatesFuel_perm xs.length xs seeds

/--
  `shuffle_is_permutation`: Fisher–Yates over any finite seed sequence is a
  strict permutation — it preserves length and multiset (`List.Perm`).
-/
theorem shuffle_is_permutation (xs : List α) (seeds : List Nat) :
    (fisherYates xs seeds).length = xs.length ∧ (fisherYates xs seeds).Perm xs :=
  ⟨fisherYates_length xs seeds, fisherYates_perm xs seeds⟩

end AmbassadorExchange
