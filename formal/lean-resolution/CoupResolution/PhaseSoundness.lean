/-
Phase-transition soundness: every successful resolution step lands in a
well-formed phase.
-/

import CoupResolution.Lemmas

namespace CoupResolution

set_option maxHeartbeats 800000

/-! ### Well-formed extractors -/

theorem wf_phase (g : Game) (hwf : WellFormed g) : phaseWellFormed g = true := by
  simp [WellFormed, wellFormedB, Bool.and_eq_true, decide_eq_true_eq] at hwf
  exact hwf.2

theorem wf_livingCount (g : Game) (hwf : WellFormed g) : livingCountWellFormed g = true := by
  simp [WellFormed, wellFormedB, Bool.and_eq_true, decide_eq_true_eq] at hwf
  exact hwf.1.2

theorem wf_influences (g : Game) (hwf : WellFormed g) (p : Player)
    (hp : p ∈ g.players) : p.influences.length ≤ 2 := by
  simp [WellFormed, wellFormedB, Bool.and_eq_true, decide_eq_true_eq] at hwf
  exact hwf.1.1.1.2 p hp

theorem wf_bounds (g : Game) (hwf : WellFormed g) :
    2 ≤ g.players.length ∧ g.players.length ≤ 6 := by
  simp [WellFormed, wellFormedB, Bool.and_eq_true, decide_eq_true_eq] at hwf
  exact hwf.1.1.1.1.1

theorem wf_actor_lt (g : Game) (hwf : WellFormed g) : g.actor < g.players.length := by
  simp [WellFormed, wellFormedB, Bool.and_eq_true, decide_eq_true_eq] at hwf
  exact hwf.1.1.1.1.2

theorem player_mem {g : Game} {i : Nat} {p : Player}
    (hp : g.player? i = some p) : p ∈ g.players := by
  have hp' : g.players[i]? = some p := hp
  obtain ⟨hlt, hget⟩ := List.getElem?_eq_some_iff.mp hp'
  simpa [hget] using List.getElem_mem hlt

theorem wf_player_influences (g : Game) (hwf : WellFormed g) {i : Nat} {p : Player}
    (hp : g.player? i = some p) : p.influences.length ≤ 2 :=
  wf_influences g hwf p (player_mem hp)

theorem livingWinner_none_of_two {g : Game} (h : 2 ≤ g.livingIds.length) :
    g.livingWinner = none := by
  unfold Game.livingWinner
  cases hl : g.livingIds with
  | nil => simp [hl] at h
  | cons a as =>
    cases as with
    | nil => simp [hl] at h
    | cons b bs => rfl

theorem livingWinner_none_of_wf_nonterminal (g : Game) (hwf : WellFormed g)
    (hphase : ∀ w, g.phase ≠ .gameOver w) : g.livingWinner = none := by
  have hc := wf_livingCount g hwf
  cases hp : g.phase with
  | gameOver w => exact (hphase w hp).elim
  | awaitAction a =>
    simp [livingCountWellFormed, hp] at hc
    exact livingWinner_none_of_two hc
  | awaitActionChallenge a act c pending =>
    simp [livingCountWellFormed, hp] at hc
    exact livingWinner_none_of_two hc
  | awaitProve c ch r s a actor =>
    simp [livingCountWellFormed, hp] at hc
    exact livingWinner_none_of_two hc
  | awaitBlock a act pending =>
    simp [livingCountWellFormed, hp] at hc
    exact livingWinner_none_of_two hc
  | awaitBlockChallenge a act b c pending =>
    simp [livingCountWellFormed, hp] at hc
    exact livingWinner_none_of_two hc
  | awaitLoseInfluence a l n =>
    simp [livingCountWellFormed, hp] at hc
    exact livingWinner_none_of_two hc
  | awaitExchange a d =>
    simp [livingCountWellFormed, hp] at hc
    exact livingWinner_none_of_two hc

theorem step_ok_not_gameOver {g g' : Game} {pid : Nat} {cmd : Command}
    (h : step g pid cmd = .ok g') : ∀ w, g.phase ≠ .gameOver w := by
  intro w hp
  simp [step, hp] at h

theorem livingAt_true_lt {g : Game} {j : Nat} (h : livingAt g j = true) :
    j < g.players.length := by
  cases hp : g.player? j with
  | none => simp [livingAt, hp] at h
  | some p => exact player_some_lt hp

theorem livingWinner_with_phase' (g : Game) (phase : Phase) :
    ({ g with phase := phase }).livingWinner = g.livingWinner := by
  simp [Game.livingWinner, Game.livingIds, Game.player?]

theorem livingIds_with_phase (g : Game) (phase : Phase) :
    ({ g with phase := phase }).livingIds = g.livingIds := by
  simp [Game.livingIds, Game.player?]

theorem player_with_phase (g : Game) (phase : Phase) (i : Nat) :
    ({ g with phase := phase }).player? i = g.player? i := by
  simp [Game.player?]

theorem livingAt_with_phase (g : Game) (phase : Phase) (i : Nat) :
    livingAt ({ g with phase := phase }) i = livingAt g i := by
  simp [livingAt, player_with_phase]

/-! ### List checks used by phase well-formedness -/

theorem idsInRange_of_livingIds (g : Game) (ids : List Nat)
    (h : ∀ i ∈ ids, i ∈ g.livingIds) : idsInRange g.players.length ids = true := by
  simp [idsInRange, List.all_eq_true]
  intro i hi
  exact (mem_livingIds g i).1 (h i hi) |>.1

theorem allLiving_of_livingIds (g : Game) (ids : List Nat)
    (h : ∀ i ∈ ids, i ∈ g.livingIds) : allLiving g ids = true := by
  simp [allLiving, List.all_eq_true]
  intro i hi
  have hl := (mem_livingIds g i).1 (h i hi) |>.2
  cases hp : g.player? i with
  | none => simp [livingAt, hp] at hl
  | some p => simp [hp]; simpa [livingAt, hp] using hl

theorem otherLiving_phase_checks (g : Game) (actor : Nat) :
    nodupB (g.otherLiving actor) = true ∧
      idsInRange g.players.length (g.otherLiving actor) = true ∧
      allLiving g (g.otherLiving actor) = true ∧
      (g.otherLiving actor).all (· != actor) = true := by
  refine ⟨nodupB_of_nodup (otherLiving_nodup g actor), ?_, ?_, ?_⟩
  · exact idsInRange_of_livingIds g _ (fun i hi => (mem_otherLiving g actor i).1 hi |>.1)
  · exact allLiving_of_livingIds g _ (fun i hi => (mem_otherLiving g actor i).1 hi |>.1)
  · simp [List.all_eq_true, bne_iff_ne]
    intro i hi
    exact (mem_otherLiving g actor i).1 hi |>.2

theorem living_target_eligible (g : Game) (actor t : Nat)
    (ht : g.player? t = some p) (hl : p.living = true) :
    g.eligibleBlockers actor (.assassinate t) = [t] ∧
      g.eligibleBlockers actor (.steal t) = [t] := by
  simp [Game.eligibleBlockers, ht, hl]

/-! ### Payment preserves phase-local facts -/

theorem pay_phase (g : Game) (pid n : Nat) :
    (g.payToTreasury pid n).phase = g.phase := by
  unfold Game.payToTreasury
  cases hp : g.player? pid with
  | none => rfl
  | some p => simp [Game.setPlayer]

theorem pay_influences (g : Game) (pid n i : Nat) :
    (g.payToTreasury pid n).influenceCount i = g.influenceCount i := by
  by_cases h : pid = i
  · subst h
    cases hp : g.player? pid with
    | none =>
      have : g.payToTreasury pid n = g := by simp [Game.payToTreasury, hp]
      simp [this]
    | some p =>
      have hs := pay_player_self g pid n p hp
      simp [Game.influenceCount, hs, hp]
  · simp [Game.influenceCount, pay_player_ne g pid n i h]

/-! ### endTurn -/

theorem phaseWellFormed_gameOver (g : Game) (w : Nat)
    (hw : g.livingWinner = some w) :
    phaseWellFormed { g with phase := .gameOver w } = true := by
  simp [phaseWellFormed, livingWinner_with_phase', hw]

theorem endTurn_awaitAction_ok (g : Game)
    (hn : 0 < g.players.length)
    (hex : ∃ j, livingAt g j = true) :
    phaseWellFormed
      { g with
        actor := g.nextLivingActor g.actor
        turn := g.turn + 1
        phase := .awaitAction (g.nextLivingActor g.actor) } = true := by
  have hnext := nextLivingActor_living g g.actor hn hex
  have hlt := livingAt_true_lt hnext
  cases hpl : g.player? (g.nextLivingActor g.actor) with
  | none => simp [livingAt, hpl] at hnext
  | some p =>
    have hl : p.living = true := by simpa [livingAt, hpl] using hnext
    have hlook :
        ({ g with
            actor := g.nextLivingActor g.actor
            turn := g.turn + 1
            phase := .awaitAction (g.nextLivingActor g.actor) }).player?
          (g.nextLivingActor g.actor) = some p := hpl
    simp [phaseWellFormed, hlook, hl, hlt]

theorem endTurn_phaseWellFormed (g : Game)
    (hn : 0 < g.players.length)
    (hlive : g.livingWinner = none → ∃ j, livingAt g j = true)
    (hover : ∀ w, g.phase = .gameOver w → g.livingWinner = some w) :
    phaseWellFormed g.endTurn = true := by
  unfold Game.endTurn
  cases hw : g.livingWinner with
  | some w =>
    exact phaseWellFormed_gameOver g w hw
  | none =>
    cases hp : g.phase with
    | gameOver w =>
      have := hover w hp
      simp [hw] at this
    | awaitAction a =>
      exact endTurn_awaitAction_ok g hn (hlive hw)
    | awaitActionChallenge a act c pending =>
      exact endTurn_awaitAction_ok g hn (hlive hw)
    | awaitProve c ch r s a actor =>
      exact endTurn_awaitAction_ok g hn (hlive hw)
    | awaitBlock a act pending =>
      exact endTurn_awaitAction_ok g hn (hlive hw)
    | awaitBlockChallenge a act b c pending =>
      exact endTurn_awaitAction_ok g hn (hlive hw)
    | awaitLoseInfluence a l n =>
      exact endTurn_awaitAction_ok g hn (hlive hw)
    | awaitExchange a d =>
      exact endTurn_awaitAction_ok g hn (hlive hw)

/-! ### Active well-formed tables -/

theorem wf_active (g : Game) (hwf : WellFormed g) (hng : ∀ w, g.phase ≠ .gameOver w) :
    0 < g.players.length ∧
      g.livingWinner = none ∧
      (∃ j, livingAt g j = true) ∧
      (∀ w, g.phase = .gameOver w → g.livingWinner = some w) := by
  have hb := wf_bounds g hwf
  have hwin := livingWinner_none_of_wf_nonterminal g hwf hng
  have hc := wf_livingCount g hwf
  have hlen : 2 ≤ g.livingIds.length := by
    cases hp : g.phase with
    | gameOver w => exact (hng w hp).elim
    | awaitAction a => simpa [livingCountWellFormed, hp] using hc
    | awaitActionChallenge a act c pending => simpa [livingCountWellFormed, hp] using hc
    | awaitProve c ch r s a actor => simpa [livingCountWellFormed, hp] using hc
    | awaitBlock a act pending => simpa [livingCountWellFormed, hp] using hc
    | awaitBlockChallenge a act b c pending => simpa [livingCountWellFormed, hp] using hc
    | awaitLoseInfluence a l n => simpa [livingCountWellFormed, hp] using hc
    | awaitExchange a d => simpa [livingCountWellFormed, hp] using hc
  have hne : g.livingIds ≠ [] := by
    intro hnil
    simp [hnil] at hlen
  refine ⟨Nat.lt_of_lt_of_le (by decide : 0 < 2) hb.1, hwin, livingIds_exists_of_ne_nil g hne, ?_⟩
  intro w hp
  exact (hng w hp).elim

theorem targetError_none_ne (g : Game) (actor t : Nat)
    (h : targetError g actor t = none) : t ≠ actor := by
  unfold targetError at h
  by_cases he : t = actor
  · subst he
    simp at h
  · exact he

theorem targetError_none_player (g : Game) (actor t : Nat)
    (h : targetError g actor t = none) :
    ∃ p, g.player? t = some p ∧ p.living = true := by
  unfold targetError at h
  split at h
  · cases h
  · cases hp : g.player? t with
    | none => simp [hp] at h
    | some p =>
      by_cases hl : p.living = true
      · exact ⟨p, rfl, hl⟩
      · simp [hp, hl] at h

theorem targetWellFormed_of_targetError (g : Game) (actor : Nat) (action : Action)
    (h : match actionTarget action with
      | none => True
      | some t => targetError g actor t = none) :
    targetWellFormed g actor action = true := by
  cases ht : actionTarget action with
  | none => simp [targetWellFormed, ht]
  | some t =>
    have herr : targetError g actor t = none := by simpa [ht] using h
    obtain ⟨p, hp, hl⟩ := targetError_none_player g actor t herr
    have hne := targetError_none_ne g actor t herr
    have hlt := player_some_lt hp
    simp [targetWellFormed, ht, hp, hl, hlt, bne_iff_ne, hne]

theorem targetWellFormed_targeted (g : Game) (actor t : Nat) (action : Action)
    (ht : actionTarget action = some t)
    (hw : targetWellFormed g actor action = true) :
    t ≠ actor ∧ t < g.players.length ∧ livingAt g t = true := by
  simp [targetWellFormed, ht, Bool.and_eq_true, decide_eq_true_eq, bne_iff_ne] at hw
  refine ⟨hw.1.1, hw.1.2, ?_⟩
  cases hp : g.player? t with
  | none => simp [hp] at hw
  | some p =>
    simp [hp] at hw
    unfold livingAt
    simp [hp, hw.2]

theorem singleton_checks (g : Game) (t : Nat)
    (hlt : t < g.players.length) (hl : livingAt g t = true) :
    nodupB [t] = true ∧
      idsInRange g.players.length [t] = true ∧
      allLiving g [t] = true ∧
      [t].all (fun i => [t].contains i) = true := by
  have hliving : (match g.player? t with | some p => p.living | none => false) = true := by
    unfold livingAt at hl
    exact hl
  have herase : [t].eraseDups = [t] := by simp [List.eraseDups_cons]
  simp [nodupB, herase, idsInRange, allLiving, hlt]
  exact hliving

theorem eligible_targeted_eq (g : Game) (actor t : Nat)
    (hl : livingAt g t = true) :
    g.eligibleBlockers actor (.assassinate t) = [t] ∧
      g.eligibleBlockers actor (.steal t) = [t] := by
  cases hp : g.player? t with
  | none => simp [livingAt, hp] at hl
  | some p =>
    have : p.living = true := by simpa [livingAt, hp] using hl
    simp [Game.eligibleBlockers, hp, this]

theorem eligibleBlockers_checks (g : Game) (actor : Nat) (action : Action)
    (ht : targetWellFormed g actor action = true)
    (hb : isBlockable action = true) :
    nodupB (g.eligibleBlockers actor action) = true ∧
      idsInRange g.players.length (g.eligibleBlockers actor action) = true ∧
      allLiving g (g.eligibleBlockers actor action) = true ∧
      (g.eligibleBlockers actor action).all
        (fun i => (g.eligibleBlockers actor action).contains i) = true := by
  cases action with
  | foreignAid =>
    have hchecks := otherLiving_phase_checks g actor
    simp [Game.eligibleBlockers, isBlockable, legalBlockRoles] at hb
    refine ⟨hchecks.1, hchecks.2.1, hchecks.2.2.1, ?_⟩
    simp [List.all_eq_true, Game.eligibleBlockers]
  | assassinate t =>
    obtain ⟨_, hlt, hl⟩ := targetWellFormed_targeted g actor t (.assassinate t) rfl ht
    have hblock := (eligible_targeted_eq g actor t hl).1
    simpa [hblock] using singleton_checks g t hlt hl
  | steal t =>
    obtain ⟨_, hlt, hl⟩ := targetWellFormed_targeted g actor t (.steal t) rfl ht
    have hblock := (eligible_targeted_eq g actor t hl).2
    simpa [hblock] using singleton_checks g t hlt hl
  | income => simp [isBlockable, legalBlockRoles] at hb
  | coup t => simp [isBlockable, legalBlockRoles] at hb
  | tax => simp [isBlockable, legalBlockRoles] at hb
  | exchange => simp [isBlockable, legalBlockRoles] at hb

theorem nodup_all_eq_length_le_one {xs : List Nat} {a : Nat}
    (hn : xs.Nodup) (h : ∀ x ∈ xs, x = a) : xs.length ≤ 1 := by
  induction xs with
  | nil => simp
  | cons x xs ih =>
    have hx : x = a := h x (by simp)
    subst hx
    cases xs with
    | nil => simp
    | cons y ys =>
      have hy : y = x := h y (by simp)
      have hnin : x ∉ y :: ys := (List.nodup_cons.mp hn).1
      simp [hy] at hnin

theorem otherLiving_ne_nil_of_two (g : Game) (actor : Nat)
    (h2 : 2 ≤ g.livingIds.length) (ha : actor ∈ g.livingIds) :
    g.otherLiving actor ≠ [] := by
  intro hempty
  have hall : ∀ i ∈ g.livingIds, i = actor := by
    intro i hi
    have hnot := (List.filter_eq_nil_iff.mp hempty) i hi
    have hfalse : (i != actor) = false := by
      cases hne : i != actor with
      | false => rfl
      | true => exact (hnot hne).elim
    by_cases hie : i = actor
    · exact hie
    · have htrue : (i != actor) = true := (bne_iff_ne).2 hie
      simp [hfalse] at htrue
  have hle := nodup_all_eq_length_le_one (livingIds_nodup g) hall
  omega

/-! ### Coin updates preserve living seats -/

theorem addCoins_length (g : Game) (i n : Nat) :
    (g.addCoins i n).players.length = g.players.length := by
  unfold Game.addCoins
  cases hp : g.player? i with
  | none => rfl
  | some p => simp [Game.setPlayer, List.length_set]

theorem addCoins_player_ne (g : Game) (i n j : Nat) (hne : i ≠ j) :
    (g.addCoins i n).player? j = g.player? j := by
  unfold Game.addCoins Game.player?
  cases hp : g.players[i]? with
  | none => rfl
  | some p =>
    simp [Game.setPlayer]
    exact List.getElem?_set_ne hne

theorem addCoins_livingAt (g : Game) (i n j : Nat) :
    livingAt (g.addCoins i n) j = livingAt g j := by
  by_cases h : i = j
  · subst h
    cases hp : g.player? i with
    | none =>
      have : g.addCoins i n = g := by simp [Game.addCoins, hp]
      simp [this]
    | some p =>
      have hlt := player_some_lt hp
      have hs : (g.addCoins i n).player? i = some { p with coins := p.coins + n } := by
        have hp' : g.players[i]? = some p := hp
        unfold Game.addCoins Game.player? Game.setPlayer
        rw [hp']
        exact List.getElem?_set_self hlt
      simp [livingAt, hs, hp, Player.living]
  · simp [livingAt, addCoins_player_ne g i n j h]

theorem addCoins_livingIds (g : Game) (i n : Nat) :
    (g.addCoins i n).livingIds = g.livingIds := by
  simp [Game.livingIds, addCoins_length]
  apply List.filter_congr
  intro j _
  have h := addCoins_livingAt g i n j
  simp [livingAt, Game.player?] at h
  exact h

theorem addCoins_livingWinner (g : Game) (i n : Nat) :
    (g.addCoins i n).livingWinner = g.livingWinner := by
  simp [Game.livingWinner, addCoins_livingIds]

theorem addCoins_actor (g : Game) (i n : Nat) :
    (g.addCoins i n).actor = g.actor := by
  unfold Game.addCoins
  cases hp : g.player? i with
  | none => rfl
  | some p => simp [Game.setPlayer]

theorem addCoins_phase (g : Game) (i n : Nat) :
    (g.addCoins i n).phase = g.phase := by
  unfold Game.addCoins
  cases hp : g.player? i with
  | none => rfl
  | some p => simp [Game.setPlayer]

theorem takeTreasury_livingWinner (g : Game) (amount : Nat) :
    (g.takeTreasury amount).1.livingWinner = g.livingWinner := by
  simp [Game.takeTreasury, Game.livingWinner, Game.livingIds, Game.player?]

theorem takeTreasury_actor (g : Game) (amount : Nat) :
    (g.takeTreasury amount).1.actor = g.actor := by
  simp [Game.takeTreasury]

theorem takeTreasury_length (g : Game) (amount : Nat) :
    (g.takeTreasury amount).1.players.length = g.players.length := by
  simp [Game.takeTreasury]

theorem takeTreasury_livingAt (g : Game) (amount j : Nat) :
    livingAt (g.takeTreasury amount).1 j = livingAt g j := by
  simp [livingAt, Game.takeTreasury, Game.player?]

theorem takeTreasury_phase (g : Game) (amount : Nat) :
    (g.takeTreasury amount).1.phase = g.phase := by
  simp [Game.takeTreasury]

theorem pay_length_pos (g : Game) (pid n : Nat) (hn : 0 < g.players.length) :
    0 < (g.payToTreasury pid n).players.length := by
  simpa [pay_length] using hn

theorem pay_exists_living (g : Game) (pid n : Nat)
    (hex : ∃ j, livingAt g j = true) :
    ∃ j, livingAt (g.payToTreasury pid n) j = true := by
  obtain ⟨j, hj⟩ := hex
  exact ⟨j, by simpa [pay_livingAt] using hj⟩

theorem pay_phase_ne_over (g : Game) (pid n : Nat)
    (hng : ∀ w, g.phase ≠ .gameOver w) :
    ∀ w, (g.payToTreasury pid n).phase ≠ .gameOver w := by
  intro w hp
  exact hng w (by simpa [pay_phase] using hp)

theorem pay_targetWellFormed (g : Game) (pid n actor : Nat) (action : Action)
    (ht : targetWellFormed g actor action = true) :
    targetWellFormed (g.payToTreasury pid n) actor action = true := by
  cases hta : actionTarget action with
  | none => simp [targetWellFormed, hta]
  | some t =>
    simp [targetWellFormed, hta] at ht ⊢
    refine ⟨⟨ht.1.1, ?_⟩, ?_⟩
    · simpa [pay_length] using ht.1.2
    have hl : livingAt (g.payToTreasury pid n) t = livingAt g t := pay_livingAt g pid n t
    cases hp : g.player? t with
    | none => simp [hp] at ht
    | some p =>
      cases hp' : (g.payToTreasury pid n).player? t with
      | none =>
        have : livingAt g t = true := by
          simp [livingAt, hp]
          simpa [hp] using ht.2
        have : livingAt (g.payToTreasury pid n) t = false := by simp [livingAt, hp']
        simp [hl] at this
        -- living flag preserved, so the paid lookup cannot be missing
        have hsame : livingAt g t = true := by simpa [livingAt, hp] using ht.2
        simp [hsame] at hl
        simp [livingAt, hp'] at hl
      | some q =>
        have hlp : p.living = true := by simpa [hp] using ht.2
        have : q.living = p.living := by
          have := hl
          simp [livingAt, hp, hp'] at this
          exact this
        simp [this, hlp]

theorem pay_influences_le (g : Game) (pid n : Nat)
    (hinfl : ∀ i p, g.player? i = some p → p.influences.length ≤ 2) :
    ∀ i p, (g.payToTreasury pid n).player? i = some p → p.influences.length ≤ 2 := by
  intro i p hp
  by_cases h : pid = i
  · subst h
    cases hp0 : g.player? pid with
    | none =>
      have : g.payToTreasury pid n = g := by simp [Game.payToTreasury, hp0]
      simp [this] at hp
      exact hinfl pid p hp
    | some p0 =>
      have hs := pay_player_self g pid n p0 hp0
      have : p = { p0 with coins := p0.coins - min n p0.coins } := Option.some.inj (hp.symm.trans hs)
      subst this
      exact hinfl pid p0 hp0
  · have : (g.payToTreasury pid n).player? i = g.player? i := pay_player_ne g pid n i h
    exact hinfl i p (this ▸ hp)

/-! ### Seat updates that only change coins -/

theorem setPlayer_length' (g : Game) (i : Nat) (p : Player) :
    (g.setPlayer i p).players.length = g.players.length := by
  simp [Game.setPlayer, List.length_set]

theorem setPlayer_player_self' {g : Game} {i : Nat} {p : Player}
    (h : i < g.players.length) :
    (g.setPlayer i p).player? i = some p :=
  setPlayer_player_self h

theorem setPlayer_player_ne' (g : Game) (i j : Nat) (p : Player) (hne : i ≠ j) :
    (g.setPlayer i p).player? j = g.player? j := by
  simp [Game.setPlayer, Game.player?]
  exact List.getElem?_set_ne hne

theorem setPlayer_same_influences_livingAt
    (g : Game) (i : Nat) (p q : Player) (j : Nat)
    (hp : g.player? i = some p)
    (hq : q.influences = p.influences) :
    livingAt (g.setPlayer i q) j = livingAt g j := by
  by_cases h : i = j
  · subst h
    have hlt := player_some_lt hp
    have hs := setPlayer_player_self' (g := g) (i := i) (p := q) hlt
    simp [livingAt, hs, hp, Player.living, hq]
  · simp [livingAt, setPlayer_player_ne' g i j q h]

theorem setPlayer_same_influences_livingIds
    (g : Game) (i : Nat) (p q : Player)
    (hp : g.player? i = some p)
    (hq : q.influences = p.influences) :
    (g.setPlayer i q).livingIds = g.livingIds := by
  simp [Game.livingIds, setPlayer_length']
  apply List.filter_congr
  intro j _
  have h := setPlayer_same_influences_livingAt g i p q j hp hq
  simp [livingAt, Game.player?] at h
  exact h

/-! ### Reveal preserves table size and, from two living seats, leaves a living player -/

theorem reveal_length (g : Game) (i idx : Nat) :
    (g.revealInfluence i idx).players.length = g.players.length := by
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
      split <;> simp [Game.setPlayer, List.length_set, setPlayer_length']

theorem reveal_phase (g : Game) (i idx : Nat) :
    (g.revealInfluence i idx).phase = g.phase := by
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

/-! ### resolveAction lands in a well-formed phase -/

theorem incomeLike_endTurn (g : Game) (actor amount : Nat)
    (hn : 0 < g.players.length)
    (hwin : g.livingWinner = none)
    (hex : ∃ j, livingAt g j = true)
    (hng : ∀ w, g.phase ≠ .gameOver w) :
    let g1 := (g.takeTreasury amount).1
    let g2 := g1.addCoins actor (min amount g.treasury)
    phaseWellFormed g2.endTurn = true := by
  intro g1 g2
  have hn2 : 0 < g2.players.length := by
    simp [g2, g1, addCoins_length, takeTreasury_length, hn]
  have hwin2 : g2.livingWinner = none := by
    simp [g2, g1, addCoins_livingWinner, takeTreasury_livingWinner, hwin]
  have hex2 : ∃ j, livingAt g2 j = true := by
    obtain ⟨j, hj⟩ := hex
    refine ⟨j, ?_⟩
    simp [g2, g1, addCoins_livingAt, takeTreasury_livingAt, hj]
  have hng2 : ∀ w, g2.phase ≠ .gameOver w := by
    intro w hp
    have : g.phase = .gameOver w := by
      simpa [g2, g1, addCoins_phase, takeTreasury_phase] using hp
    exact hng w this
  refine endTurn_phaseWellFormed g2 hn2 ?_ ?_
  · intro _; exact hex2
  · intro w hp
    exact (hng2 w hp).elim

theorem reveal_livingAt_other (g : Game) (i idx j : Nat) (hne : i ≠ j)
    (hp : g.player? i = some p) (hc : p.influences[idx]? = some card) :
    livingAt (g.revealInfluence i idx) j = livingAt g j := by
  have hlt := player_some_lt hp
  let next : Player := { p with influences := p.influences.eraseIdx idx, revealed := p.revealed ++ [card] }
  have hs := setPlayer_player_self' (g := g) (i := i) (p := next) hlt
  have hother : (g.setPlayer i next).player? j = g.player? j :=
    setPlayer_player_ne' g i j next hne
  have hrev : g.revealInfluence i idx = (g.setPlayer i next).eliminateIfDead i := by
    simp [Game.revealInfluence, hp, hc, next]
  rw [hrev]
  unfold Game.eliminateIfDead
  rw [hs]
  by_cases hdead : (next.influences.isEmpty && next.coins != 0) = true
  · simp [hdead, livingAt, Game.player?, Game.setPlayer, List.getElem?_set_ne hne]
  · simp [hdead, livingAt, Game.player?, Game.setPlayer, List.getElem?_set_ne hne]

theorem loseInfluenceThenEnd_phaseWellFormed (g : Game) (pid : Nat)
    (hn : 0 < g.players.length)
    (hwin : g.livingWinner = none)
    (hex : ∃ j, livingAt g j = true)
    (h2 : 2 ≤ g.livingIds.length)
    (hng : ∀ w, g.phase ≠ .gameOver w)
    (hinf : ∀ p, g.player? pid = some p → p.influences.length ≤ 2)
    (hactorLt : g.actor < g.players.length)
    (hactorLiving : livingAt g g.actor = true) :
    phaseWellFormed (loseInfluenceThenEnd g pid) = true := by
  unfold loseInfluenceThenEnd
  rw [hwin]
  cases hp : g.player? pid with
  | none =>
    exact endTurn_phaseWellFormed g hn (fun _ => hex) (fun w hp => (hng w hp).elim)
  | some p =>
    by_cases h0 : p.influences.length == 0
    · simp [h0]
      exact endTurn_phaseWellFormed g hn (fun _ => hex) (fun w hp => (hng w hp).elim)
    · by_cases h1 : p.influences.length == 1
      · simp [h0, h1]
        cases hw : (g.revealInfluence pid 0).livingWinner with
        | some w =>
          simp [hw]
          exact phaseWellFormed_gameOver (g.revealInfluence pid 0) w hw
        | none =>
          simp [hw]
          let g1 := g.revealInfluence pid 0
          have hn1 : 0 < g1.players.length := by
            simpa [g1, reveal_length] using hn
          have hng1 : ∀ w, g1.phase ≠ .gameOver w := by
            intro w hp
            have : g.phase = .gameOver w := by
              simpa [g1, reveal_phase] using hp
            exact hng w this
          have hlen1 : p.influences.length = 1 := beq_iff_eq.mp h1
          have hex1 : ∃ j, livingAt g1 j = true := by
            obtain ⟨j, hj⟩ := hex
            by_cases hjp : j = pid
            · have hmem : pid ∈ g.livingIds := by
                have : livingAt g pid = true := by
                  have hne : ¬ p.influences = [] := by
                    intro hnil
                    simp [hnil] at hlen1
                  simp [livingAt, hp, Player.living, hne]
                exact (mem_livingIds g pid).2 ⟨player_some_lt hp, this⟩
              have hne := otherLiving_ne_nil_of_two g pid h2 hmem
              cases ho : g.otherLiving pid with
              | nil => exact (hne ho).elim
              | cons k ks =>
                refine ⟨k, ?_⟩
                have hk : k ∈ g.otherLiving pid := by simp [ho]
                have hkL : livingAt g k = true :=
                  (mem_livingIds g k).1 ((mem_otherLiving g pid k).1 hk).1 |>.2
                have hne' : pid ≠ k := Ne.symm ((mem_otherLiving g pid k).1 hk).2
                have hcard : ∃ card, p.influences[0]? = some card := by
                  cases hinfp : p.influences with
                  | nil => simp [hinfp] at hlen1
                  | cons c cs => exact ⟨c, rfl⟩
                obtain ⟨card, hcard⟩ := hcard
                have := reveal_livingAt_other g pid 0 k hne' hp hcard
                simpa [g1, this] using hkL
            · have hcard : ∃ card, p.influences[0]? = some card := by
                cases hinfp : p.influences with
                | nil => simp [hinfp] at hlen1
                | cons c cs => exact ⟨c, rfl⟩
              obtain ⟨card, hcard⟩ := hcard
              have := reveal_livingAt_other g pid 0 j (Ne.symm hjp) hp hcard
              exact ⟨j, by simpa [g1, this] using hj⟩
          refine endTurn_phaseWellFormed g1 hn1 ?_ ?_
          · intro _; exact hex1
          · intro w hp; exact (hng1 w hp).elim
      · have hlen0 : p.influences.length ≠ 0 := by
          intro h; simp [h] at h0
        have hlen1 : p.influences.length ≠ 1 := by
          intro h; simp [h] at h1
        have h2inf : p.influences.length = 2 := by
          have hle := hinf p hp
          omega
        have hlt := player_some_lt hp
        have hget : g.players[pid] = p := (List.getElem?_eq_some_iff.mp (show g.players[pid]? = some p from hp)).2
        simp [h0, h1]
        have hactorLive : livingAt g g.actor = true := hactorLiving
        cases ha : g.player? g.actor with
        | none => simp [livingAt, ha] at hactorLive
        | some ap =>
          have hap : ap.living = true := by simpa [livingAt, ha] using hactorLive
          have hgetA : g.players[g.actor] = ap :=
            (List.getElem?_eq_some_iff.mp (show g.players[g.actor]? = some ap from ha)).2
          simp [phaseWellFormed, continuationWellFormed, continuationActorMatches, hactorLt, hlt,
            Game.player?, hget, h2inf, hgetA, hap]

theorem resolveAction_phaseWellFormed (g : Game) (actor : Nat) (action : Action)
    (hn : 0 < g.players.length)
    (hwin : g.livingWinner = none)
    (hex : ∃ j, livingAt g j = true)
    (h2 : 2 ≤ g.livingIds.length)
    (hng : ∀ w, g.phase ≠ .gameOver w)
    (hactor : actor = g.actor)
    (hactorLt : g.actor < g.players.length)
    (hactorLiving : livingAt g actor = true)
    (htarget : targetWellFormed g actor action = true)
    (hinfl : ∀ i p, g.player? i = some p → p.influences.length ≤ 2) :
    phaseWellFormed (resolveAction g actor action) = true := by
  unfold resolveAction
  simp [hwin]
  cases action with
  | income =>
    simpa [Game.takeTreasury] using
      incomeLike_endTurn g actor (treasuryTake .income) hn hwin hex hng
  | foreignAid =>
    simpa [Game.takeTreasury] using
      incomeLike_endTurn g actor (treasuryTake .foreignAid) hn hwin hex hng
  | tax =>
    simpa [Game.takeTreasury] using
      incomeLike_endTurn g actor (treasuryTake .tax) hn hwin hex hng
  | coup t =>
    obtain ⟨_, _, hl⟩ := targetWellFormed_targeted g actor t (.coup t) rfl htarget
    cases hp : g.player? t with
    | none => simp [livingAt, hp] at hl
    | some p =>
      have hpl : p.living = true := by
        unfold livingAt at hl; simpa [hp] using hl
      simp [hp, hpl]
      have hactorLive : livingAt g g.actor = true := by
        simpa [hactor] using hactorLiving
      exact loseInfluenceThenEnd_phaseWellFormed g t hn hwin hex h2 hng
        (fun p hp => hinfl t p hp) hactorLt hactorLive
  | assassinate t =>
    obtain ⟨_, _, hl⟩ := targetWellFormed_targeted g actor t (.assassinate t) rfl htarget
    cases hp : g.player? t with
    | none => simp [livingAt, hp] at hl
    | some p =>
      have hpl : p.living = true := by
        unfold livingAt at hl; simpa [hp] using hl
      simp [hp, hpl]
      have hactorLive : livingAt g g.actor = true := by
        simpa [hactor] using hactorLiving
      exact loseInfluenceThenEnd_phaseWellFormed g t hn hwin hex h2 hng
        (fun p hp => hinfl t p hp) hactorLt hactorLive
  | steal t =>
    obtain ⟨hne, _, hl⟩ := targetWellFormed_targeted g actor t (.steal t) rfl htarget
    cases ha : g.player? actor with
    | none => simp [livingAt, ha] at hactorLiving
    | some thief =>
      cases ht : g.player? t with
      | none => simp [livingAt, ht] at hl
      | some target =>
        have htl : target.living = true := by
          unfold livingAt at hl; simpa [ht] using hl
        simp [ha, ht, htl]
        let amount := min 2 target.coins
        let g1 := g.setPlayer t { target with coins := target.coins - amount }
        have hlive1 : ∀ j, livingAt g1 j = livingAt g j :=
          fun j => setPlayer_same_influences_livingAt g t target
            { target with coins := target.coins - amount } j ht rfl
        have hlen1 : g1.players.length = g.players.length := setPlayer_length' g t _
        have hwin1 : g1.livingWinner = none := by
          have hids := setPlayer_same_influences_livingIds g t target
            { target with coins := target.coins - amount } ht rfl
          have : g1.livingWinner = g.livingWinner := by
            simp [Game.livingWinner, g1, hids]
          simp [this, hwin]
        have hne' : t ≠ actor := hne
        have hs : g1.player? actor = some thief := by
          have := setPlayer_player_ne' g t actor
            { target with coins := target.coins - amount } hne'
          simpa [g1, ha] using this
        change phaseWellFormed
          (match g1.player? actor with
            | some thief' =>
              (g1.setPlayer actor
                { thief' with coins := thief'.coins + amount }).endTurn
            | none => g1.endTurn) = true
        simp [hs]
        let g2 := g1.setPlayer actor { thief with coins := thief.coins + amount }
        -- `thief` is the pre-steal actor; after the target update the actor seat is unchanged
        -- only when actor ≠ t, which target well-formedness guarantees.
        have hlive2 : ∀ j, livingAt g2 j = livingAt g1 j := by
          intro j
          -- actor seat still holds `thief` with the same influences
          have hthief : g1.player? actor = some thief := hs
          exact setPlayer_same_influences_livingAt g1 actor thief
            { thief with coins := thief.coins + amount } j hthief rfl
        have hn2 : 0 < g2.players.length := by
          have : g2.players.length = g.players.length := by
            simp [g2, setPlayer_length', hlen1]
          simpa [this] using hn
        have hex2 : ∃ j, livingAt g2 j = true := by
          obtain ⟨j, hj⟩ := hex
          refine ⟨j, ?_⟩
          have := hlive2 j
          have := hlive1 j
          simp [hlive2 j, hlive1 j, hj]
        have hng2 : ∀ w, g2.phase ≠ .gameOver w := by
          intro w hp
          have : g2.phase = g.phase := by simp [g2, g1, Game.setPlayer]
          exact hng w (this ▸ hp)
        exact endTurn_phaseWellFormed g2 hn2 (fun _ => hex2)
          (fun w hp => (hng2 w hp).elim)
  | exchange =>
    by_cases hdeck : g.deck.length < 2
    · simp [hdeck]
      exact endTurn_phaseWellFormed g hn (fun _ => hex) (fun w hp => (hng w hp).elim)
    · have hlen : (g.deck.take 2).length = 2 := by
        have : 2 ≤ g.deck.length := Nat.le_of_not_gt hdeck
        simp [List.length_take, this]
      have hlt : actor < g.players.length := by
        simpa [hactor] using hactorLt
      cases hp : g.player? actor with
      | none => simp [livingAt, hp] at hactorLiving
      | some p =>
        have hpl : p.living = true := by
          unfold livingAt at hactorLiving; simpa [hp] using hactorLiving
        have hget : g.players[actor] = p := (List.getElem?_eq_some_iff.mp hp).2
        subst hactor
        have hget' : g.players[g.actor] = p := hget
        simp [hdeck, phaseWellFormed, hactorLt, hlen, Game.player?, hget', hpl]

theorem openBlockOrResolve_phaseWellFormed (g : Game) (actor : Nat) (action : Action)
    (hn : 0 < g.players.length)
    (hwin : g.livingWinner = none)
    (hex : ∃ j, livingAt g j = true)
    (h2 : 2 ≤ g.livingIds.length)
    (hng : ∀ w, g.phase ≠ .gameOver w)
    (hactor : actor = g.actor)
    (hactorLt : g.actor < g.players.length)
    (hactorLiving : livingAt g actor = true)
    (htarget : targetWellFormed g actor action = true)
    (hinfl : ∀ i p, g.player? i = some p → p.influences.length ≤ 2) :
    phaseWellFormed (openBlockOrResolve g actor action) = true := by
  unfold openBlockOrResolve
  rw [hwin]
  simp
  by_cases hb : isBlockable action = true
  · simp [hb]
    by_cases hempty : g.eligibleBlockers actor action = []
    · simp [hempty]
      exact resolveAction_phaseWellFormed g actor action hn hwin hex h2 hng hactor hactorLt
        hactorLiving htarget hinfl
    · have hchecks := eligibleBlockers_checks g actor action htarget hb
      subst hactor
      have htw :
          targetWellFormed
            { g with phase := .awaitBlock g.actor action (g.eligibleBlockers g.actor action) }
            g.actor action = true := htarget
      have hall : allLiving
            { g with phase := .awaitBlock g.actor action (g.eligibleBlockers g.actor action) }
            (g.eligibleBlockers g.actor action) = true := hchecks.2.2.1
      simp [hempty, phaseWellFormed, hactorLt, hb, htw, hall, hchecks.1, hchecks.2.1,
        hchecks.2.2.2]
      constructor
      · intro x hx
        -- eligible blockers depend on seats and living flags, not on the phase
        simpa [Game.eligibleBlockers, Game.otherLiving, Game.livingIds, Game.player?] using hx
      · cases hp : g.player? g.actor with
        | none => simp [livingAt, hp] at hactorLiving
        | some p =>
          have hliving : p.living = true := by
            unfold livingAt at hactorLiving; simpa [hp] using hactorLiving
          have hlook :
              ({ g with phase := .awaitBlock g.actor action (g.eligibleBlockers g.actor action) }).player?
                g.actor = some p := hp
          simp [hlook, hliving]
  · have hbf : isBlockable action = false := by
      cases h : isBlockable action <;> simp_all
    simp [hbf]
    exact resolveAction_phaseWellFormed g actor action hn hwin hex h2 hng hactor hactorLt
      hactorLiving htarget hinfl

theorem otherLiving_checks_for_challenge (g : Game) (actor : Nat) :
    nodupB (g.otherLiving actor) = true ∧
      idsInRange g.players.length (g.otherLiving actor) = true ∧
      allLiving g (g.otherLiving actor) = true ∧
      (g.otherLiving actor).all (· != actor) = true :=
  otherLiving_phase_checks g actor

theorem openChallengeOrContinue_phaseWellFormed (g : Game) (actor : Nat) (action : Action)
    (hn : 0 < g.players.length)
    (hwin : g.livingWinner = none)
    (hex : ∃ j, livingAt g j = true)
    (h2 : 2 ≤ g.livingIds.length)
    (hng : ∀ w, g.phase ≠ .gameOver w)
    (hactor : actor = g.actor)
    (hactorLt : g.actor < g.players.length)
    (hactorLiving : livingAt g actor = true)
    (hactorMem : actor ∈ g.livingIds)
    (htarget : targetWellFormed g actor action = true)
    (hinfl : ∀ i p, g.player? i = some p → p.influences.length ≤ 2) :
    phaseWellFormed (openChallengeOrContinue g actor action) = true := by
  unfold openChallengeOrContinue
  cases hclaim : claimedRoleForAction action with
  | none =>
    exact openBlockOrResolve_phaseWellFormed g actor action hn hwin hex h2 hng hactor hactorLt
      hactorLiving htarget hinfl
  | some claimed =>
    have hpend : g.otherLiving actor ≠ [] := otherLiving_ne_nil_of_two g actor h2 hactorMem
    have hempty : (g.otherLiving actor).isEmpty = false := by
      cases h : g.otherLiving actor with
      | nil => exact (hpend h).elim
      | cons x xs => simp
    simp [hclaim, hempty]
    have hchecks := otherLiving_phase_checks g actor
    have hch : isChallengeable action = true := by
      simp [isChallengeable, hclaim]
    subst hactor
    have htw :
        targetWellFormed
          { g with phase := .awaitActionChallenge g.actor action claimed (g.otherLiving g.actor) }
          g.actor action = true := htarget
    have hall : allLiving
          { g with phase := .awaitActionChallenge g.actor action claimed (g.otherLiving g.actor) }
          (g.otherLiving g.actor) = true := hchecks.2.2.1
    simp [phaseWellFormed, hactorLt, hch, hclaim, hchecks.1, hchecks.2.1, htw, hall]
    constructor
    · intro x hx
      have := (List.all_eq_true.mp hchecks.2.2.2) x hx
      exact (bne_iff_ne).1 this
    · cases hp : g.player? g.actor with
      | none => simp [livingAt, hp] at hactorLiving
      | some p =>
        have hliving : p.living = true := by
          unfold livingAt at hactorLiving; simpa [hp] using hactorLiving
        have hlook :
            ({ g with
                phase := .awaitActionChallenge g.actor action claimed (g.otherLiving g.actor) }).player?
              g.actor = some p := hp
        simp [hlook, hliving]

theorem wf_living_two (g : Game) (hwf : WellFormed g)
    (hng : ∀ w, g.phase ≠ .gameOver w) : 2 ≤ g.livingIds.length := by
  have hc := wf_livingCount g hwf
  cases hp : g.phase with
  | gameOver w => exact (hng w hp).elim
  | awaitAction a => simpa [livingCountWellFormed, hp] using hc
  | awaitActionChallenge a act c pending => simpa [livingCountWellFormed, hp] using hc
  | awaitProve c ch r s a actor => simpa [livingCountWellFormed, hp] using hc
  | awaitBlock a act pending => simpa [livingCountWellFormed, hp] using hc
  | awaitBlockChallenge a act b c pending => simpa [livingCountWellFormed, hp] using hc
  | awaitLoseInfluence a l n => simpa [livingCountWellFormed, hp] using hc
  | awaitExchange a d => simpa [livingCountWellFormed, hp] using hc

theorem phaseWellFormed_awaitAction_actor (g : Game) (actor : Nat)
    (hphase : g.phase = .awaitAction actor)
    (hpw : phaseWellFormed g = true) :
    actor = g.actor ∧ actor < g.players.length ∧ livingAt g actor = true := by
  simp [phaseWellFormed, hphase, Bool.and_eq_true, decide_eq_true_eq, beq_iff_eq] at hpw
  refine ⟨hpw.1.1, hpw.1.2, ?_⟩
  cases hp : g.player? actor with
  | none => simp [hp] at hpw
  | some p =>
    simp [hp] at hpw
    have : actor = g.actor := hpw.1.1
    unfold livingAt
    simp [← this, hp, hpw.2]

end CoupResolution
