/-
Response-side phase soundness: pass, challenge, block, prove, concede,
reveal, and exchange returns all land in a well-formed phase.
-/

import CoupResolution.PhaseSoundness

namespace CoupResolution

set_option maxHeartbeats 1600000

/-! ### Nodup and filter facts -/

theorem eraseDups_length_le : ∀ xs : List Nat, xs.eraseDups.length ≤ xs.length
  | [] => by simp
  | a :: as => by
    rw [List.eraseDups_cons, List.length_cons, List.length_cons]
    have h1 := eraseDups_length_le (as.filter fun b => !(b == a))
    have h2 := List.length_filter_le (fun b => !(b == a)) as
    omega
termination_by xs => xs.length
decreasing_by
  exact Nat.lt_succ_of_le (List.length_filter_le _ _)

theorem filter_length_eq_all (p : Nat → Bool) (xs : List Nat)
    (hlen : (xs.filter p).length = xs.length) :
    ∀ x ∈ xs, p x = true := by
  induction xs with
  | nil =>
    intro x hmem
    cases hmem
  | cons a as ih =>
    intro x hmem
    by_cases hp : p a = true
    · have hlen' : (as.filter p).length = as.length := by
        have hcons := List.filter_cons_of_pos (p := p) (a := a) (l := as) hp
        rw [hcons, List.length_cons, List.length_cons] at hlen
        exact Nat.succ.inj hlen
      cases hmem with
      | head => exact hp
      | tail _ hx => exact ih hlen' x hx
    · have hneg : ¬ p a = true := hp
      have hlen' : (as.filter p).length = as.length + 1 := by
        rw [List.filter_cons_of_neg hneg] at hlen
        simpa [List.length_cons] using hlen
      have hle := List.length_filter_le p as
      omega

theorem nodup_of_nodupB {xs : List Nat} (h : nodupB xs = true) : xs.Nodup := by
  induction xs with
  | nil => exact List.nodup_nil
  | cons a as ih =>
    simp [nodupB] at h
    have hlenErase :
        (a :: (as.filter fun b => !(b == a)).eraseDups).length = (a :: as).length := by
      simpa [List.eraseDups_cons] using h
    simp [List.length_cons] at hlenErase
    have hfilterLen : (as.filter fun b => !(b == a)).length = as.length := by
      have hle1 := eraseDups_length_le (as.filter fun b => !(b == a))
      have hle2 := List.length_filter_le (fun b => !(b == a)) as
      omega
    have hnot : a ∉ as := by
      intro hmem
      have hall := filter_length_eq_all (fun b => !(b == a)) as hfilterLen a hmem
      simp at hall
    have hfilter : (as.filter fun b => !(b == a)) = as := by
      apply List.filter_eq_self.mpr
      intro b hb
      have hne : b ≠ a := fun eq => hnot (eq ▸ hb)
      simp [hne]
    have hnodupAs : nodupB as = true := by
      have : as.eraseDups.length = as.length := by
        simpa [hfilter] using hlenErase
      simp [nodupB, this]
    exact List.nodup_cons.mpr ⟨hnot, ih hnodupAs⟩

theorem nodup_filter (p : Nat → Bool) (xs : List Nat) (h : xs.Nodup) :
    (xs.filter p).Nodup := by
  induction xs with
  | nil => exact List.nodup_nil
  | cons a as ih =>
    have h' := List.nodup_cons.mp h
    by_cases hp : p a = true
    · have hkeep : (a :: as).filter p = a :: as.filter p := by
        simp [List.filter, hp]
      rw [hkeep]
      refine List.nodup_cons.mpr ⟨?_, ih h'.2⟩
      intro hmem
      exact h'.1 (List.mem_filter.mp hmem).1
    · have hpf : p a = false := by
        cases hpa : p a <;> simp_all
      have hdrop : (a :: as).filter p = as.filter p := by
        simp [List.filter, hpf]
      rw [hdrop]
      exact ih h'.2

theorem nodupB_filter_ne (xs : List Nat) (pid : Nat) (h : nodupB xs = true) :
    nodupB (xs.filter (· != pid)) = true :=
  nodupB_of_nodup (nodup_filter (· != pid) xs (nodup_of_nodupB h))

theorem mem_filter_ne {xs : List Nat} {pid i : Nat} :
    i ∈ xs.filter (· != pid) ↔ i ∈ xs ∧ i ≠ pid := by
  simp [List.mem_filter, bne_iff_ne]

theorem idsInRange_filter_ne (n : Nat) (xs : List Nat) (pid : Nat)
    (h : idsInRange n xs = true) :
    idsInRange n (xs.filter (· != pid)) = true := by
  rw [idsInRange, List.all_eq_true]
  intro i hi
  have hx : i ∈ xs := (List.mem_filter.mp hi).1
  have hall : ∀ x ∈ xs, decide (x < n) = true := by
    simpa [idsInRange, List.all_eq_true] using h
  exact hall i hx

theorem allLiving_filter_ne (g : Game) (xs : List Nat) (pid : Nat)
    (h : allLiving g xs = true) :
    allLiving g (xs.filter (· != pid)) = true := by
  rw [allLiving, List.all_eq_true]
  intro i hi
  have hx : i ∈ xs := (List.mem_filter.mp hi).1
  have hall := (List.all_eq_true.mp (by simpa [allLiving] using h))
  exact hall i hx

theorem all_ne_filter (xs : List Nat) (actor pid : Nat)
    (h : xs.all (· != actor) = true) :
    (xs.filter (· != pid)).all (· != actor) = true := by
  rw [List.all_eq_true]
  intro i hi
  have hx : i ∈ xs := (List.mem_filter.mp hi).1
  exact (List.all_eq_true.mp h) i hx

theorem eligible_contains_filter (g : Game) (actor : Nat) (action : Action)
    (xs : List Nat) (pid : Nat)
    (h : xs.all (fun i => (g.eligibleBlockers actor action).contains i) = true) :
    (xs.filter (· != pid)).all
      (fun i => (g.eligibleBlockers actor action).contains i) = true := by
  rw [List.all_eq_true]
  intro i hi
  have hx : i ∈ xs := (List.mem_filter.mp hi).1
  exact (List.all_eq_true.mp h) i hx

/-! ### Living and lookup helpers -/

theorem livingAt_player {g : Game} {i : Nat} (h : livingAt g i = true) :
    ∃ p, g.player? i = some p ∧ p.living = true := by
  cases hp : g.player? i with
  | none => simp [livingAt, hp] at h
  | some p =>
    refine ⟨p, rfl, ?_⟩
    simpa [livingAt, hp] using h

theorem living_two_of_winner_none (g : Game)
    (hwin : g.livingWinner = none)
    (hex : ∃ j, livingAt g j = true) :
    2 ≤ g.livingIds.length := by
  obtain ⟨j, hj⟩ := hex
  have hmem : j ∈ g.livingIds :=
    (mem_livingIds g j).2 ⟨livingAt_true_lt hj, hj⟩
  have hne : g.livingIds ≠ [] := by
    intro hnil
    simp [hnil] at hmem
  have hlen1 : g.livingIds.length ≠ 1 := by
    intro h1
    cases hl : g.livingIds with
    | nil => exact hne hl
    | cons a as =>
      cases as with
      | nil =>
        simp [Game.livingWinner, hl] at hwin
      | cons b bs =>
        simp [hl] at h1
  have hpos : 1 ≤ g.livingIds.length := by
    cases hl : g.livingIds with
    | nil => exact (hne hl).elim
    | cons a as => simp
  omega

theorem influences_le_of_player {g : Game}
    (hinfl : ∀ i p, g.player? i = some p → p.influences.length ≤ 2)
    {i : Nat} {p : Player} (hp : g.player? i = some p) :
    p.influences.length ≤ 2 :=
  hinfl i p hp

/-! ### Target facts that survive elimination -/

def targetFacts (g : Game) (actor : Nat) (action : Action) : Prop :=
  match actionTarget action with
  | none => True
  | some t => t ≠ actor ∧ t < g.players.length

theorem targetFacts_of_wellFormed (g : Game) (actor : Nat) (action : Action)
    (h : targetWellFormed g actor action = true) :
    targetFacts g actor action := by
  cases ht : actionTarget action with
  | none => simp [targetFacts, ht]
  | some t =>
    obtain ⟨hne, hlt, _⟩ := targetWellFormed_targeted g actor t action ht h
    simp [targetFacts, ht, hne, hlt]

theorem targetWellFormed_of_facts_living (g : Game) (actor t : Nat) (action : Action)
    (ht : actionTarget action = some t)
    (hf : targetFacts g actor action)
    (hl : livingAt g t = true) :
    targetWellFormed g actor action = true := by
  have hf' : t ≠ actor ∧ t < g.players.length := by
    simpa [targetFacts, ht] using hf
  cases hp : g.player? t with
  | none => simp [livingAt, hp] at hl
  | some p =>
    have hpl : p.living = true := by simpa [livingAt, hp] using hl
    simp [targetWellFormed, ht, hp, hpl, hf'.2, bne_iff_ne, hf'.1]

theorem continuationWellFormed_of_facts (g : Game) (actor : Nat) (action : Action)
    (next : Continuation)
    (hactor : actor < g.players.length)
    (hf : targetFacts g actor action)
    (hnext :
      next = .openBlockOrResolve action actor ∨
        next = .resolveAction action actor ∨
        next = .cancelAction action actor ∨
        next = .afterFailedBlockChallenge action actor) :
    continuationWellFormed g next = true := by
  have finish :
      (actor < g.players.length →
        targetWellFormed g actor action = true ∨
          (match actionTarget action with
            | none => True
            | some t => t ≠ actor ∧ t < g.players.length)) →
      continuationWellFormed g next = true := by
    intro hok
    have hdisj := hok hactor
    rcases hnext with h | h | h | h <;> subst h
    · simp [continuationWellFormed, Bool.or_eq_true, Bool.and_eq_true, decide_eq_true_eq]
      rcases hdisj with htw | hfb
      · exact Or.inl ⟨hactor, htw⟩
      · refine Or.inr ⟨hactor, ?_⟩
        cases ht : actionTarget action with
        | none => simp
        | some t =>
          have : t ≠ actor ∧ t < g.players.length := by simpa [ht] using hfb
          simp [bne_iff_ne, this.1, this.2]
    · simp [continuationWellFormed, Bool.or_eq_true, Bool.and_eq_true, decide_eq_true_eq]
      rcases hdisj with htw | hfb
      · exact Or.inl ⟨hactor, htw⟩
      · refine Or.inr ⟨hactor, ?_⟩
        cases ht : actionTarget action with
        | none => simp
        | some t =>
          have : t ≠ actor ∧ t < g.players.length := by simpa [ht] using hfb
          simp [bne_iff_ne, this.1, this.2]
    · simp [continuationWellFormed, Bool.or_eq_true, Bool.and_eq_true, decide_eq_true_eq]
      rcases hdisj with htw | hfb
      · exact Or.inl ⟨hactor, htw⟩
      · refine Or.inr ⟨hactor, ?_⟩
        cases ht : actionTarget action with
        | none => simp
        | some t =>
          have : t ≠ actor ∧ t < g.players.length := by simpa [ht] using hfb
          simp [bne_iff_ne, this.1, this.2]
    · simp [continuationWellFormed, Bool.or_eq_true, Bool.and_eq_true, decide_eq_true_eq]
      rcases hdisj with htw | hfb
      · exact Or.inl ⟨hactor, htw⟩
      · refine Or.inr ⟨hactor, ?_⟩
        cases ht : actionTarget action with
        | none => simp
        | some t =>
          have : t ≠ actor ∧ t < g.players.length := by simpa [ht] using hfb
          simp [bne_iff_ne, this.1, this.2]
  refine finish ?_
  intro _
  cases ht : actionTarget action with
  | none =>
    exact Or.inr trivial
  | some t =>
    have hf' : t ≠ actor ∧ t < g.players.length := by
      simpa [targetFacts, ht] using hf
    exact Or.inr hf'

theorem targetFacts_length (g g' : Game) (actor : Nat) (action : Action)
    (hlen : g'.players.length = g.players.length)
    (hf : targetFacts g actor action) :
    targetFacts g' actor action := by
  cases ht : actionTarget action with
  | none => simp [targetFacts, ht]
  | some t =>
    have hf' : t ≠ actor ∧ t < g.players.length := by
      simpa [targetFacts, ht] using hf
    simp [targetFacts, ht, hf'.1, hlen, hf'.2]

/-! ### Phase-only updates -/

theorem targetWellFormed_with_phase (g : Game) (phase : Phase) (actor : Nat) (action : Action) :
    targetWellFormed { g with phase := phase } actor action =
      targetWellFormed g actor action := by
  cases ht : actionTarget action with
  | none => simp [targetWellFormed, ht]
  | some t =>
    simp [targetWellFormed, ht, player_with_phase]

theorem allLiving_with_phase (g : Game) (phase : Phase) (ids : List Nat) :
    allLiving { g with phase := phase } ids = allLiving g ids := by
  simp [allLiving, player_with_phase]

theorem eligibleBlockers_with_phase (g : Game) (phase : Phase) (actor : Nat) (action : Action) :
    ({ g with phase := phase }).eligibleBlockers actor action =
      g.eligibleBlockers actor action := by
  cases action <;> simp [Game.eligibleBlockers, Game.otherLiving, livingIds_with_phase,
    player_with_phase]

/-! ### Coin-only and card-swap updates -/

theorem addCoins_influences (g : Game) (i n j : Nat) (p : Player)
    (hp : (g.addCoins i n).player? j = some p) :
    ∃ q, g.player? j = some q ∧ q.influences = p.influences := by
  by_cases h : i = j
  · subst h
    cases hq : g.player? i with
    | none =>
      have hadd : g.addCoins i n = g := by simp [Game.addCoins, hq]
      have hp' : (none : Option Player) = some p := by
        simpa [hadd, hq] using hp
      cases hp'
    | some q =>
      have hlt := player_some_lt hq
      have hs : (g.addCoins i n).player? i = some { q with coins := q.coins + n } := by
        have hq' : g.players[i]? = some q := hq
        unfold Game.addCoins Game.player? Game.setPlayer
        rw [hq']
        exact List.getElem?_set_self hlt
      have hpEq : p = { q with coins := q.coins + n } := Option.some.inj (hp.symm.trans hs)
      refine ⟨q, rfl, ?_⟩
      simp [hpEq]
  · exact ⟨p, (addCoins_player_ne g i n j h).symm.trans hp, rfl⟩

theorem refund_eq_add (g : Game) (actor t : Nat)
    (hflag : refundAssassinateOnFailedActionClaim = true) :
    refundAssassinate g actor (.assassinate t) =
      let refunded := g.addCoins actor assassinateCost
      { refunded with treasury := refunded.treasury - assassinateCost } := by
  simp [refundAssassinate, hflag]

theorem treasury_update_player (g : Game) (n i : Nat) :
    ({ g with treasury := n }).player? i = g.player? i := by
  simp [Game.player?]

theorem treasury_update_length (g : Game) (n : Nat) :
    ({ g with treasury := n }).players.length = g.players.length := rfl

theorem treasury_update_actor (g : Game) (n : Nat) :
    ({ g with treasury := n }).actor = g.actor := rfl

theorem treasury_update_phase (g : Game) (n : Nat) :
    ({ g with treasury := n }).phase = g.phase := rfl

theorem treasury_update_livingAt (g : Game) (n i : Nat) :
    livingAt { g with treasury := n } i = livingAt g i := by
  simp [livingAt, treasury_update_player]

theorem treasury_update_livingIds (g : Game) (n : Nat) :
    ({ g with treasury := n }).livingIds = g.livingIds := by
  simp [Game.livingIds, treasury_update_player]

theorem treasury_update_livingWinner (g : Game) (n : Nat) :
    ({ g with treasury := n }).livingWinner = g.livingWinner := by
  simp [Game.livingWinner, treasury_update_livingIds]

theorem refund_player_influences (g : Game) (actor : Nat) (action : Action) (j : Nat) (p : Player)
    (hp : (refundAssassinate g actor action).player? j = some p) :
    ∃ q, g.player? j = some q ∧ q.influences = p.influences ∧ q.living = p.living := by
  cases action with
  | assassinate t =>
    by_cases hflag : refundAssassinateOnFailedActionClaim = true
    · let g1 := g.addCoins actor assassinateCost
      let g2 : Game := { g1 with treasury := g1.treasury - assassinateCost }
      have heq : refundAssassinate g actor (.assassinate t) = g2 := by
        simp [refundAssassinate, hflag, g1, g2]
      have hp2 : g2.player? j = some p := by simpa [heq] using hp
      have hp1 : g1.player? j = some p := by
        simpa [g2, treasury_update_player] using hp2
      obtain ⟨q, hq, hinf⟩ := addCoins_influences g actor assassinateCost j p hp1
      refine ⟨q, hq, hinf, ?_⟩
      simp [Player.living, hinf]
    · have hfalse : refundAssassinateOnFailedActionClaim = false := by
        cases h : refundAssassinateOnFailedActionClaim <;> simp_all
      have : refundAssassinate g actor (.assassinate t) = g := by
        simp [refundAssassinate, hfalse]
      simp [this] at hp
      exact ⟨p, hp, rfl, rfl⟩
  | income =>
    simp [refundAssassinate] at hp; exact ⟨p, hp, rfl, rfl⟩
  | foreignAid =>
    simp [refundAssassinate] at hp; exact ⟨p, hp, rfl, rfl⟩
  | coup t =>
    simp [refundAssassinate] at hp; exact ⟨p, hp, rfl, rfl⟩
  | tax =>
    simp [refundAssassinate] at hp; exact ⟨p, hp, rfl, rfl⟩
  | steal t =>
    simp [refundAssassinate] at hp; exact ⟨p, hp, rfl, rfl⟩
  | exchange =>
    simp [refundAssassinate] at hp; exact ⟨p, hp, rfl, rfl⟩

theorem refund_length (g : Game) (actor : Nat) (action : Action) :
    (refundAssassinate g actor action).players.length = g.players.length := by
  cases action with
  | assassinate t =>
    by_cases hflag : refundAssassinateOnFailedActionClaim = true
    · simp [refundAssassinate, hflag, addCoins_length]
    · have hfalse : refundAssassinateOnFailedActionClaim = false := by
        cases h : refundAssassinateOnFailedActionClaim <;> simp_all
      simp [refundAssassinate, hfalse]
  | income => simp [refundAssassinate]
  | foreignAid => simp [refundAssassinate]
  | coup t => simp [refundAssassinate]
  | tax => simp [refundAssassinate]
  | steal t => simp [refundAssassinate]
  | exchange => simp [refundAssassinate]

theorem refund_actor (g : Game) (actor : Nat) (action : Action) :
    (refundAssassinate g actor action).actor = g.actor := by
  cases action with
  | assassinate t =>
    by_cases hflag : refundAssassinateOnFailedActionClaim = true
    · simp [refundAssassinate, hflag, addCoins_actor]
    · have hfalse : refundAssassinateOnFailedActionClaim = false := by
        cases h : refundAssassinateOnFailedActionClaim <;> simp_all
      simp [refundAssassinate, hfalse]
  | income => simp [refundAssassinate]
  | foreignAid => simp [refundAssassinate]
  | coup t => simp [refundAssassinate]
  | tax => simp [refundAssassinate]
  | steal t => simp [refundAssassinate]
  | exchange => simp [refundAssassinate]

theorem refund_phase (g : Game) (actor : Nat) (action : Action) :
    (refundAssassinate g actor action).phase = g.phase := by
  cases action with
  | assassinate t =>
    by_cases hflag : refundAssassinateOnFailedActionClaim = true
    · simp [refundAssassinate, hflag, addCoins_phase]
    · have hfalse : refundAssassinateOnFailedActionClaim = false := by
        cases h : refundAssassinateOnFailedActionClaim <;> simp_all
      simp [refundAssassinate, hfalse]
  | income => simp [refundAssassinate]
  | foreignAid => simp [refundAssassinate]
  | coup t => simp [refundAssassinate]
  | tax => simp [refundAssassinate]
  | steal t => simp [refundAssassinate]
  | exchange => simp [refundAssassinate]

theorem refund_livingAt (g : Game) (actor : Nat) (action : Action) (j : Nat) :
    livingAt (refundAssassinate g actor action) j = livingAt g j := by
  cases hp : g.player? j with
  | none =>
    cases hp' : (refundAssassinate g actor action).player? j with
    | none => simp [livingAt, hp, hp']
    | some p =>
      obtain ⟨q, hq, _, _⟩ := refund_player_influences g actor action j p hp'
      simp [hq] at hp
  | some q =>
    cases hp' : (refundAssassinate g actor action).player? j with
    | none =>
      -- living flags are preserved, so the seat cannot disappear
      have : livingAt g j = q.living := by simp [livingAt, hp]
      -- reconstruct lookup on the refunded table
      cases action with
      | assassinate t =>
        by_cases hflag : refundAssassinateOnFailedActionClaim = true
        · let g1 := g.addCoins actor assassinateCost
          have hlook : ∃ r, g1.player? j = some r := by
            by_cases haj : actor = j
            · subst haj
              have hlt := player_some_lt hp
              have hq' : g.players[actor]? = some q := hp
              refine ⟨{ q with coins := q.coins + assassinateCost }, ?_⟩
              change (g.addCoins actor assassinateCost).player? actor =
                some { q with coins := q.coins + assassinateCost }
              unfold Game.addCoins Game.player? Game.setPlayer
              rw [hq']
              exact List.getElem?_set_self hlt
            · refine ⟨q, ?_⟩
              simpa [g1, addCoins_player_ne g actor assassinateCost j haj] using hp
          obtain ⟨p, hp1⟩ := hlook
          have : (refundAssassinate g actor (.assassinate t)).player? j = some p := by
            simp [refundAssassinate, hflag, g1, treasury_update_player, hp1]
          simp [this] at hp'
        · have hfalse : refundAssassinateOnFailedActionClaim = false := by
            cases h : refundAssassinateOnFailedActionClaim <;> simp_all
          simp [refundAssassinate, hfalse, hp] at hp'
      | income => simp [refundAssassinate, hp] at hp'
      | foreignAid => simp [refundAssassinate, hp] at hp'
      | coup t => simp [refundAssassinate, hp] at hp'
      | tax => simp [refundAssassinate, hp] at hp'
      | steal t => simp [refundAssassinate, hp] at hp'
      | exchange => simp [refundAssassinate, hp] at hp'
    | some p =>
      obtain ⟨q', hq', _, hl⟩ := refund_player_influences g actor action j p hp'
      have : q' = q := Option.some.inj (hq'.symm.trans hp)
      subst this
      simp [livingAt, hp, hp', hl]

theorem refund_livingIds (g : Game) (actor : Nat) (action : Action) :
    (refundAssassinate g actor action).livingIds = g.livingIds := by
  simp [Game.livingIds, refund_length]
  apply List.filter_congr
  intro j _
  have h := refund_livingAt g actor action j
  simp [livingAt, Game.player?] at h
  exact h

theorem refund_livingWinner (g : Game) (actor : Nat) (action : Action) :
    (refundAssassinate g actor action).livingWinner = g.livingWinner := by
  simp [Game.livingWinner, refund_livingIds]

theorem refund_influences_le (g : Game) (actor : Nat) (action : Action)
    (hinfl : ∀ i p, g.player? i = some p → p.influences.length ≤ 2) :
    ∀ i p, (refundAssassinate g actor action).player? i = some p →
      p.influences.length ≤ 2 := by
  intro i p hp
  obtain ⟨q, hq, hinf, _⟩ := refund_player_influences g actor action i p hp
  simpa [hinf] using hinfl i q hq

theorem refund_targetWellFormed (g : Game) (payer : Nat) (action paid : Action) (actor : Nat)
    (ht : targetWellFormed g actor paid = true) :
    targetWellFormed (refundAssassinate g payer action) actor paid = true := by
  cases hta : actionTarget paid with
  | none => simp [targetWellFormed, hta]
  | some t =>
    simp [targetWellFormed, hta] at ht ⊢
    refine ⟨⟨ht.1.1, ?_⟩, ?_⟩
    · simpa [refund_length] using ht.1.2
    · have hl : livingAt g t = true := by
        cases hp : g.player? t with
        | none => simp [hp] at ht
        | some p => simpa [livingAt, hp] using ht.2
      have hl' : livingAt (refundAssassinate g payer action) t = true := by
        simpa [refund_livingAt] using hl
      cases hp' : (refundAssassinate g payer action).player? t with
      | none => simp [livingAt, hp'] at hl'
      | some p => simpa [livingAt, hp'] using hl'

/-! ### proveClaim preserves seats and living flags -/

theorem proveClaim_some (g : Game) (claimant idx : Nat) (p : Player)
    (hp : g.player? claimant = some p)
    (hidx : idx < p.influences.length) :
    g.proveClaim claimant idx =
      some ({ g.setPlayer claimant
                { p with influences :=
                    p.influences.eraseIdx idx ++
                      [(g.deck ++ [p.influences[idx]]).head!] } with
              deck := (g.deck ++ [p.influences[idx]]).tail }) := by
  have hswap := swapProvedCard_eq (influences := p.influences) (idx := idx) (deck := g.deck) hidx
  simp [Game.proveClaim, hp, hswap]

theorem proveClaim_length_players (g g' : Game) (claimant idx : Nat)
    (h : g.proveClaim claimant idx = some g') :
    g'.players.length = g.players.length := by
  unfold Game.proveClaim at h
  cases hp : g.player? claimant with
  | none => simp [hp] at h
  | some p =>
    cases hs : swapProvedCard p.influences idx g.deck with
    | none => simp [hp, hs] at h
    | some pair =>
      simp [hp, hs] at h
      subst h
      simp [Game.setPlayer, List.length_set]

theorem proveClaim_actor (g g' : Game) (claimant idx : Nat)
    (h : g.proveClaim claimant idx = some g') :
    g'.actor = g.actor := by
  unfold Game.proveClaim at h
  cases hp : g.player? claimant with
  | none => simp [hp] at h
  | some p =>
    cases hs : swapProvedCard p.influences idx g.deck with
    | none => simp [hp, hs] at h
    | some pair =>
      simp [hp, hs] at h
      subst h
      simp [Game.setPlayer]

theorem proveClaim_phase (g g' : Game) (claimant idx : Nat)
    (h : g.proveClaim claimant idx = some g') :
    g'.phase = g.phase := by
  unfold Game.proveClaim at h
  cases hp : g.player? claimant with
  | none => simp [hp] at h
  | some p =>
    cases hs : swapProvedCard p.influences idx g.deck with
    | none => simp [hp, hs] at h
    | some pair =>
      simp [hp, hs] at h
      subst h
      simp [Game.setPlayer]

theorem proveClaim_player_ne (g g' : Game) (claimant idx j : Nat)
    (hne : claimant ≠ j)
    (h : g.proveClaim claimant idx = some g') :
    g'.player? j = g.player? j := by
  unfold Game.proveClaim at h
  cases hp : g.player? claimant with
  | none => simp [hp] at h
  | some p =>
    cases hs : swapProvedCard p.influences idx g.deck with
    | none => simp [hp, hs] at h
    | some pair =>
      simp [hp, hs] at h
      subst h
      simp [Game.player?, Game.setPlayer]
      exact List.getElem?_set_ne hne

theorem proveClaim_influences_length (g g' : Game) (claimant idx : Nat) (p : Player)
    (hp : g.player? claimant = some p)
    (hidx : idx < p.influences.length)
    (h : g.proveClaim claimant idx = some g') :
    g'.influenceCount claimant = p.influences.length := by
  have hform := proveClaim_some g claimant idx p hp hidx
  have hg' : g' =
      ({ g.setPlayer claimant
            { p with influences :=
                p.influences.eraseIdx idx ++
                  [(g.deck ++ [p.influences[idx]]).head!] } with
          deck := (g.deck ++ [p.influences[idx]]).tail }) :=
    Option.some.inj (h.symm.trans hform)
  subst hg'
  have hi := player_some_lt hp
  have hlen := swapProvedCard_length (influences := p.influences) (idx := idx) (deck := g.deck) hidx
  simp [Game.influenceCount, Game.player?, Game.setPlayer, List.getElem?_set_self hi, hlen]

theorem proveClaim_livingAt (g g' : Game) (claimant idx j : Nat) (p : Player)
    (hp : g.player? claimant = some p)
    (hidx : idx < p.influences.length)
    (h : g.proveClaim claimant idx = some g') :
    livingAt g' j = livingAt g j := by
  by_cases hj : claimant = j
  · subst hj
    have hlen := proveClaim_influences_length g g' claimant idx p hp hidx h
    have hlive : p.living = true ∨ p.living = false := by
      cases p.living <;> simp
    cases hp' : g'.player? claimant with
    | none =>
      have : g'.influenceCount claimant = 0 := by simp [Game.influenceCount, hp']
      -- seat remains because length is preserved and index is in range
      have hi := player_some_lt hp
      have hlenP := proveClaim_length_players g g' claimant idx h
      have : claimant < g'.players.length := by simpa [hlenP] using hi
      have : g'.player? claimant = some (g'.players[claimant]) := by
        simp [Game.player?, List.getElem?_eq_getElem this]
      simp [this] at hp'
    | some q =>
      have hqlen : q.influences.length = p.influences.length := by
        simpa [Game.influenceCount, hp'] using hlen
      have hpe : p.influences.isEmpty = true ↔ p.influences.length = 0 :=
        List.isEmpty_iff_length_eq_zero
      have hqe : q.influences.isEmpty = true ↔ q.influences.length = 0 :=
        List.isEmpty_iff_length_eq_zero
      have hempty : q.influences.isEmpty = p.influences.isEmpty := by
        cases hpE : p.influences.isEmpty <;> cases hqE : q.influences.isEmpty <;> simp_all
      simp [livingAt, hp, hp', Player.living, hempty]
  · have := proveClaim_player_ne g g' claimant idx j hj h
    simp [livingAt, this]

theorem proveClaim_livingIds (g g' : Game) (claimant idx : Nat) (p : Player)
    (hp : g.player? claimant = some p)
    (hidx : idx < p.influences.length)
    (h : g.proveClaim claimant idx = some g') :
    g'.livingIds = g.livingIds := by
  simp [Game.livingIds, proveClaim_length_players g g' claimant idx h]
  apply List.filter_congr
  intro j _
  have := proveClaim_livingAt g g' claimant idx j p hp hidx h
  simp [livingAt, Game.player?] at this
  exact this

theorem proveClaim_livingWinner (g g' : Game) (claimant idx : Nat) (p : Player)
    (hp : g.player? claimant = some p)
    (hidx : idx < p.influences.length)
    (h : g.proveClaim claimant idx = some g') :
    g'.livingWinner = g.livingWinner := by
  simp [Game.livingWinner, proveClaim_livingIds g g' claimant idx p hp hidx h]

theorem proveClaim_influences_le (g g' : Game) (claimant idx : Nat) (p : Player)
    (hp : g.player? claimant = some p)
    (hidx : idx < p.influences.length)
    (h : g.proveClaim claimant idx = some g')
    (hinfl : ∀ i q, g.player? i = some q → q.influences.length ≤ 2) :
    ∀ i q, g'.player? i = some q → q.influences.length ≤ 2 := by
  intro i q hq
  by_cases hi : claimant = i
  · subst hi
    have hlen := proveClaim_influences_length g g' claimant idx p hp hidx h
    have : q.influences.length = p.influences.length := by
      simpa [Game.influenceCount, hq] using hlen
    simpa [this] using hinfl claimant p hp
  · have := proveClaim_player_ne g g' claimant idx i hi h
    exact hinfl i q (this ▸ hq)

theorem proveClaim_targetWellFormed (g g' : Game) (claimant idx actor : Nat)
    (action : Action) (p : Player)
    (hp : g.player? claimant = some p)
    (hidx : idx < p.influences.length)
    (h : g.proveClaim claimant idx = some g')
    (ht : targetWellFormed g actor action = true) :
    targetWellFormed g' actor action = true := by
  cases hta : actionTarget action with
  | none => simp [targetWellFormed, hta]
  | some t =>
    simp [targetWellFormed, hta] at ht ⊢
    refine ⟨⟨ht.1.1, ?_⟩, ?_⟩
    · simpa [proveClaim_length_players g g' claimant idx h] using ht.1.2
    · have hl : livingAt g t = true := by
        cases hp0 : g.player? t with
        | none => simp [hp0] at ht
        | some q => simpa [livingAt, hp0] using ht.2
      have hl' := proveClaim_livingAt g g' claimant idx t p hp hidx h
      have : livingAt g' t = true := by simpa [hl'] using hl
      cases hp' : g'.player? t with
      | none => simp [livingAt, hp'] at this
      | some q => simpa [livingAt, hp'] using this

/-! ### Reveal facts used after a forced loss -/

theorem reveal_actor (g : Game) (i idx : Nat) :
    (g.revealInfluence i idx).actor = g.actor := by
  unfold Game.revealInfluence
  cases hp : g.player? i with
  | none => rfl
  | some p =>
    cases hc : p.influences[idx]? with
    | none => simp [hp, hc]
    | some card =>
      have hlt := player_some_lt hp
      have hs := setPlayer_player_self' (g := g) (i := i)
        (p := { p with influences := p.influences.eraseIdx idx, revealed := p.revealed ++ [card] }) hlt
      simp [hp, hc, Game.eliminateIfDead, hs]
      split <;> simp [Game.setPlayer]

theorem reveal_influences_le (g : Game) (i idx : Nat)
    (hinfl : ∀ j p, g.player? j = some p → p.influences.length ≤ 2) :
    ∀ j p, (g.revealInfluence i idx).player? j = some p → p.influences.length ≤ 2 := by
  intro j p hp
  cases hi : g.player? i with
  | none =>
    have : g.revealInfluence i idx = g := by simp [Game.revealInfluence, hi]
    exact hinfl j p (by simpa [this] using hp)
  | some q =>
    cases hc : q.influences[idx]? with
    | none =>
      have : g.revealInfluence i idx = g := by simp [Game.revealInfluence, hi, hc]
      exact hinfl j p (by simpa [this] using hp)
    | some card =>
      let next : Player :=
        { q with influences := q.influences.eraseIdx idx, revealed := q.revealed ++ [card] }
      have hlt := player_some_lt hi
      have hs := setPlayer_player_self' (g := g) (i := i) (p := next) hlt
      have hidx : idx < q.influences.length := (List.getElem?_eq_some_iff.mp hc).1
      have hnextLen : next.influences.length = q.influences.length - 1 :=
        List.length_eraseIdx_of_lt hidx
      have hqle : q.influences.length ≤ 2 := hinfl i q hi
      by_cases hj : i = j
      · subst hj
        have hrev : g.revealInfluence i idx = (g.setPlayer i next).eliminateIfDead i := by
          simp [Game.revealInfluence, hi, hc, next]
        have hp' : ((g.setPlayer i next).eliminateIfDead i).player? i = some p := by
          simpa [hrev] using hp
        by_cases hdead : (next.influences.isEmpty && next.coins != 0) = true
        · have hlook :
              ((g.setPlayer i next).eliminateIfDead i).player? i =
                some { next with coins := 0 } := by
            have hlt' : i < (g.setPlayer i next).players.length := by
              simpa [setPlayer_length'] using hlt
            have hs' : (g.setPlayer i next).players[i]? = some next := hs
            unfold Game.eliminateIfDead Game.player?
            rw [hs']
            simp [hdead, Game.setPlayer]
            exact List.getElem?_set_self hlt
          have : p = { next with coins := 0 } := Option.some.inj (hp'.symm.trans hlook)
          subst this
          have : next.influences.length ≤ 2 := by
            omega
          simpa using this
        · have hlook :
              ((g.setPlayer i next).eliminateIfDead i).player? i = some next := by
            have hs' : (g.setPlayer i next).players[i]? = some next := hs
            unfold Game.eliminateIfDead Game.player?
            rw [hs']
            simp [hdead]
            exact hs'
          have : p = next := Option.some.inj (hp'.symm.trans hlook)
          subst this
          have : next.influences.length ≤ 2 := by
            omega
          simpa using this
      · have hother : (g.revealInfluence i idx).player? j = g.player? j := by
          have hrev : g.revealInfluence i idx = (g.setPlayer i next).eliminateIfDead i := by
            simp [Game.revealInfluence, hi, hc, next]
          rw [hrev]
          unfold Game.eliminateIfDead
          rw [hs]
          by_cases hdead : (next.influences.isEmpty && next.coins != 0) = true
          · simp [hdead, Game.player?, Game.setPlayer, List.getElem?_set_ne hj]
          · simp [hdead, setPlayer_player_ne' g i j next hj]
        exact hinfl j p (hother ▸ hp)

theorem reveal_other_living_stays (g : Game) (loser k : Nat) (p : Player)
    (hp : g.player? loser = some p)
    (h1 : p.influences.length = 1)
    (hk : k ∈ g.otherLiving loser) :
    livingAt (g.revealInfluence loser 0) k = true := by
  have hne : loser ≠ k := Ne.symm ((mem_otherLiving g loser k).1 hk).2
  have hkL : livingAt g k = true :=
    (mem_livingIds g k).1 ((mem_otherLiving g loser k).1 hk).1 |>.2
  have hcard : ∃ card, p.influences[0]? = some card := by
    cases hinf : p.influences with
    | nil => simp [hinf] at h1
    | cons c cs => exact ⟨c, rfl⟩
  obtain ⟨card, hcard⟩ := hcard
  have := reveal_livingAt_other g loser 0 k hne hp hcard
  simpa [this] using hkL

/-! ### Resolution that tolerates a target eliminated mid-challenge -/

theorem endTurn_of_active (g : Game)
    (hn : 0 < g.players.length)
    (hex : ∃ j, livingAt g j = true)
    (hng : ∀ w, g.phase ≠ .gameOver w) :
    phaseWellFormed g.endTurn = true :=
  endTurn_phaseWellFormed g hn (fun _ => hex) (fun w hp => (hng w hp).elim)

theorem resolveAction_loose (g : Game) (actor : Nat) (action : Action)
    (hn : 0 < g.players.length)
    (hwin : g.livingWinner = none)
    (hex : ∃ j, livingAt g j = true)
    (h2 : 2 ≤ g.livingIds.length)
    (hng : ∀ w, g.phase ≠ .gameOver w)
    (hactor : actor = g.actor)
    (hactorLt : g.actor < g.players.length)
    (hactorLiving : livingAt g actor = true)
    (hfacts : targetFacts g actor action)
    (hinfl : ∀ i p, g.player? i = some p → p.influences.length ≤ 2) :
    phaseWellFormed (resolveAction g actor action) = true := by
  by_cases ht : targetWellFormed g actor action = true
  · exact resolveAction_phaseWellFormed g actor action hn hwin hex h2 hng
      hactor hactorLt hactorLiving ht hinfl
  · -- targetWellFormed failed: either untargeted (impossible) or the target is not living
    cases action with
    | income =>
      simp [targetWellFormed, actionTarget] at ht
    | foreignAid =>
      simp [targetWellFormed, actionTarget] at ht
    | tax =>
      simp [targetWellFormed, actionTarget] at ht
    | exchange =>
      simp [targetWellFormed, actionTarget] at ht
    | coup t =>
      unfold resolveAction
      simp [hwin]
      cases hp : g.player? t with
      | none =>
        exact endTurn_of_active g hn hex hng
      | some p =>
        by_cases hl : p.living = true
        · have hlive : livingAt g t = true := by simp [livingAt, hp, hl]
          have := targetWellFormed_of_facts_living g actor t (.coup t) rfl hfacts hlive
          exact (ht this).elim
        · simp [hp, hl]
          exact endTurn_of_active g hn hex hng
    | assassinate t =>
      unfold resolveAction
      simp [hwin]
      cases hp : g.player? t with
      | none =>
        exact endTurn_of_active g hn hex hng
      | some p =>
        by_cases hl : p.living = true
        · have hlive : livingAt g t = true := by simp [livingAt, hp, hl]
          have := targetWellFormed_of_facts_living g actor t (.assassinate t) rfl hfacts hlive
          exact (ht this).elim
        · simp [hp, hl]
          exact endTurn_of_active g hn hex hng
    | steal t =>
      unfold resolveAction
      simp [hwin]
      cases ha : g.player? actor with
      | none =>
        simp [livingAt, ha] at hactorLiving
      | some thief =>
        cases hp : g.player? t with
        | none =>
          simp [ha, hp]
          exact endTurn_of_active g hn hex hng
        | some target =>
          by_cases hl : target.living = true
          · have hlive : livingAt g t = true := by simp [livingAt, hp, hl]
            have := targetWellFormed_of_facts_living g actor t (.steal t) rfl hfacts hlive
            exact (ht this).elim
          · simp [ha, hp, hl]
            exact endTurn_of_active g hn hex hng

theorem eligible_nonempty_implies_targetWellFormed
    (g : Game) (actor : Nat) (action : Action)
    (hb : isBlockable action = true)
    (hne : g.eligibleBlockers actor action ≠ [])
    (hf : targetFacts g actor action) :
    targetWellFormed g actor action = true := by
  cases action with
  | foreignAid =>
    simp [targetWellFormed, actionTarget]
  | assassinate t =>
    have hlive : livingAt g t = true := by
      cases hp : g.player? t with
      | none =>
        simp [Game.eligibleBlockers, hp] at hne
      | some p =>
        by_cases hl : p.living = true
        · simp [livingAt, hp, hl]
        · simp [Game.eligibleBlockers, hp, hl] at hne
    exact targetWellFormed_of_facts_living g actor t (.assassinate t) rfl hf hlive
  | steal t =>
    have hlive : livingAt g t = true := by
      cases hp : g.player? t with
      | none =>
        simp [Game.eligibleBlockers, hp] at hne
      | some p =>
        by_cases hl : p.living = true
        · simp [livingAt, hp, hl]
        · simp [Game.eligibleBlockers, hp, hl] at hne
    exact targetWellFormed_of_facts_living g actor t (.steal t) rfl hf hlive
  | income => simp [isBlockable, legalBlockRoles] at hb
  | coup t => simp [isBlockable, legalBlockRoles] at hb
  | tax => simp [isBlockable, legalBlockRoles] at hb
  | exchange => simp [isBlockable, legalBlockRoles] at hb

theorem openBlockOrResolve_loose (g : Game) (actor : Nat) (action : Action)
    (hn : 0 < g.players.length)
    (hwin : g.livingWinner = none)
    (hex : ∃ j, livingAt g j = true)
    (h2 : 2 ≤ g.livingIds.length)
    (hng : ∀ w, g.phase ≠ .gameOver w)
    (hactor : actor = g.actor)
    (hactorLt : g.actor < g.players.length)
    (hactorLiving : livingAt g actor = true)
    (hfacts : targetFacts g actor action)
    (hinfl : ∀ i p, g.player? i = some p → p.influences.length ≤ 2) :
    phaseWellFormed (openBlockOrResolve g actor action) = true := by
  by_cases ht : targetWellFormed g actor action = true
  · exact openBlockOrResolve_phaseWellFormed g actor action hn hwin hex h2 hng
      hactor hactorLt hactorLiving ht hinfl
  · unfold openBlockOrResolve
    rw [hwin]
    simp
    by_cases hb : isBlockable action = true
    · simp [hb]
      by_cases hempty : g.eligibleBlockers actor action = []
      · simp [hempty]
        exact resolveAction_loose g actor action hn hwin hex h2 hng hactor hactorLt
          hactorLiving hfacts hinfl
      · have := eligible_nonempty_implies_targetWellFormed g actor action hb hempty hfacts
        exact (ht this).elim
    · have hbf : isBlockable action = false := by
        cases h : isBlockable action <;> simp_all
      simp [hbf]
      exact resolveAction_loose g actor action hn hwin hex h2 hng hactor hactorLt
        hactorLiving hfacts hinfl

theorem refund_endTurn_phaseWellFormed (g : Game) (actor : Nat) (action : Action)
    (hn : 0 < g.players.length)
    (hex : ∃ j, livingAt g j = true)
    (hng : ∀ w, g.phase ≠ .gameOver w) :
    phaseWellFormed (refundAssassinate g actor action).endTurn = true := by
  let gr := refundAssassinate g actor action
  have hn' : 0 < gr.players.length := by
    simpa [gr, refund_length] using hn
  have hex' : ∃ j, livingAt gr j = true := by
    obtain ⟨j, hj⟩ := hex
    exact ⟨j, by simpa [gr, refund_livingAt] using hj⟩
  have hng' : ∀ w, gr.phase ≠ .gameOver w := by
    intro w hp
    exact hng w (by simpa [gr, refund_phase] using hp)
  exact endTurn_of_active gr hn' hex' hng'

theorem continuation_actor_facts (g : Game) (next : Continuation)
    (hc : continuationWellFormed g next = true) :
    match next with
    | .endTurn | .blockSucceeded => True
    | .openBlockOrResolve _ actor
    | .resolveAction _ actor
    | .cancelAction _ actor
    | .afterFailedBlockChallenge _ actor =>
      actor < g.players.length ∧ targetFacts g actor
        (match next with
          | .openBlockOrResolve action _ => action
          | .resolveAction action _ => action
          | .cancelAction action _ => action
          | .afterFailedBlockChallenge action _ => action
          | _ => .income) := by
  cases next with
  | endTurn => trivial
  | blockSucceeded => trivial
  | openBlockOrResolve action actor =>
    simp [continuationWellFormed, Bool.or_eq_true, Bool.and_eq_true, decide_eq_true_eq] at hc
    rcases hc with htw | hfb
    · exact ⟨htw.1, targetFacts_of_wellFormed g actor action htw.2⟩
    · refine ⟨hfb.1, ?_⟩
      cases ht : actionTarget action with
      | none => simp [targetFacts, ht]
      | some t =>
        simp [ht, bne_iff_ne, decide_eq_true_eq] at hfb
        simp [targetFacts, ht, hfb.2.1, hfb.2.2]
  | resolveAction action actor =>
    simp [continuationWellFormed, Bool.or_eq_true, Bool.and_eq_true, decide_eq_true_eq] at hc
    rcases hc with htw | hfb
    · exact ⟨htw.1, targetFacts_of_wellFormed g actor action htw.2⟩
    · refine ⟨hfb.1, ?_⟩
      cases ht : actionTarget action with
      | none => simp [targetFacts, ht]
      | some t =>
        simp [ht, bne_iff_ne, decide_eq_true_eq] at hfb
        simp [targetFacts, ht, hfb.2.1, hfb.2.2]
  | cancelAction action actor =>
    simp [continuationWellFormed, Bool.or_eq_true, Bool.and_eq_true, decide_eq_true_eq] at hc
    rcases hc with htw | hfb
    · exact ⟨htw.1, targetFacts_of_wellFormed g actor action htw.2⟩
    · refine ⟨hfb.1, ?_⟩
      cases ht : actionTarget action with
      | none => simp [targetFacts, ht]
      | some t =>
        simp [ht, bne_iff_ne, decide_eq_true_eq] at hfb
        simp [targetFacts, ht, hfb.2.1, hfb.2.2]
  | afterFailedBlockChallenge action actor =>
    simp [continuationWellFormed, Bool.or_eq_true, Bool.and_eq_true, decide_eq_true_eq] at hc
    rcases hc with htw | hfb
    · exact ⟨htw.1, targetFacts_of_wellFormed g actor action htw.2⟩
    · refine ⟨hfb.1, ?_⟩
      cases ht : actionTarget action with
      | none => simp [targetFacts, ht]
      | some t =>
        simp [ht, bne_iff_ne, decide_eq_true_eq] at hfb
        simp [targetFacts, ht, hfb.2.1, hfb.2.2]

def continuationActor : Continuation → Option Nat
  | .endTurn | .blockSucceeded => none
  | .openBlockOrResolve _ actor
  | .resolveAction _ actor
  | .cancelAction _ actor
  | .afterFailedBlockChallenge _ actor => some actor

def continuationNeedsActorLiving : Continuation → Bool
  | .openBlockOrResolve _ _ | .resolveAction _ _ | .afterFailedBlockChallenge _ _ => true
  | _ => false

theorem runContinuation_phaseWellFormed (g : Game) (next : Continuation)
    (hn : 0 < g.players.length)
    (hex : ∃ j, livingAt g j = true)
    (hng : ∀ w, g.phase ≠ .gameOver w)
    (hactorLt : g.actor < g.players.length)
    (hinfl : ∀ i p, g.player? i = some p → p.influences.length ≤ 2)
    (hc : continuationWellFormed g next = true)
    (hactorEq : ∀ actor, continuationActor next = some actor → actor = g.actor)
    (hactorLiving : continuationNeedsActorLiving next = true →
      ∀ actor, continuationActor next = some actor → livingAt g actor = true) :
    phaseWellFormed (runContinuation g next) = true := by
  unfold runContinuation
  cases hw : g.livingWinner with
  | some w =>
    exact phaseWellFormed_gameOver g w hw
  | none =>
    have h2 := living_two_of_winner_none g hw hex
    cases next with
    | endTurn =>
      exact endTurn_of_active g hn hex hng
    | blockSucceeded =>
      exact endTurn_of_active g hn hex hng
    | cancelAction action actor =>
      exact refund_endTurn_phaseWellFormed g actor action hn hex hng
    | resolveAction action actor =>
      have hfacts := continuation_actor_facts g (.resolveAction action actor) hc
      have hEq : actor = g.actor := hactorEq actor rfl
      have hlive : livingAt g actor = true := hactorLiving rfl actor rfl
      exact resolveAction_loose g actor action hn hw hex h2 hng hEq hactorLt hlive hfacts.2 hinfl
    | afterFailedBlockChallenge action actor =>
      have hfacts := continuation_actor_facts g (.afterFailedBlockChallenge action actor) hc
      have hEq : actor = g.actor := hactorEq actor rfl
      have hlive : livingAt g actor = true := hactorLiving rfl actor rfl
      exact resolveAction_loose g actor action hn hw hex h2 hng hEq hactorLt hlive hfacts.2 hinfl
    | openBlockOrResolve action actor =>
      have hfacts := continuation_actor_facts g (.openBlockOrResolve action actor) hc
      have hEq : actor = g.actor := hactorEq actor rfl
      have hlive : livingAt g actor = true := hactorLiving rfl actor rfl
      exact openBlockOrResolve_loose g actor action hn hw hex h2 hng hEq hactorLt hlive hfacts.2 hinfl

theorem reveal_preserves_continuation (g : Game) (loser idx : Nat) (next : Continuation)
    (hc : continuationWellFormed g next = true) :
    continuationWellFormed (g.revealInfluence loser idx) next = true := by
  have hlen := reveal_length g loser idx
  cases next with
  | endTurn => simp [continuationWellFormed]
  | blockSucceeded => simp [continuationWellFormed]
  | openBlockOrResolve action actor =>
    have hf := continuation_actor_facts g (.openBlockOrResolve action actor) hc
    exact continuationWellFormed_of_facts (g.revealInfluence loser idx) actor action
      (.openBlockOrResolve action actor)
      (by simpa [hlen] using hf.1)
      (targetFacts_length g _ actor action hlen hf.2)
      (Or.inl rfl)
  | resolveAction action actor =>
    have hf := continuation_actor_facts g (.resolveAction action actor) hc
    exact continuationWellFormed_of_facts (g.revealInfluence loser idx) actor action
      (.resolveAction action actor)
      (by simpa [hlen] using hf.1)
      (targetFacts_length g _ actor action hlen hf.2)
      (Or.inr (Or.inl rfl))
  | cancelAction action actor =>
    have hf := continuation_actor_facts g (.cancelAction action actor) hc
    exact continuationWellFormed_of_facts (g.revealInfluence loser idx) actor action
      (.cancelAction action actor)
      (by simpa [hlen] using hf.1)
      (targetFacts_length g _ actor action hlen hf.2)
      (Or.inr (Or.inr (Or.inl rfl)))
  | afterFailedBlockChallenge action actor =>
    have hf := continuation_actor_facts g (.afterFailedBlockChallenge action actor) hc
    exact continuationWellFormed_of_facts (g.revealInfluence loser idx) actor action
      (.afterFailedBlockChallenge action actor)
      (by simpa [hlen] using hf.1)
      (targetFacts_length g _ actor action hlen hf.2)
      (Or.inr (Or.inr (Or.inr rfl)))

theorem refund_preserves_continuation (g : Game) (payer : Nat) (paid : Action)
    (next : Continuation)
    (hc : continuationWellFormed g next = true) :
    continuationWellFormed (refundAssassinate g payer paid) next = true := by
  have hlen := refund_length g payer paid
  cases next with
  | endTurn => simp [continuationWellFormed]
  | blockSucceeded => simp [continuationWellFormed]
  | openBlockOrResolve action actor =>
    have hf := continuation_actor_facts g (.openBlockOrResolve action actor) hc
    exact continuationWellFormed_of_facts (refundAssassinate g payer paid) actor action
      (.openBlockOrResolve action actor)
      (by simpa [hlen] using hf.1)
      (targetFacts_length g _ actor action hlen hf.2)
      (Or.inl rfl)
  | resolveAction action actor =>
    have hf := continuation_actor_facts g (.resolveAction action actor) hc
    exact continuationWellFormed_of_facts _ actor action _ (by simpa [hlen] using hf.1)
      (targetFacts_length g _ actor action hlen hf.2) (Or.inr (Or.inl rfl))
  | cancelAction action actor =>
    have hf := continuation_actor_facts g (.cancelAction action actor) hc
    exact continuationWellFormed_of_facts _ actor action _ (by simpa [hlen] using hf.1)
      (targetFacts_length g _ actor action hlen hf.2) (Or.inr (Or.inr (Or.inl rfl)))
  | afterFailedBlockChallenge action actor =>
    have hf := continuation_actor_facts g (.afterFailedBlockChallenge action actor) hc
    exact continuationWellFormed_of_facts _ actor action _ (by simpa [hlen] using hf.1)
      (targetFacts_length g _ actor action hlen hf.2) (Or.inr (Or.inr (Or.inr rfl)))

theorem proveClaim_preserves_continuation (g g' : Game) (claimant idx : Nat)
    (next : Continuation)
    (h : g.proveClaim claimant idx = some g')
    (hc : continuationWellFormed g next = true) :
    continuationWellFormed g' next = true := by
  have hlen := proveClaim_length_players g g' claimant idx h
  cases next with
  | endTurn => simp [continuationWellFormed]
  | blockSucceeded => simp [continuationWellFormed]
  | openBlockOrResolve action actor =>
    have hf := continuation_actor_facts g (.openBlockOrResolve action actor) hc
    exact continuationWellFormed_of_facts g' actor action _
      (by simpa [hlen] using hf.1)
      (targetFacts_length g g' actor action hlen hf.2) (Or.inl rfl)
  | resolveAction action actor =>
    have hf := continuation_actor_facts g (.resolveAction action actor) hc
    exact continuationWellFormed_of_facts g' actor action _
      (by simpa [hlen] using hf.1)
      (targetFacts_length g g' actor action hlen hf.2) (Or.inr (Or.inl rfl))
  | cancelAction action actor =>
    have hf := continuation_actor_facts g (.cancelAction action actor) hc
    exact continuationWellFormed_of_facts g' actor action _
      (by simpa [hlen] using hf.1)
      (targetFacts_length g g' actor action hlen hf.2) (Or.inr (Or.inr (Or.inl rfl)))
  | afterFailedBlockChallenge action actor =>
    have hf := continuation_actor_facts g (.afterFailedBlockChallenge action actor) hc
    exact continuationWellFormed_of_facts g' actor action _
      (by simpa [hlen] using hf.1)
      (targetFacts_length g g' actor action hlen hf.2) (Or.inr (Or.inr (Or.inr rfl)))

theorem hex_after_forced_reveal (g : Game) (loser : Nat) (p : Player)
    (hp : g.player? loser = some p)
    (h1 : p.influences.length = 1)
    (h2 : 2 ≤ g.livingIds.length) :
    ∃ j, livingAt (g.revealInfluence loser 0) j = true := by
  have hlive : livingAt g loser = true := by
    have : p.influences ≠ [] := by
      intro hnil
      simp [hnil] at h1
    simp [livingAt, hp, Player.living, this]
  have hmem : loser ∈ g.livingIds :=
    (mem_livingIds g loser).2 ⟨player_some_lt hp, hlive⟩
  have hne := otherLiving_ne_nil_of_two g loser h2 hmem
  cases ho : g.otherLiving loser with
  | nil => exact (hne ho).elim
  | cons k ks =>
    refine ⟨k, ?_⟩
    have hk : k ∈ g.otherLiving loser := by simp [ho]
    exact reveal_other_living_stays g loser k p hp h1 hk

theorem loseInfluence_phaseWellFormed (g : Game) (loser : Nat) (next : Continuation)
    (hn : 0 < g.players.length)
    (hng : ∀ w, g.phase ≠ .gameOver w)
    (hactorLt : g.actor < g.players.length)
    (hinfl : ∀ i p, g.player? i = some p → p.influences.length ≤ 2)
    (hc : continuationWellFormed g next = true)
    (hactorEq : ∀ actor, continuationActor next = some actor → actor = g.actor)
    (hactorLiving : continuationNeedsActorLiving next = true →
      ∀ actor, continuationActor next = some actor → livingAt g actor = true)
    (hloserNe : continuationNeedsActorLiving next = true →
      ∀ actor, continuationActor next = some actor → loser ≠ actor)
    (h2 : g.livingWinner = none → 2 ≤ g.livingIds.length)
    (hactorLivingNow : livingAt g g.actor = true) :
    phaseWellFormed (loseInfluence g loser next) = true := by
  unfold loseInfluence
  cases hw : g.livingWinner with
  | some w =>
    exact phaseWellFormed_gameOver g w hw
  | none =>
    have h2' := h2 hw
    have hex : ∃ j, livingAt g j = true := by
      have hne : g.livingIds ≠ [] := by
        intro hnil
        simp [hnil] at h2'
      exact livingIds_exists_of_ne_nil g hne
    cases hp : g.player? loser with
    | none =>
      exact runContinuation_phaseWellFormed g next hn hex hng hactorLt hinfl hc hactorEq hactorLiving
    | some p =>
      by_cases h0 : p.influences.length == 0
      · simp [h0]
        exact runContinuation_phaseWellFormed g next hn hex hng hactorLt hinfl hc
          hactorEq hactorLiving
      · by_cases h1 : p.influences.length == 1
        · simp [h0, h1]
          let g1 := g.revealInfluence loser 0
          cases hw1 : g1.livingWinner with
          | some w =>
            simp [g1, hw1]
            exact phaseWellFormed_gameOver g1 w hw1
          | none =>
            simp [g1, hw1]
            have hn1 : 0 < g1.players.length := by
              simpa [g1, reveal_length] using hn
            have hlen1 : p.influences.length = 1 := beq_iff_eq.mp h1
            have hex1 := hex_after_forced_reveal g loser p hp hlen1 h2'
            have hng1 : ∀ w, g1.phase ≠ .gameOver w := by
              intro w hpPhase
              exact hng w (by simpa [g1, reveal_phase] using hpPhase)
            have hactorLt1 : g1.actor < g1.players.length := by
              simpa [g1, reveal_actor, reveal_length] using hactorLt
            have hinfl1 := reveal_influences_le g loser 0 hinfl
            have hc1 := reveal_preserves_continuation g loser 0 next hc
            have hEq1 : ∀ actor, continuationActor next = some actor → actor = g1.actor := by
              intro actor hca
              have : actor = g.actor := hactorEq actor hca
              simpa [g1, reveal_actor] using this
            have hLive1 : continuationNeedsActorLiving next = true →
                ∀ actor, continuationActor next = some actor → livingAt g1 actor = true := by
              intro hneed actor hca
              have hne : loser ≠ actor := hloserNe hneed actor hca
              have hlive : livingAt g actor = true := hactorLiving hneed actor hca
              have hcard : ∃ card, p.influences[0]? = some card := by
                cases hinf : p.influences with
                | nil => simp [hinf] at hlen1
                | cons c cs => exact ⟨c, rfl⟩
              obtain ⟨card, hcard⟩ := hcard
              have := reveal_livingAt_other g loser 0 actor hne hp hcard
              simpa [g1, this] using hlive
            exact runContinuation_phaseWellFormed g1 next hn1 hex1 hng1 hactorLt1 hinfl1 hc1
              hEq1 hLive1
        · have hlen0 : p.influences.length ≠ 0 := by
            intro h; simp [h] at h0
          have hlen1 : p.influences.length ≠ 1 := by
            intro h; simp [h] at h1
          have h2inf : p.influences.length = 2 := by
            have := hinfl loser p hp
            omega
          have hlt := player_some_lt hp
          have hget : g.players[loser] = p :=
            (List.getElem?_eq_some_iff.mp (show g.players[loser]? = some p from hp)).2
          simp [h0, h1]
          have hc' :
              continuationWellFormed
                { g with phase := .awaitLoseInfluence g.actor loser next } next = true := by
            let gp : Game := { g with phase := .awaitLoseInfluence g.actor loser next }
            have hlen : gp.players.length = g.players.length := rfl
            cases next with
            | endTurn => simp [continuationWellFormed]
            | blockSucceeded => simp [continuationWellFormed]
            | openBlockOrResolve action actor =>
              have hf := continuation_actor_facts g (.openBlockOrResolve action actor) hc
              exact continuationWellFormed_of_facts gp actor action _
                (by simpa [hlen] using hf.1)
                (targetFacts_length g gp actor action hlen hf.2) (Or.inl rfl)
            | resolveAction action actor =>
              have hf := continuation_actor_facts g (.resolveAction action actor) hc
              exact continuationWellFormed_of_facts gp actor action _
                (by simpa [hlen] using hf.1)
                (targetFacts_length g gp actor action hlen hf.2) (Or.inr (Or.inl rfl))
            | cancelAction action actor =>
              have hf := continuation_actor_facts g (.cancelAction action actor) hc
              exact continuationWellFormed_of_facts gp actor action _
                (by simpa [hlen] using hf.1)
                (targetFacts_length g gp actor action hlen hf.2) (Or.inr (Or.inr (Or.inl rfl)))
            | afterFailedBlockChallenge action actor =>
              have hf := continuation_actor_facts g (.afterFailedBlockChallenge action actor) hc
              exact continuationWellFormed_of_facts gp actor action _
                (by simpa [hlen] using hf.1)
                (targetFacts_length g gp actor action hlen hf.2) (Or.inr (Or.inr (Or.inr rfl)))
          cases ha : g.player? g.actor with
          | none => simp [livingAt, ha] at hactorLivingNow
          | some ap =>
            have hap : ap.living = true := by simpa [livingAt, ha] using hactorLivingNow
            have hgetA : g.players[g.actor] = ap :=
              (List.getElem?_eq_some_iff.mp (show g.players[g.actor]? = some ap from ha)).2
            have hmatch :
                continuationActorMatches
                  { g with phase := .awaitLoseInfluence g.actor loser next } next = true := by
              cases next with
              | endTurn => simp [continuationActorMatches]
              | blockSucceeded => simp [continuationActorMatches]
              | openBlockOrResolve action actor =>
                have heq : actor = g.actor := hactorEq actor rfl
                simp [continuationActorMatches, heq]
              | resolveAction action actor =>
                have heq : actor = g.actor := hactorEq actor rfl
                simp [continuationActorMatches, heq]
              | cancelAction action actor =>
                have heq : actor = g.actor := hactorEq actor rfl
                simp [continuationActorMatches, heq]
              | afterFailedBlockChallenge action actor =>
                have heq : actor = g.actor := hactorEq actor rfl
                simp [continuationActorMatches, heq]
            simp [phaseWellFormed, hactorLt, hlt, Game.player?, hget, h2inf, hc', hmatch, hgetA, hap]

/-! ### Response steps -/

theorem player_living_of_phase (g : Game) (actor : Nat)
    (h : (match g.player? actor with | some p => p.living | none => false) = true) :
    livingAt g actor = true := by
  cases hp : g.player? actor with
  | none => simp [hp] at h
  | some p => simpa [livingAt, hp] using h

theorem proveClaim_succeeds (g : Game) (claimant idx : Nat) (p : Player)
    (hp : g.player? claimant = some p)
    (hidx : idx < p.influences.length) :
    ∃ g', g.proveClaim claimant idx = some g' := by
  refine ⟨_, proveClaim_some g claimant idx p hp hidx⟩

theorem eligible_blocker_ne_actor (g : Game) (actor : Nat) (action : Action) (pid : Nat)
    (ht : targetWellFormed g actor action = true)
    (hb : isBlockable action = true)
    (hmem : pid ∈ g.eligibleBlockers actor action) :
    pid ≠ actor := by
  cases action with
  | foreignAid =>
    exact ((mem_otherLiving g actor pid).1 (by simpa [Game.eligibleBlockers] using hmem)).2
  | assassinate t =>
    obtain ⟨hne, _, hl⟩ := targetWellFormed_targeted g actor t (.assassinate t) rfl ht
    have heq := (eligible_targeted_eq g actor t hl).1
    have : pid = t := by simpa [heq] using hmem
    exact this ▸ hne
  | steal t =>
    obtain ⟨hne, _, hl⟩ := targetWellFormed_targeted g actor t (.steal t) rfl ht
    have heq := (eligible_targeted_eq g actor t hl).2
    have : pid = t := by simpa [heq] using hmem
    exact this ▸ hne
  | income => simp [isBlockable, legalBlockRoles] at hb
  | coup t => simp [isBlockable, legalBlockRoles] at hb
  | tax => simp [isBlockable, legalBlockRoles] at hb
  | exchange => simp [isBlockable, legalBlockRoles] at hb

theorem phase_update_livingAt (g : Game) (phase : Phase) (i : Nat) :
    livingAt { g with phase := phase } i = livingAt g i :=
  livingAt_with_phase g phase i

theorem active_of_wf (g : Game) (hwf : WellFormed g)
    (hng : ∀ w, g.phase ≠ .gameOver w) :
    0 < g.players.length ∧
      (∃ j, livingAt g j = true) ∧
      g.actor < g.players.length ∧
      (∀ i p, g.player? i = some p → p.influences.length ≤ 2) ∧
      (g.livingWinner = none → 2 ≤ g.livingIds.length) := by
  obtain ⟨hn, _, hex, _⟩ := wf_active g hwf hng
  refine ⟨hn, hex, wf_actor_lt g hwf, fun i p hp => wf_player_influences g hwf hp, ?_⟩
  intro _
  exact wf_living_two g hwf hng

/-! ### Phase reconstruction -/

theorem living_match_of_livingAt (g : Game) (i : Nat)
    (h : livingAt g i = true) :
    (match g.player? i with | some p => p.living | none => false) = true :=
  h

theorem phaseWellFormed_of_awaitActionChallenge
    (g : Game) (actor : Nat) (action : Action) (claimed : Role) (pending : List Nat)
    (hphase : g.phase = .awaitActionChallenge actor action claimed pending)
    (hactor : actor = g.actor)
    (hlt : actor < g.players.length)
    (hchal : isChallengeable action = true)
    (hclaimed : claimedRoleForAction action = some claimed)
    (htarget : targetWellFormed g actor action = true)
    (hnodup : nodupB pending = true)
    (hrange : idsInRange g.players.length pending = true)
    (hall : allLiving g pending = true)
    (hne : ∀ x ∈ pending, x ≠ actor)
    (hliving : livingAt g actor = true) :
    phaseWellFormed g = true := by
  subst hactor
  unfold phaseWellFormed
  rw [hphase]
  simp [hlt, hchal, hclaimed, htarget, hnodup, hrange, hall, List.all_eq_true, bne_iff_ne]
  exact ⟨hne, hliving⟩

theorem phaseWellFormed_of_awaitProve
    (g : Game) (claimant challenger : Nat) (claimed : Role) (source : ChallengeSource)
    (action : Action) (actor : Nat)
    (hphase : g.phase = .awaitProve claimant challenger claimed source action actor)
    (hactor : actor = g.actor)
    (hclaimantLt : claimant < g.players.length)
    (hchallengerLt : challenger < g.players.length)
    (hne : claimant ≠ challenger)
    (htarget : targetWellFormed g actor action = true)
    (hsource :
      match source with
      | .action =>
        claimant = actor ∧ isChallengeable action = true ∧
          claimedRoleForAction action = some claimed
      | .block =>
        isBlockable action = true ∧ canBlockWith action claimed = true ∧ claimant ≠ actor)
    (hliving : livingAt g actor = true) :
    phaseWellFormed g = true := by
  subst hactor
  cases source with
  | action =>
    obtain ⟨hcl, hchal, hclaimed⟩ := hsource
    have hlt : g.actor < g.players.length := by simpa [hcl] using hclaimantLt
    unfold phaseWellFormed
    rw [hphase]
    simp [hlt, hchallengerLt, htarget, hcl, hchal, hclaimed]
    exact ⟨by simpa [hcl] using hne, hliving⟩
  | block =>
    obtain ⟨hb, hcan, hneA⟩ := hsource
    unfold phaseWellFormed
    rw [hphase]
    simp [hclaimantLt, hchallengerLt, hne, htarget, hb, hcan, hneA]
    exact hliving

theorem phaseWellFormed_of_awaitBlock
    (g : Game) (actor : Nat) (action : Action) (pending : List Nat)
    (hphase : g.phase = .awaitBlock actor action pending)
    (hactor : actor = g.actor)
    (hlt : actor < g.players.length)
    (hb : isBlockable action = true)
    (htarget : targetWellFormed g actor action = true)
    (hnodup : nodupB pending = true)
    (hrange : idsInRange g.players.length pending = true)
    (hall : allLiving g pending = true)
    (helig : pending.all (fun i => (g.eligibleBlockers actor action).contains i) = true)
    (hliving : livingAt g actor = true) :
    phaseWellFormed g = true := by
  subst hactor
  unfold phaseWellFormed
  rw [hphase]
  simp [hlt, hb, htarget, hnodup, hrange, hall]
  refine ⟨?_, hliving⟩
  intro x hx
  have := (List.all_eq_true.mp helig) x hx
  simpa [List.contains_iff_mem] using this

theorem phaseWellFormed_of_awaitBlockChallenge
    (g : Game) (actor : Nat) (action : Action) (blocker : Nat) (claimed : Role)
    (pending : List Nat)
    (hphase : g.phase = .awaitBlockChallenge actor action blocker claimed pending)
    (hactor : actor = g.actor)
    (hactorLt : actor < g.players.length)
    (hblockerLt : blocker < g.players.length)
    (hne : blocker ≠ actor)
    (hb : isBlockable action = true)
    (hcan : canBlockWith action claimed = true)
    (htarget : targetWellFormed g actor action = true)
    (hnodup : nodupB pending = true)
    (hrange : idsInRange g.players.length pending = true)
    (hall : allLiving g pending = true)
    (hneB : ∀ x ∈ pending, x ≠ blocker)
    (hblockerLiving : livingAt g blocker = true)
    (hactorLiving : livingAt g actor = true) :
    phaseWellFormed g = true := by
  subst hactor
  unfold phaseWellFormed
  rw [hphase]
  simp [hactorLt, hblockerLt, hne, hb, hcan, htarget, hnodup, hrange, hall,
    List.all_eq_true, bne_iff_ne]
  exact ⟨⟨hneB, hblockerLiving⟩, hactorLiving⟩

theorem phaseWellFormed_of_awaitLoseInfluence
    (g : Game) (actor loser : Nat) (next : Continuation)
    (hphase : g.phase = .awaitLoseInfluence actor loser next)
    (hactor : actor = g.actor)
    (hactorLt : actor < g.players.length)
    (hloserLt : loser < g.players.length)
    (hc : continuationWellFormed g next = true)
    (hmatch : continuationActorMatches g next = true)
    (hactorLiving : livingAt g actor = true)
    (hloser : ∃ p, g.player? loser = some p ∧ p.influences.length = 2) :
    phaseWellFormed g = true := by
  subst hactor
  obtain ⟨p, hp, hlen⟩ := hloser
  unfold phaseWellFormed
  rw [hphase]
  simp [hactorLt, hloserLt, hc, hmatch, hp, hlen]
  exact hactorLiving

theorem extract_awaitProve
    (g : Game) (claimant challenger : Nat) (claimed : Role) (source : ChallengeSource)
    (action : Action) (actor : Nat)
    (hphase : g.phase = .awaitProve claimant challenger claimed source action actor)
    (hpw : phaseWellFormed g = true) :
    actor = g.actor ∧
      claimant < g.players.length ∧
      challenger < g.players.length ∧
      claimant ≠ challenger ∧
      targetWellFormed g actor action = true ∧
      livingAt g actor = true ∧
      (match source with
        | .action =>
          claimant = actor ∧ isChallengeable action = true ∧
            claimedRoleForAction action = some claimed
        | .block =>
          isBlockable action = true ∧ canBlockWith action claimed = true ∧ claimant ≠ actor) := by
  unfold phaseWellFormed at hpw
  rw [hphase] at hpw
  cases source with
  | action =>
    simp [Bool.and_eq_true, beq_iff_eq, decide_eq_true_eq, bne_iff_ne] at hpw
    obtain ⟨⟨⟨⟨⟨⟨hactor, hclt⟩, hcht⟩, hne⟩, htw⟩, hsrc⟩, hlive⟩ := hpw
    refine ⟨hactor, hclt, hcht, hne, htw, player_living_of_phase g actor hlive, ?_⟩
    exact ⟨hsrc.1.1, hsrc.1.2, hsrc.2⟩
  | block =>
    simp [Bool.and_eq_true, beq_iff_eq, decide_eq_true_eq, bne_iff_ne] at hpw
    obtain ⟨⟨⟨⟨⟨⟨hactor, hclt⟩, hcht⟩, hne⟩, htw⟩, hsrc⟩, hlive⟩ := hpw
    refine ⟨hactor, hclt, hcht, hne, htw, player_living_of_phase g actor hlive, ?_⟩
    exact ⟨hsrc.1.1, hsrc.1.2, hsrc.2⟩

theorem extract_awaitBlock
    (g : Game) (actor : Nat) (action : Action) (pending : List Nat)
    (hphase : g.phase = .awaitBlock actor action pending)
    (hpw : phaseWellFormed g = true) :
    actor = g.actor ∧
      actor < g.players.length ∧
      isBlockable action = true ∧
      targetWellFormed g actor action = true ∧
      nodupB pending = true ∧
      idsInRange g.players.length pending = true ∧
      allLiving g pending = true ∧
      (∀ x ∈ pending, x ∈ g.eligibleBlockers actor action) ∧
      livingAt g actor = true := by
  unfold phaseWellFormed at hpw
  rw [hphase] at hpw
  simp [Bool.and_eq_true, beq_iff_eq, decide_eq_true_eq, List.all_eq_true,
    List.contains_iff_mem] at hpw
  obtain ⟨⟨⟨⟨⟨⟨⟨⟨hactor, hlt⟩, hb⟩, htw⟩, hnodup⟩, hrange⟩, hall⟩, helig⟩, hlive⟩ := hpw
  exact ⟨hactor, hlt, hb, htw, hnodup, hrange, hall, helig,
    player_living_of_phase g actor hlive⟩

theorem extract_awaitBlockChallenge
    (g : Game) (actor : Nat) (action : Action) (blocker : Nat) (claimed : Role)
    (pending : List Nat)
    (hphase : g.phase = .awaitBlockChallenge actor action blocker claimed pending)
    (hpw : phaseWellFormed g = true) :
    actor = g.actor ∧
      actor < g.players.length ∧
      blocker < g.players.length ∧
      blocker ≠ actor ∧
      isBlockable action = true ∧
      canBlockWith action claimed = true ∧
      targetWellFormed g actor action = true ∧
      nodupB pending = true ∧
      idsInRange g.players.length pending = true ∧
      allLiving g pending = true ∧
      (∀ x ∈ pending, x ≠ blocker) ∧
      livingAt g blocker = true ∧
      livingAt g actor = true := by
  unfold phaseWellFormed at hpw
  rw [hphase] at hpw
  simp [Bool.and_eq_true, beq_iff_eq, decide_eq_true_eq, List.all_eq_true, bne_iff_ne] at hpw
  obtain ⟨⟨⟨⟨⟨⟨⟨⟨⟨⟨⟨⟨hactor, hactorLt⟩, hblockerLt⟩, hne⟩, hb⟩, hcan⟩, htw⟩, hnodup⟩,
    hrange⟩, hall⟩, hneB⟩, hblockerLive⟩, hactorLive⟩ := hpw
  exact ⟨hactor, hactorLt, hblockerLt, hne, hb, hcan, htw, hnodup, hrange, hall, hneB,
    player_living_of_phase g blocker hblockerLive,
    player_living_of_phase g actor hactorLive⟩

theorem extract_awaitLoseInfluence
    (g : Game) (actor loser : Nat) (next : Continuation)
    (hphase : g.phase = .awaitLoseInfluence actor loser next)
    (hpw : phaseWellFormed g = true) :
    actor = g.actor ∧
      actor < g.players.length ∧
      loser < g.players.length ∧
      continuationWellFormed g next = true ∧
      continuationActorMatches g next = true ∧
      livingAt g actor = true ∧
      (∃ p, g.player? loser = some p ∧ p.influences.length = 2) := by
  unfold phaseWellFormed at hpw
  rw [hphase] at hpw
  simp [Bool.and_eq_true, beq_iff_eq, decide_eq_true_eq] at hpw
  obtain ⟨⟨⟨⟨⟨⟨hactor, hactorLt⟩, hloserLt⟩, hc⟩, hmatch⟩, hlive⟩, hloser⟩ := hpw
  refine ⟨hactor, hactorLt, hloserLt, hc, hmatch, player_living_of_phase g actor hlive, ?_⟩
  cases hp : g.player? loser with
  | none => simp [hp] at hloser
  | some p =>
    refine ⟨p, rfl, ?_⟩
    simpa [hp] using hloser

theorem extract_awaitExchange
    (g : Game) (actor : Nat) (drawn : List Role)
    (hphase : g.phase = .awaitExchange actor drawn)
    (hpw : phaseWellFormed g = true) :
    actor = g.actor ∧
      actor < g.players.length ∧
      drawn.length = 2 ∧
      livingAt g actor = true := by
  unfold phaseWellFormed at hpw
  rw [hphase] at hpw
  simp [Bool.and_eq_true, beq_iff_eq, decide_eq_true_eq] at hpw
  obtain ⟨⟨⟨hactor, hlt⟩, hdrawn⟩, hlive⟩ := hpw
  exact ⟨hactor, hlt, hdrawn, player_living_of_phase g actor hlive⟩

theorem canBlockWith_isBlockable (action : Action) (role : Role)
    (h : canBlockWith action role = true) :
    isBlockable action = true := by
  cases action <;> simp [canBlockWith, legalBlockRoles, isBlockable] at h ⊢

theorem otherLiving_with_phase (g : Game) (phase : Phase) (except : Nat) :
    ({ g with phase := phase }).otherLiving except = g.otherLiving except := by
  simp [Game.otherLiving, livingIds_with_phase]

theorem deck_livingAt (g : Game) (deck : List Role) (i : Nat) :
    livingAt { g with deck := deck } i = livingAt g i := by
  simp [livingAt, Game.player?]

theorem deck_length (g : Game) (deck : List Role) :
    ({ g with deck := deck }).players.length = g.players.length := rfl

theorem deck_actor (g : Game) (deck : List Role) :
    ({ g with deck := deck }).actor = g.actor := rfl

theorem maybeRefund_length (g : Game) (actor : Nat) (action : Action) :
    (maybeRefundBlockedAssassinate g actor action).players.length = g.players.length := by
  cases action with
  | assassinate t =>
    by_cases hflag : refundAssassinateOnSuccessfulBlock = true
    · simp [maybeRefundBlockedAssassinate, hflag, addCoins_length]
    · have hfalse : refundAssassinateOnSuccessfulBlock = false := by
        cases h : refundAssassinateOnSuccessfulBlock <;> simp_all
      simp [maybeRefundBlockedAssassinate, hfalse]
  | income => simp [maybeRefundBlockedAssassinate]
  | foreignAid => simp [maybeRefundBlockedAssassinate]
  | coup t => simp [maybeRefundBlockedAssassinate]
  | tax => simp [maybeRefundBlockedAssassinate]
  | steal t => simp [maybeRefundBlockedAssassinate]
  | exchange => simp [maybeRefundBlockedAssassinate]

theorem maybeRefund_phase (g : Game) (actor : Nat) (action : Action) :
    (maybeRefundBlockedAssassinate g actor action).phase = g.phase := by
  cases action with
  | assassinate t =>
    by_cases hflag : refundAssassinateOnSuccessfulBlock = true
    · simp [maybeRefundBlockedAssassinate, hflag, addCoins_phase]
    · have hfalse : refundAssassinateOnSuccessfulBlock = false := by
        cases h : refundAssassinateOnSuccessfulBlock <;> simp_all
      simp [maybeRefundBlockedAssassinate, hfalse]
  | income => simp [maybeRefundBlockedAssassinate]
  | foreignAid => simp [maybeRefundBlockedAssassinate]
  | coup t => simp [maybeRefundBlockedAssassinate]
  | tax => simp [maybeRefundBlockedAssassinate]
  | steal t => simp [maybeRefundBlockedAssassinate]
  | exchange => simp [maybeRefundBlockedAssassinate]

theorem maybeRefund_livingAt (g : Game) (actor : Nat) (action : Action) (j : Nat) :
    livingAt (maybeRefundBlockedAssassinate g actor action) j = livingAt g j := by
  cases action with
  | assassinate t =>
    by_cases hflag : refundAssassinateOnSuccessfulBlock = true
    · have hcoins := addCoins_livingAt g actor assassinateCost j
      simpa [maybeRefundBlockedAssassinate, hflag, livingAt, treasury_update_player] using hcoins
    · have hfalse : refundAssassinateOnSuccessfulBlock = false := by
        cases h : refundAssassinateOnSuccessfulBlock <;> simp_all
      simp [maybeRefundBlockedAssassinate, hfalse]
  | income => simp [maybeRefundBlockedAssassinate]
  | foreignAid => simp [maybeRefundBlockedAssassinate]
  | coup t => simp [maybeRefundBlockedAssassinate]
  | tax => simp [maybeRefundBlockedAssassinate]
  | steal t => simp [maybeRefundBlockedAssassinate]
  | exchange => simp [maybeRefundBlockedAssassinate]

theorem finishSuccessfulBlock_phaseWellFormed (g : Game) (actor : Nat) (action : Action)
    (hn : 0 < g.players.length)
    (hex : ∃ j, livingAt g j = true)
    (hng : ∀ w, g.phase ≠ .gameOver w) :
    phaseWellFormed (finishSuccessfulBlock g actor action) = true := by
  let gr := maybeRefundBlockedAssassinate g actor action
  have hn' : 0 < gr.players.length := by simpa [gr, maybeRefund_length] using hn
  have hex' : ∃ j, livingAt gr j = true := by
    obtain ⟨j, hj⟩ := hex
    exact ⟨j, by simpa [gr, maybeRefund_livingAt] using hj⟩
  have hng' : ∀ w, gr.phase ≠ .gameOver w := by
    intro w hp
    exact hng w (by simpa [gr, maybeRefund_phase] using hp)
  simpa [finishSuccessfulBlock, gr] using endTurn_of_active gr hn' hex' hng'

theorem reveal_two_stays_living (g : Game) (loser idx : Nat) (p : Player)
    (hp : g.player? loser = some p)
    (h2 : p.influences.length = 2)
    (hidx : idx < p.influences.length) :
    livingAt (g.revealInfluence loser idx) loser = true := by
  have hcard : ∃ card, p.influences[idx]? = some card :=
    ⟨p.influences[idx], List.getElem?_eq_getElem hidx⟩
  obtain ⟨card, hc⟩ := hcard
  have hlt := player_some_lt hp
  let next : Player :=
    { p with influences := p.influences.eraseIdx idx, revealed := p.revealed ++ [card] }
  have hnextLen : next.influences.length = 1 := by
    simp [next, List.length_eraseIdx_of_lt hidx, h2]
  have hnextLive : next.living = true := by
    have hne : next.influences ≠ [] := by
      intro hnil
      simp [hnil] at hnextLen
    simp [Player.living, hne]
  have hs := setPlayer_player_self' (g := g) (i := loser) (p := next) hlt
  have hrev : g.revealInfluence loser idx = (g.setPlayer loser next).eliminateIfDead loser := by
    simp [Game.revealInfluence, hp, hc, next]
  have hdead : (next.influences.isEmpty && next.coins != 0) = false := by
    have hne : next.influences ≠ [] := by
      intro hnil
      simp [hnil] at hnextLen
    simp [hne]
  have hlook : (g.revealInfluence loser idx).player? loser = some next := by
    rw [hrev]
    unfold Game.eliminateIfDead
    rw [hs]
    simp [hdead]
    exact hs
  simp [livingAt, hlook, hnextLive]

theorem continuationActor_of_matches (g : Game) (next : Continuation)
    (h : continuationActorMatches g next = true) :
    ∀ a, continuationActor next = some a → a = g.actor := by
  intro a ha
  cases next with
  | endTurn => cases ha
  | blockSucceeded => cases ha
  | openBlockOrResolve _ actor =>
    have : a = actor := Option.some.inj ha.symm
    have : actor = g.actor := by simpa [continuationActorMatches, beq_iff_eq] using h
    simp [this, ‹a = actor›]
  | resolveAction _ actor =>
    have : a = actor := Option.some.inj ha.symm
    have : actor = g.actor := by simpa [continuationActorMatches, beq_iff_eq] using h
    simp [this, ‹a = actor›]
  | cancelAction _ actor =>
    have : a = actor := Option.some.inj ha.symm
    have : actor = g.actor := by simpa [continuationActorMatches, beq_iff_eq] using h
    simp [this, ‹a = actor›]
  | afterFailedBlockChallenge _ actor =>
    have : a = actor := Option.some.inj ha.symm
    have : actor = g.actor := by simpa [continuationActorMatches, beq_iff_eq] using h
    simp [this, ‹a = actor›]

theorem continuationActorMatches_reveal (g : Game) (loser idx : Nat) (next : Continuation)
    (h : continuationActorMatches g next = true) :
    continuationActorMatches (g.revealInfluence loser idx) next = true := by
  cases next <;> simp [continuationActorMatches, reveal_actor] at h ⊢ <;> exact h

theorem reveal_livingAt_actor_after_two (g : Game) (loser idx actor : Nat) (p : Player)
    (hp : g.player? loser = some p)
    (h2 : p.influences.length = 2)
    (hidx : idx < p.influences.length)
    (hlive : livingAt g actor = true) :
    livingAt (g.revealInfluence loser idx) actor = true := by
  by_cases h : loser = actor
  · subst h
    exact reveal_two_stays_living g loser idx p hp h2 hidx
  · have hcard : p.influences[idx]? = some p.influences[idx] :=
      List.getElem?_eq_getElem hidx
    have := reveal_livingAt_other g loser idx actor h hp hcard
    simpa [this] using hlive

theorem setPlayer_same_length_livingAt
    (g : Game) (i : Nat) (p q : Player) (j : Nat)
    (hp : g.player? i = some p)
    (hlen : q.influences.length = p.influences.length) :
    livingAt (g.setPlayer i q) j = livingAt g j := by
  have hempty : q.influences.isEmpty = p.influences.isEmpty := by
    cases hq : q.influences.isEmpty <;> cases hpE : p.influences.isEmpty
    · rfl
    · have : p.influences.length = 0 := List.isEmpty_iff_length_eq_zero.mp hpE
      have : q.influences.length ≠ 0 := by
        intro hz
        have : q.influences.isEmpty = true := List.isEmpty_iff_length_eq_zero.mpr hz
        simp [hq] at this
      omega
    · have : q.influences.length = 0 := List.isEmpty_iff_length_eq_zero.mp hq
      have : p.influences.length ≠ 0 := by
        intro hz
        have : p.influences.isEmpty = true := List.isEmpty_iff_length_eq_zero.mpr hz
        simp [hpE] at this
      omega
    · rfl
  by_cases h : i = j
  · subst h
    have hlt := player_some_lt hp
    have hs := setPlayer_player_self' (g := g) (i := i) (p := q) hlt
    simp [livingAt, hs, hp, Player.living, hempty]
  · simp [livingAt, setPlayer_player_ne' g i j q h]

theorem setPlayer_actor (g : Game) (i : Nat) (p : Player) :
    (g.setPlayer i p).actor = g.actor := rfl

theorem setPlayer_phase (g : Game) (i : Nat) (p : Player) :
    (g.setPlayer i p).phase = g.phase := rfl

/-- A successful non-declare command leaves a well-formed phase. -/
theorem response_step_phaseWellFormed
    (g g' : Game) (pid : Nat) (cmd : Command)
    (hwf : WellFormed g)
    (hstep : step g pid cmd = .ok g')
    (hcmd : cmd.toAction = none) :
    phaseWellFormed g' = true := by
  have hng := step_ok_not_gameOver hstep
  have hpw := wf_phase g hwf
  obtain ⟨hn, hex, hactorLt, hinfl, h2⟩ := active_of_wf g hwf hng
  -- Successful steps come from a living seat.
  have hpid : ∃ p, g.player? pid = some p ∧ p.living = true := by
    cases hp : g.phase with
    | gameOver w => simp [step, hp] at hstep
    | awaitAction a =>
      simp [step, hp, hcmd] at hstep
      cases hpl : g.player? pid with
      | none => simp [hpl] at hstep
      | some p =>
        simp [hpl] at hstep
        by_cases hl : p.living = true
        · exact ⟨p, rfl, hl⟩
        · simp [hl] at hstep
    | awaitActionChallenge a act c pending =>
      simp [step, hp, hcmd] at hstep
      cases hpl : g.player? pid with
      | none => simp [hpl] at hstep
      | some p =>
        simp [hpl] at hstep
        by_cases hl : p.living = true
        · exact ⟨p, rfl, hl⟩
        · simp [hl] at hstep
    | awaitProve c ch r s a actor =>
      simp [step, hp, hcmd] at hstep
      cases hpl : g.player? pid with
      | none => simp [hpl] at hstep
      | some p =>
        simp [hpl] at hstep
        by_cases hl : p.living = true
        · exact ⟨p, rfl, hl⟩
        · simp [hl] at hstep
    | awaitBlock a act pending =>
      simp [step, hp, hcmd] at hstep
      cases hpl : g.player? pid with
      | none => simp [hpl] at hstep
      | some p =>
        simp [hpl] at hstep
        by_cases hl : p.living = true
        · exact ⟨p, rfl, hl⟩
        · simp [hl] at hstep
    | awaitBlockChallenge a act b c pending =>
      simp [step, hp, hcmd] at hstep
      cases hpl : g.player? pid with
      | none => simp [hpl] at hstep
      | some p =>
        simp [hpl] at hstep
        by_cases hl : p.living = true
        · exact ⟨p, rfl, hl⟩
        · simp [hl] at hstep
    | awaitLoseInfluence a l n =>
      simp [step, hp, hcmd] at hstep
      cases hpl : g.player? pid with
      | none => simp [hpl] at hstep
      | some p =>
        simp [hpl] at hstep
        by_cases hl : p.living = true
        · exact ⟨p, rfl, hl⟩
        · simp [hl] at hstep
    | awaitExchange a d =>
      simp [step, hp, hcmd] at hstep
      cases hpl : g.player? pid with
      | none => simp [hpl] at hstep
      | some p =>
        simp [hpl] at hstep
        by_cases hl : p.living = true
        · exact ⟨p, rfl, hl⟩
        · simp [hl] at hstep
  obtain ⟨pSeat, hpSeat, hlSeat⟩ := hpid
  cases hphase : g.phase with
  | gameOver w => exact (hng w hphase).elim
  | awaitAction actor =>
    -- Response commands are illegal while waiting for an action.
    simp [step, hphase, hpSeat, hlSeat, hcmd] at hstep
    cases cmd with
    | challenge => simp [applyChallenge, hphase] at hstep
    | pass => simp [applyPass, hphase] at hstep
    | block r => simp [applyBlock, hphase] at hstep
    | prove i => simp [applyProve, hphase] at hstep
    | concede => simp [applyConcede, hphase] at hstep
    | reveal i => simp [applyReveal, hphase] at hstep
    | returnCards i j => simp [applyReturnCards, hphase] at hstep
    | income => simp [Command.toAction] at hcmd
    | foreignAid => simp [Command.toAction] at hcmd
    | coup t => simp [Command.toAction] at hcmd
    | tax => simp [Command.toAction] at hcmd
    | assassinate t => simp [Command.toAction] at hcmd
    | steal t => simp [Command.toAction] at hcmd
    | exchange => simp [Command.toAction] at hcmd
  | awaitActionChallenge actor action claimed pending =>
    simp [phaseWellFormed, hphase, Bool.and_eq_true, beq_iff_eq, decide_eq_true_eq,
      List.all_eq_true, bne_iff_ne] at hpw
    have hactorEq : actor = g.actor := hpw.1.1.1.1.1.1.1.1.1
    have hactorLt' : actor < g.players.length := hpw.1.1.1.1.1.1.1.1.2
    have hchal : isChallengeable action = true := hpw.1.1.1.1.1.1.1.2
    have hclaimed : claimedRoleForAction action = some claimed := hpw.1.1.1.1.1.1.2
    have htarget : targetWellFormed g actor action = true := hpw.1.1.1.1.1.2
    have hnodup : nodupB pending = true := hpw.1.1.1.1.2
    have hrange : idsInRange g.players.length pending = true := hpw.1.1.1.2
    have hall : allLiving g pending = true := hpw.1.1.2
    have hneActorAll : ∀ x ∈ pending, x ≠ actor := hpw.1.2
    have hactorLiving : livingAt g actor = true := player_living_of_phase g actor hpw.2
    have hfacts : targetFacts g actor action := targetFacts_of_wellFormed g actor action htarget
    have hrangeAll : ∀ x ∈ pending, x < g.players.length := by
      simpa [idsInRange, List.all_eq_true, decide_eq_true_eq] using hrange
    have hrangeB : idsInRange g.players.length pending = true := by
      simp [idsInRange, List.all_eq_true, decide_eq_true_eq]
      exact hrangeAll
    have hneActor : pending.all (· != actor) = true := by
      simp [List.all_eq_true, bne_iff_ne]
      exact hneActorAll
    cases cmd with
    | pass =>
      simp [step, hphase, hpSeat, hlSeat, hcmd, applyPass] at hstep
      split at hstep
      · cases hstep
      · split at hstep
        · let pending' := pending.filter (· != pid)
          split at hstep
          · cases hstep
            have hwin : g.livingWinner = none :=
              livingWinner_none_of_wf_nonterminal g hwf hng
            exact openBlockOrResolve_loose g actor action hn hwin hex (h2 hwin) hng
              hactorEq hactorLt hactorLiving hfacts hinfl
          · cases hstep
            refine phaseWellFormed_of_awaitActionChallenge
              { g with phase := .awaitActionChallenge actor action claimed pending' }
              actor action claimed pending' rfl ?_ ?_ hchal hclaimed ?_ ?_ ?_ ?_ ?_ ?_
            · simpa using hactorEq
            · simpa using hactorLt'
            · simpa [targetWellFormed_with_phase] using htarget
            · exact nodupB_filter_ne pending pid hnodup
            · simpa using idsInRange_filter_ne g.players.length pending pid hrangeB
            · simpa [allLiving_with_phase] using allLiving_filter_ne g pending pid hall
            · intro x hx
              exact hneActorAll x ((mem_filter_ne).1 hx).1
            · simpa [phase_update_livingAt] using hactorLiving
        · cases hstep
    | challenge =>
      simp [step, hphase, hpSeat, hlSeat, hcmd, applyChallenge] at hstep
      split at hstep
      · cases hstep
      · split at hstep
        · cases hstep
          have hpidMem : pid ∈ pending := by
            rename_i _ hpend
            simpa [List.contains_iff_mem] using hpend
          have hpidNe : pid ≠ actor := hneActorAll pid hpidMem
          have hpidLt : pid < g.players.length := hrangeAll pid hpidMem
          refine phaseWellFormed_of_awaitProve
            { g with phase := .awaitProve actor pid claimed .action action actor }
            actor pid claimed .action action actor rfl ?_ hactorLt' hpidLt
            (Ne.symm hpidNe) ?_ ⟨rfl, hchal, hclaimed⟩ ?_
          · simpa using hactorEq
          · simpa [targetWellFormed_with_phase] using htarget
          · simpa [phase_update_livingAt] using hactorLiving
        · cases hstep
    | block r =>
      simp [step, hphase, hpSeat, hlSeat, applyBlock] at hstep
      cases hstep
    | prove i =>
      simp [step, hphase, hpSeat, hlSeat, applyProve] at hstep
      cases hstep
    | concede =>
      simp [step, hphase, hpSeat, hlSeat, applyConcede] at hstep
      cases hstep
    | reveal i =>
      simp [step, hphase, hpSeat, hlSeat, applyReveal] at hstep
      cases hstep
    | returnCards i j =>
      simp [step, hphase, hpSeat, hlSeat, applyReturnCards] at hstep
      cases hstep
    | income => simp [Command.toAction] at hcmd
    | foreignAid => simp [Command.toAction] at hcmd
    | coup t => simp [Command.toAction] at hcmd
    | tax => simp [Command.toAction] at hcmd
    | assassinate t => simp [Command.toAction] at hcmd
    | steal t => simp [Command.toAction] at hcmd
    | exchange => simp [Command.toAction] at hcmd
  | awaitProve claimant challenger claimed source action actor =>
    obtain ⟨hactorEq, hclaimantLt, hchallengerLt, hneClaim, htarget, hactorLiving, hsource⟩ :=
      extract_awaitProve g claimant challenger claimed source action actor hphase hpw
    have hactorLt' : actor < g.players.length := by simpa [hactorEq] using hactorLt
    have hfacts : targetFacts g actor action := targetFacts_of_wellFormed g actor action htarget
    have hwin : g.livingWinner = none := livingWinner_none_of_wf_nonterminal g hwf hng
    have hactorLivingNow : livingAt g g.actor = true := by simpa [hactorEq] using hactorLiving
    cases cmd with
    | prove idx =>
      simp [step, hphase, hpSeat, hlSeat, hcmd, applyProve] at hstep
      split at hstep
      · rename_i hclaim
        cases hcard : pSeat.influences[idx]? with
        | none => simp [hpSeat, hcard] at hstep
        | some card =>
          simp [hpSeat, hcard] at hstep
          split at hstep
          · rename_i hmatch
            cases hswap : g.proveClaim pid idx with
            | none => simp [hswap] at hstep
            | some proved =>
              simp [hswap] at hstep
              cases hstep
              have hidx : idx < pSeat.influences.length :=
                (List.getElem?_eq_some_iff.mp hcard).1
              have hclaimEq : claimant = pid := hclaim
              have hpClaim : g.player? claimant = some pSeat := by
                simpa [hclaimEq] using hpSeat
              have hswapC : g.proveClaim claimant idx = some proved := by
                simpa [hclaimEq] using hswap
              have hlenP := proveClaim_length_players g proved claimant idx hswapC
              have hactorP := proveClaim_actor g proved claimant idx hswapC
              have hphaseP := proveClaim_phase g proved claimant idx hswapC
              have hnP : 0 < proved.players.length := by simpa [hlenP] using hn
              have hngP : ∀ w, proved.phase ≠ .gameOver w := by
                intro w hp
                exact hng w (by simpa [hphaseP] using hp)
              have hactorLtP : proved.actor < proved.players.length := by
                simpa [hactorP, hlenP] using hactorLt
              have hinflP := proveClaim_influences_le g proved claimant idx pSeat hpClaim hidx hswapC hinfl
              have hliveP : livingAt proved actor = true := by
                simpa [proveClaim_livingAt g proved claimant idx actor pSeat hpClaim hidx hswapC]
                  using hactorLiving
              have hliveNowP : livingAt proved proved.actor = true := by
                simpa [hactorP, hactorEq] using hliveP
              have hwinP : proved.livingWinner = none := by
                simpa [proveClaim_livingWinner g proved claimant idx pSeat hpClaim hidx hswapC]
                  using hwin
              have h2P : proved.livingWinner = none → 2 ≤ proved.livingIds.length := by
                intro _
                have := proveClaim_livingIds g proved claimant idx pSeat hpClaim hidx hswapC
                simpa [this] using h2 hwin
              cases source with
              | action =>
                have hclaimantActor : claimant = actor := hsource.1
                have hneLoser : challenger ≠ actor := by
                  intro heq
                  exact hneClaim (hclaimantActor.trans heq.symm)
                have hc :
                    continuationWellFormed proved (.openBlockOrResolve action actor) = true := by
                  have hc0 :
                      continuationWellFormed g (.openBlockOrResolve action actor) = true :=
                    continuationWellFormed_of_facts g actor action _ hactorLt'
                      hfacts (Or.inl rfl)
                  exact proveClaim_preserves_continuation g proved claimant idx _ hswapC hc0
                refine loseInfluence_phaseWellFormed proved challenger
                  (.openBlockOrResolve action actor) hnP hngP hactorLtP hinflP hc ?_ ?_ ?_ h2P
                  hliveNowP
                · intro a ha
                  have : a = actor := Option.some.inj ha.symm
                  simpa [this, hactorP, hactorEq]
                · intro _ a ha
                  have : a = actor := Option.some.inj ha.symm
                  simpa [this] using hliveP
                · intro _ a ha
                  have : a = actor := Option.some.inj ha.symm
                  simpa [this] using hneLoser
              | block =>
                have hc :
                    continuationWellFormed proved .blockSucceeded = true := by
                  simp [continuationWellFormed]
                refine loseInfluence_phaseWellFormed proved challenger .blockSucceeded
                  hnP hngP hactorLtP hinflP hc ?_ ?_ ?_ h2P hliveNowP
                · intro a ha; cases ha
                · intro hneed; cases hneed
                · intro hneed; cases hneed
          · cases hstep
      · cases hstep
    | concede =>
      simp [step, hphase, hpSeat, hlSeat, hcmd, applyConcede] at hstep
      split at hstep
      · rename_i hclaim
        cases source with
        | action =>
          cases hstep
          let gr := refundAssassinate g actor action
          have hlenR := refund_length g actor action
          have hactorR := refund_actor g actor action
          have hphaseR := refund_phase g actor action
          have hnR : 0 < gr.players.length := by simpa [gr, hlenR] using hn
          have hngR : ∀ w, gr.phase ≠ .gameOver w := by
            intro w hp
            exact hng w (by simpa [gr, hphaseR] using hp)
          have hactorLtR : gr.actor < gr.players.length := by
            simpa [gr, hactorR, hlenR] using hactorLt
          have hinflR := refund_influences_le g actor action hinfl
          have hliveNowR : livingAt gr gr.actor = true := by
            have hliveG : livingAt g g.actor = true := by
              simpa [hactorEq] using hactorLiving
            simpa [gr, hactorR, refund_livingAt] using hliveG
          have hwinR : gr.livingWinner = none := by
            simpa [gr, refund_livingWinner] using hwin
          have h2R : gr.livingWinner = none → 2 ≤ gr.livingIds.length := by
            intro _
            simpa [gr, refund_livingIds] using h2 hwin
          have hc : continuationWellFormed gr .endTurn = true := by
            simp [continuationWellFormed]
          refine loseInfluence_phaseWellFormed gr claimant .endTurn hnR hngR hactorLtR hinflR
            hc ?_ ?_ ?_ h2R hliveNowR
          · intro a ha; cases ha
          · intro hneed; cases hneed
          · intro hneed; cases hneed
        | block =>
          cases hstep
          have hneBlocker : claimant ≠ actor := hsource.2.2
          have hliveActor : livingAt g actor = true := hactorLiving
          have hc :
              continuationWellFormed g (.afterFailedBlockChallenge action actor) = true :=
            continuationWellFormed_of_facts g actor action _ hactorLt' hfacts
              (Or.inr (Or.inr (Or.inr rfl)))
          refine loseInfluence_phaseWellFormed g claimant
            (.afterFailedBlockChallenge action actor) hn (fun w hp => hng w hp) hactorLt hinfl
            hc ?_ ?_ ?_ (fun _ => h2 hwin) hactorLivingNow
          · intro a ha
            have : a = actor := Option.some.inj ha.symm
            simpa [this, hactorEq]
          · intro _ a ha
            have : a = actor := Option.some.inj ha.symm
            simpa [this] using hliveActor
          · intro _ a ha
            have : a = actor := Option.some.inj ha.symm
            simpa [this] using hneBlocker
      · cases hstep
    | challenge =>
      simp [step, hphase, hpSeat, hlSeat, applyChallenge] at hstep
      cases hstep
    | pass =>
      simp [step, hphase, hpSeat, hlSeat, applyPass] at hstep
      cases hstep
    | block r =>
      simp [step, hphase, hpSeat, hlSeat, applyBlock] at hstep
      cases hstep
    | reveal i =>
      simp [step, hphase, hpSeat, hlSeat, applyReveal] at hstep
      cases hstep
    | returnCards i j =>
      simp [step, hphase, hpSeat, hlSeat, applyReturnCards] at hstep
      cases hstep
    | income => simp [Command.toAction] at hcmd
    | foreignAid => simp [Command.toAction] at hcmd
    | coup t => simp [Command.toAction] at hcmd
    | tax => simp [Command.toAction] at hcmd
    | assassinate t => simp [Command.toAction] at hcmd
    | steal t => simp [Command.toAction] at hcmd
    | exchange => simp [Command.toAction] at hcmd
  | awaitBlock actor action pending =>
    obtain ⟨hactorEq, hactorLt', hb, htarget, hnodup, hrange, hall, heligAll, hactorLiving⟩ :=
      extract_awaitBlock g actor action pending hphase hpw
    have hfacts : targetFacts g actor action := targetFacts_of_wellFormed g actor action htarget
    have hrangeAll : ∀ x ∈ pending, x < g.players.length := by
      simpa [idsInRange, List.all_eq_true, decide_eq_true_eq] using hrange
    have hrangeB : idsInRange g.players.length pending = true := by
      simp [idsInRange, List.all_eq_true, decide_eq_true_eq]
      exact hrangeAll
    have helig : pending.all (fun i => (g.eligibleBlockers actor action).contains i) = true := by
      simp [List.all_eq_true, List.contains_iff_mem]
      exact heligAll
    have hwin : g.livingWinner = none := livingWinner_none_of_wf_nonterminal g hwf hng
    cases cmd with
    | pass =>
      simp [step, hphase, hpSeat, hlSeat, hcmd, applyPass] at hstep
      split at hstep
      · let pending' := pending.filter (· != pid)
        split at hstep
        · cases hstep
          exact resolveAction_loose g actor action hn hwin hex (h2 hwin) hng
            hactorEq hactorLt hactorLiving hfacts hinfl
        · cases hstep
          refine phaseWellFormed_of_awaitBlock
            { g with phase := .awaitBlock actor action pending' }
            actor action pending' rfl ?_ ?_ hb ?_ ?_ ?_ ?_ ?_ ?_
          · simpa using hactorEq
          · simpa using hactorLt'
          · simpa [targetWellFormed_with_phase] using htarget
          · exact nodupB_filter_ne pending pid hnodup
          · simpa using idsInRange_filter_ne g.players.length pending pid hrangeB
          · simpa [allLiving_with_phase] using allLiving_filter_ne g pending pid hall
          · have helig' :
                pending'.all
                  (fun i =>
                    (({ g with phase := .awaitBlock actor action pending' }).eligibleBlockers
                      actor action).contains i) = true := by
              rw [List.all_eq_true]
              intro x hx
              have hxmem : x ∈ pending :=
                ((mem_filter_ne).1 (by simpa [pending'] using hx)).1
              have hmem := heligAll x hxmem
              simpa [eligibleBlockers_with_phase, List.contains_iff_mem] using hmem
            exact helig'
          · simpa [phase_update_livingAt] using hactorLiving
      · cases hstep
    | block role =>
      simp [step, hphase, hpSeat, hlSeat, hcmd, applyBlock] at hstep
      split at hstep
      · split at hstep
        · rename_i hcan
          split at hstep
          · cases hstep
            exact finishSuccessfulBlock_phaseWellFormed g actor action hn hex hng
          · cases hstep
            have hpidMem : pid ∈ pending := by
              rename_i hpend _
              simpa [List.contains_iff_mem] using hpend
            have hpidElig : pid ∈ g.eligibleBlockers actor action := heligAll pid hpidMem
            have hpidNe : pid ≠ actor :=
              eligible_blocker_ne_actor g actor action pid htarget hb hpidElig
            have hpidLt : pid < g.players.length := hrangeAll pid hpidMem
            have hchecks := otherLiving_phase_checks g pid
            have hb' : isBlockable action = true := canBlockWith_isBlockable action role hcan
            refine phaseWellFormed_of_awaitBlockChallenge
              { g with phase := .awaitBlockChallenge actor action pid role (g.otherLiving pid) }
              actor action pid role (g.otherLiving pid) rfl ?_ ?_ hpidLt hpidNe hb' hcan ?_
              ?_ ?_ ?_ ?_ ?_ ?_
            · simpa using hactorEq
            · simpa using hactorLt'
            · simpa [targetWellFormed_with_phase] using htarget
            · simpa [otherLiving_with_phase] using hchecks.1
            · simpa [otherLiving_with_phase] using hchecks.2.1
            · simpa [allLiving_with_phase, otherLiving_with_phase] using hchecks.2.2.1
            · intro x hx
              have hx' : x ∈ g.otherLiving pid := by
                simpa [otherLiving_with_phase] using hx
              exact ((mem_otherLiving g pid x).1 hx').2
            · have hpidLive : livingAt g pid = true := by
                simpa [livingAt, hpSeat] using hlSeat
              simpa [phase_update_livingAt] using hpidLive
            · simpa [phase_update_livingAt] using hactorLiving
        · cases hstep
      · cases hstep
    | challenge =>
      simp [step, hphase, hpSeat, hlSeat, applyChallenge] at hstep
      cases hstep
    | prove i =>
      simp [step, hphase, hpSeat, hlSeat, applyProve] at hstep
      cases hstep
    | concede =>
      simp [step, hphase, hpSeat, hlSeat, applyConcede] at hstep
      cases hstep
    | reveal i =>
      simp [step, hphase, hpSeat, hlSeat, applyReveal] at hstep
      cases hstep
    | returnCards i j =>
      simp [step, hphase, hpSeat, hlSeat, applyReturnCards] at hstep
      cases hstep
    | income => simp [Command.toAction] at hcmd
    | foreignAid => simp [Command.toAction] at hcmd
    | coup t => simp [Command.toAction] at hcmd
    | tax => simp [Command.toAction] at hcmd
    | assassinate t => simp [Command.toAction] at hcmd
    | steal t => simp [Command.toAction] at hcmd
    | exchange => simp [Command.toAction] at hcmd
  | awaitBlockChallenge actor action blocker claimed pending =>
    obtain ⟨hactorEq, hactorLt', hblockerLt, hblockerNe, hb, hcan, htarget, hnodup, hrange, hall,
      hneBlockAll, hblockerLiving, hactorLiving⟩ :=
      extract_awaitBlockChallenge g actor action blocker claimed pending hphase hpw
    have hrangeAll : ∀ x ∈ pending, x < g.players.length := by
      simpa [idsInRange, List.all_eq_true, decide_eq_true_eq] using hrange
    have hrangeB : idsInRange g.players.length pending = true := by
      simp [idsInRange, List.all_eq_true, decide_eq_true_eq]
      exact hrangeAll
    cases cmd with
    | pass =>
      simp [step, hphase, hpSeat, hlSeat, hcmd, applyPass] at hstep
      split at hstep
      · cases hstep
      · split at hstep
        · let pending' := pending.filter (· != pid)
          split at hstep
          · cases hstep
            exact finishSuccessfulBlock_phaseWellFormed g actor action hn hex hng
          · cases hstep
            refine phaseWellFormed_of_awaitBlockChallenge
              { g with phase := .awaitBlockChallenge actor action blocker claimed pending' }
              actor action blocker claimed pending' rfl ?_ ?_ hblockerLt hblockerNe hb hcan ?_
              ?_ ?_ ?_ ?_ ?_ ?_
            · simpa using hactorEq
            · simpa using hactorLt'
            · simpa [targetWellFormed_with_phase] using htarget
            · exact nodupB_filter_ne pending pid hnodup
            · simpa using idsInRange_filter_ne g.players.length pending pid hrangeB
            · simpa [allLiving_with_phase] using allLiving_filter_ne g pending pid hall
            · intro x hx
              exact hneBlockAll x ((mem_filter_ne).1 hx).1
            · simpa [phase_update_livingAt] using hblockerLiving
            · simpa [phase_update_livingAt] using hactorLiving
        · cases hstep
    | challenge =>
      simp [step, hphase, hpSeat, hlSeat, hcmd, applyChallenge] at hstep
      split at hstep
      · cases hstep
      · split at hstep
        · cases hstep
          have hpidMem : pid ∈ pending := by
            rename_i _ hpend
            simpa [List.contains_iff_mem] using hpend
          have hpidNe : pid ≠ blocker := hneBlockAll pid hpidMem
          have hpidLt : pid < g.players.length := hrangeAll pid hpidMem
          refine phaseWellFormed_of_awaitProve
            { g with phase := .awaitProve blocker pid claimed .block action actor }
            blocker pid claimed .block action actor rfl ?_ hblockerLt hpidLt
            (Ne.symm hpidNe) ?_ ⟨hb, hcan, hblockerNe⟩ ?_
          · simpa using hactorEq
          · simpa [targetWellFormed_with_phase] using htarget
          · simpa [phase_update_livingAt] using hactorLiving
        · cases hstep
    | block r =>
      simp [step, hphase, hpSeat, hlSeat, applyBlock] at hstep
      cases hstep
    | prove i =>
      simp [step, hphase, hpSeat, hlSeat, applyProve] at hstep
      cases hstep
    | concede =>
      simp [step, hphase, hpSeat, hlSeat, applyConcede] at hstep
      cases hstep
    | reveal i =>
      simp [step, hphase, hpSeat, hlSeat, applyReveal] at hstep
      cases hstep
    | returnCards i j =>
      simp [step, hphase, hpSeat, hlSeat, applyReturnCards] at hstep
      cases hstep
    | income => simp [Command.toAction] at hcmd
    | foreignAid => simp [Command.toAction] at hcmd
    | coup t => simp [Command.toAction] at hcmd
    | tax => simp [Command.toAction] at hcmd
    | assassinate t => simp [Command.toAction] at hcmd
    | steal t => simp [Command.toAction] at hcmd
    | exchange => simp [Command.toAction] at hcmd
  | awaitLoseInfluence actor loser next =>
    obtain ⟨hactorEq, hactorLt', hloserLt, hc, hmatch, hactorLiving, hloserTwo⟩ :=
      extract_awaitLoseInfluence g actor loser next hphase hpw
    cases cmd with
    | reveal idx =>
      simp [step, hphase, hpSeat, hlSeat, hcmd, applyReveal] at hstep
      split at hstep
      · rename_i hloserEq
        cases hcard : pSeat.influences[idx]? with
        | none => simp [hpSeat, hcard] at hstep
        | some card =>
          simp [hpSeat, hcard] at hstep
          cases hstep
          have hpLoser : g.player? loser = some pSeat := by simpa [hloserEq] using hpSeat
          have htwo : pSeat.influences.length = 2 := by
            obtain ⟨p, hp, hlen⟩ := hloserTwo
            have : p = pSeat := Option.some.inj (hp.symm.trans hpLoser)
            simpa [this] using hlen
          have hidx : idx < pSeat.influences.length :=
            (List.getElem?_eq_some_iff.mp hcard).1
          let g1 := g.revealInfluence loser idx
          have hlen1 : g1.players.length = g.players.length := reveal_length g loser idx
          have hactor1 : g1.actor = g.actor := reveal_actor g loser idx
          have hphase1 : g1.phase = g.phase := reveal_phase g loser idx
          have hn1 : 0 < g1.players.length := by simpa [hlen1] using hn
          have hliveLoser : livingAt g1 loser = true :=
            reveal_two_stays_living g loser idx pSeat hpLoser htwo hidx
          have hex1 : ∃ j, livingAt g1 j = true := ⟨loser, hliveLoser⟩
          have hng1 : ∀ w, g1.phase ≠ .gameOver w := by
            intro w hp
            exact hng w (by simpa [hphase1] using hp)
          have hactorLt1 : g1.actor < g1.players.length := by
            simpa [hactor1, hlen1] using hactorLt
          have hinfl1 := reveal_influences_le g loser idx hinfl
          have hc1 := reveal_preserves_continuation g loser idx next hc
          have hmatch1 := continuationActorMatches_reveal g loser idx next hmatch
          have hg1 : g1 = g.revealInfluence pid idx := by simp [g1, hloserEq]
          have hrun :
              phaseWellFormed (runContinuation g1 next) = true :=
            runContinuation_phaseWellFormed g1 next hn1 hex1 hng1 hactorLt1 hinfl1 hc1
              (fun a ha => by
                have : a = g.actor := continuationActor_of_matches g next hmatch a ha
                simpa [hactor1] using this)
              (fun _ a ha => by
                have haEq : a = actor := by
                  have : a = g.actor := continuationActor_of_matches g next hmatch a ha
                  simpa [hactorEq] using this
                have hliveA : livingAt g a = true := by simpa [haEq] using hactorLiving
                exact reveal_livingAt_actor_after_two g loser idx a pSeat hpLoser htwo hidx hliveA)
          simpa [hg1] using hrun
      · cases hstep
    | challenge =>
      simp [step, hphase, hpSeat, hlSeat, applyChallenge] at hstep
      cases hstep
    | pass =>
      simp [step, hphase, hpSeat, hlSeat, applyPass] at hstep
      cases hstep
    | block r =>
      simp [step, hphase, hpSeat, hlSeat, applyBlock] at hstep
      cases hstep
    | prove i =>
      simp [step, hphase, hpSeat, hlSeat, applyProve] at hstep
      cases hstep
    | concede =>
      simp [step, hphase, hpSeat, hlSeat, applyConcede] at hstep
      cases hstep
    | returnCards i j =>
      simp [step, hphase, hpSeat, hlSeat, applyReturnCards] at hstep
      cases hstep
    | income => simp [Command.toAction] at hcmd
    | foreignAid => simp [Command.toAction] at hcmd
    | coup t => simp [Command.toAction] at hcmd
    | tax => simp [Command.toAction] at hcmd
    | assassinate t => simp [Command.toAction] at hcmd
    | steal t => simp [Command.toAction] at hcmd
    | exchange => simp [Command.toAction] at hcmd
  | awaitExchange actor drawn =>
    obtain ⟨hactorEq, hactorLt', hdrawn, hactorLiving⟩ :=
      extract_awaitExchange g actor drawn hphase hpw
    cases cmd with
    | returnCards i j =>
      simp [step, hphase, hpSeat, hlSeat, hcmd, applyReturnCards] at hstep
      split at hstep
      · rename_i hactorPid
        split at hstep
        · cases hstep
        · cases hc1 : (pSeat.influences ++ drawn)[i]? with
          | none => simp [hpSeat, hc1] at hstep
          | some c1 =>
            cases hc2 : (pSeat.influences ++ drawn)[j]? with
            | none => simp [hpSeat, hc1, hc2] at hstep
            | some c2 =>
              simp [hpSeat, hc1, hc2] at hstep
              split at hstep
              · cases hstep
                let keep :=
                  ((pSeat.influences ++ drawn).zipIdx.filter
                    (fun ik => ik.2 != i && ik.2 != j)).map (·.1)
                let g1 := g.setPlayer pid { pSeat with influences := keep }
                let g2 : Game := { g1 with deck := g1.deck ++ [c1, c2], phase := .awaitAction pid }
                have hkeep : keep.length = pSeat.influences.length := by
                  rename_i hlen
                  simpa [keep, List.length_map] using hlen
                have hlive1 : ∀ k, livingAt g1 k = livingAt g k :=
                  fun k => setPlayer_same_length_livingAt g pid pSeat
                    { pSeat with influences := keep } k hpSeat hkeep
                have hlen1 : g1.players.length = g.players.length := setPlayer_length' g pid _
                have hn2 : 0 < g2.players.length := by
                  simpa [g2, g1, hlen1] using hn
                have hex2 : ∃ k, livingAt g2 k = true := by
                  refine ⟨pid, ?_⟩
                  have hpid : livingAt g pid = true := by
                    simpa [livingAt, hpSeat] using hlSeat
                  have h1 : livingAt g1 pid = true := by
                    simpa [hlive1 pid] using hpid
                  have h2live : livingAt g2 pid = livingAt g1 pid := by
                    simp [g2, livingAt, Game.player?]
                  simpa [h2live] using h1
                have hng2 : ∀ w, g2.phase ≠ .gameOver w := by
                  intro w hp
                  simp [g2] at hp
                exact endTurn_of_active g2 hn2 hex2 hng2
              · cases hstep
      · cases hstep
    | challenge =>
      simp [step, hphase, hpSeat, hlSeat, applyChallenge] at hstep
      cases hstep
    | pass =>
      simp [step, hphase, hpSeat, hlSeat, applyPass] at hstep
      cases hstep
    | block r =>
      simp [step, hphase, hpSeat, hlSeat, applyBlock] at hstep
      cases hstep
    | prove i =>
      simp [step, hphase, hpSeat, hlSeat, applyProve] at hstep
      cases hstep
    | concede =>
      simp [step, hphase, hpSeat, hlSeat, applyConcede] at hstep
      cases hstep
    | reveal i =>
      simp [step, hphase, hpSeat, hlSeat, applyReveal] at hstep
      cases hstep
    | income => simp [Command.toAction] at hcmd
    | foreignAid => simp [Command.toAction] at hcmd
    | coup t => simp [Command.toAction] at hcmd
    | tax => simp [Command.toAction] at hcmd
    | assassinate t => simp [Command.toAction] at hcmd
    | steal t => simp [Command.toAction] at hcmd
    | exchange => simp [Command.toAction] at hcmd

end CoupResolution
