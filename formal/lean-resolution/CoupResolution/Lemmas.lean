/-
Helper lemmas for coin updates, card swaps, living-player search, and
command rejection outside the matching resolution window.
-/

import CoupResolution.Step

namespace CoupResolution

theorem player_some_lt {g : Game} {i : Nat} {p : Player}
    (h : g.player? i = some p) : i < g.players.length :=
  (List.getElem?_eq_some_iff.mp h).1

theorem setPlayer_length (g : Game) (i : Nat) (p : Player) :
    (g.setPlayer i p).players.length = g.players.length := by
  simp [Game.setPlayer, List.length_set]

theorem setPlayer_player_self {g : Game} {i : Nat} {p : Player}
    (h : i < g.players.length) :
    (g.setPlayer i p).player? i = some p := by
  simp [Game.setPlayer, Game.player?, List.getElem?_set_self h]

theorem coinsOf_eq_player {g : Game} {i : Nat} {p : Player}
    (h : g.player? i = some p) : g.coinsOf i = p.coins := by
  simp [Game.coinsOf, h]

theorem influenceCount_eq_player {g : Game} {i : Nat} {p : Player}
    (h : g.player? i = some p) : g.influenceCount i = p.influences.length := by
  simp [Game.influenceCount, h]

theorem coinsOf_addCoins {g : Game} {i : Nat} {n : Nat} {p : Player}
    (hp : g.player? i = some p) :
    (g.addCoins i n).coinsOf i = p.coins + n := by
  have hp' : g.players[i]? = some p := hp
  have hi := (List.getElem?_eq_some_iff.mp hp').1
  simp [Game.addCoins, Game.player?, hp', Game.coinsOf, Game.setPlayer,
    List.getElem?_set_self hi]

theorem coinsOf_payToTreasury {g : Game} {i : Nat} {n : Nat} {p : Player}
    (hp : g.player? i = some p) (hle : n ≤ p.coins) :
    (g.payToTreasury i n).coinsOf i = p.coins - n := by
  have hp' : g.players[i]? = some p := hp
  have hi := (List.getElem?_eq_some_iff.mp hp').1
  simp [Game.payToTreasury, Game.player?, hp', Nat.min_eq_left hle, Game.coinsOf,
    Game.setPlayer, List.getElem?_set_self hi]

theorem treasury_payToTreasury {g : Game} {i : Nat} {n : Nat} {p : Player}
    (hp : g.player? i = some p) (hle : n ≤ p.coins) :
    (g.payToTreasury i n).treasury = g.treasury + n := by
  have hp' : g.players[i]? = some p := hp
  simp [Game.payToTreasury, Game.player?, hp', Nat.min_eq_left hle]

theorem coinsOf_refundAssassinate {g : Game} {actor : Nat} {t : Nat} {p : Player}
    (hp : g.player? actor = some p)
    (hflag : refundAssassinateOnFailedActionClaim = true) :
    (refundAssassinate g actor (.assassinate t)).coinsOf actor =
      p.coins + assassinateCost := by
  have hp' : g.players[actor]? = some p := hp
  have hi := (List.getElem?_eq_some_iff.mp hp').1
  simp [refundAssassinate, hflag, Game.addCoins, Game.player?, hp', Game.coinsOf,
    Game.setPlayer, List.getElem?_set_self hi]

theorem swapProvedCard_eq {influences : List Role} {idx : Nat} {deck : List Role}
    (h : idx < influences.length) :
    swapProvedCard influences idx deck =
      some (influences.eraseIdx idx ++ [(deck ++ [influences[idx]]).head!],
            (deck ++ [influences[idx]]).tail) := by
  unfold swapProvedCard
  simp [List.getElem?_eq_getElem h]
  cases hcourt : deck ++ [influences[idx]] with
  | nil =>
    have hlen := congrArg List.length hcourt
    simp [List.length_append] at hlen
  | cons drawn rest =>
    simp [List.head!, List.tail]

theorem swapProvedCard_length {influences : List Role} {idx : Nat} {deck : List Role}
    (h : idx < influences.length) :
    (influences.eraseIdx idx ++ [(deck ++ [influences[idx]]).head!]).length =
      influences.length := by
  have hlen : (influences.eraseIdx idx).length = influences.length - 1 :=
    List.length_eraseIdx_of_lt h
  have hpos : 1 ≤ influences.length := Nat.succ_le_of_lt (Nat.zero_lt_of_lt h)
  simp [List.length_append, hlen]
  omega

theorem holds_iff_exists_index (p : Player) (r : Role) :
    p.holds r = true ↔ ∃ idx : Nat, p.influences[idx]? = some r := by
  constructor
  · intro h
    have hmem : r ∈ p.influences := (List.contains_iff_mem).1 h
    exact List.mem_iff_getElem?.1 hmem
  · intro hidx
    rcases hidx with ⟨idx, hidx⟩
    have hmem : r ∈ p.influences := List.mem_iff_getElem?.2 ⟨idx, hidx⟩
    exact (List.contains_iff_mem).2 hmem

theorem isChallengeable_false_claimed_none (a : Action)
    (h : isChallengeable a = false) : claimedRoleForAction a = none := by
  cases a <;> simp [isChallengeable, claimedRoleForAction] at h ⊢

theorem isBlockable_false_of_unblockable_family (a : Action)
    (h : a = .income ∨ a = .tax ∨ a = .exchange ∨ ∃ t, a = .coup t) :
    isBlockable a = false := by
  rcases h with h | h | h | ⟨t, h⟩ <;> simp [h, isBlockable, legalBlockRoles]

theorem challenge_rejected_outside_windows (g : Game) (pid : Nat)
    (h1 : g.phase.isActionChallenge = false)
    (h2 : g.phase.isBlockChallenge = false) :
    stepRejected g pid .challenge = true := by
  unfold stepRejected step
  cases hphase : g.phase with
  | gameOver w => simp
  | awaitAction a =>
    simp [hphase, Command.toAction]
    cases hp : g.player? pid with
    | none => simp
    | some p =>
      simp [applyChallenge, hphase]
      by_cases hl : p.living <;> simp [hl]
  | awaitActionChallenge a act c pending =>
    simp [Phase.isActionChallenge, hphase] at h1
  | awaitProve c ch r s a actor =>
    simp [hphase, Command.toAction]
    cases hp : g.player? pid with
    | none => simp
    | some p =>
      simp [applyChallenge, hphase]
      by_cases hl : p.living <;> simp [hl]
  | awaitBlock a act pending =>
    simp [hphase, Command.toAction]
    cases hp : g.player? pid with
    | none => simp
    | some p =>
      simp [applyChallenge, hphase]
      by_cases hl : p.living <;> simp [hl]
  | awaitBlockChallenge a act b c pending =>
    simp [Phase.isBlockChallenge, hphase] at h2
  | awaitLoseInfluence a l n =>
    simp [hphase, Command.toAction]
    cases hp : g.player? pid with
    | none => simp
    | some p =>
      simp [applyChallenge, hphase]
      by_cases hl : p.living <;> simp [hl]
  | awaitExchange a d =>
    simp [hphase, Command.toAction]
    cases hp : g.player? pid with
    | none => simp
    | some p =>
      simp [applyChallenge, hphase]
      by_cases hl : p.living <;> simp [hl]

theorem block_rejected_outside_block_window (g : Game) (pid : Nat) (role : Role)
    (h : g.phase.isBlockWindow = false) :
    stepRejected g pid (.block role) = true := by
  unfold stepRejected step
  cases hphase : g.phase with
  | gameOver w => simp
  | awaitAction a =>
    simp [hphase, Command.toAction]
    cases hp : g.player? pid with
    | none => simp
    | some p =>
      simp [applyBlock, hphase]
      by_cases hl : p.living <;> simp [hl]
  | awaitActionChallenge a act c pending =>
    simp [hphase, Command.toAction]
    cases hp : g.player? pid with
    | none => simp
    | some p =>
      simp [applyBlock, hphase]
      by_cases hl : p.living <;> simp [hl]
  | awaitProve c ch r s a actor =>
    simp [hphase, Command.toAction]
    cases hp : g.player? pid with
    | none => simp
    | some p =>
      simp [applyBlock, hphase]
      by_cases hl : p.living <;> simp [hl]
  | awaitBlock a act pending =>
    simp [Phase.isBlockWindow, hphase] at h
  | awaitBlockChallenge a act b c pending =>
    simp [hphase, Command.toAction]
    cases hp : g.player? pid with
    | none => simp
    | some p =>
      simp [applyBlock, hphase]
      by_cases hl : p.living <;> simp [hl]
  | awaitLoseInfluence a l n =>
    simp [hphase, Command.toAction]
    cases hp : g.player? pid with
    | none => simp
    | some p =>
      simp [applyBlock, hphase]
      by_cases hl : p.living <;> simp [hl]
  | awaitExchange a d =>
    simp [hphase, Command.toAction]
    cases hp : g.player? pid with
    | none => simp
    | some p =>
      simp [applyBlock, hphase]
      by_cases hl : p.living <;> simp [hl]

theorem endTurn_phase_not_windows (g : Game) :
    (g.endTurn).phase.isActionChallenge = false ∧
      (g.endTurn).phase.isBlockChallenge = false ∧
      (g.endTurn).phase.isBlockWindow = false := by
  unfold Game.endTurn
  cases hw : g.livingWinner with
  | some w => simp [Phase.isActionChallenge, Phase.isBlockChallenge, Phase.isBlockWindow]
  | none =>
    cases hp : g.phase <;>
      simp [hp, Phase.isActionChallenge, Phase.isBlockChallenge, Phase.isBlockWindow]

theorem loseInfluenceThenEnd_phase_not_windows (g : Game) (pid : Nat) :
    (loseInfluenceThenEnd g pid).phase.isActionChallenge = false ∧
      (loseInfluenceThenEnd g pid).phase.isBlockChallenge = false ∧
      (loseInfluenceThenEnd g pid).phase.isBlockWindow = false := by
  unfold loseInfluenceThenEnd
  cases hw : g.livingWinner with
  | some w => simp [Phase.isActionChallenge, Phase.isBlockChallenge, Phase.isBlockWindow]
  | none =>
    cases hp : g.player? pid with
    | none => exact endTurn_phase_not_windows g
    | some p =>
      by_cases h0 : p.influences.length == 0
      · simp [h0]; exact endTurn_phase_not_windows g
      · by_cases h1 : p.influences.length == 1
        · simp [h0, h1]
          cases hr : (g.revealInfluence pid 0).livingWinner with
          | some w => simp [Phase.isActionChallenge, Phase.isBlockChallenge, Phase.isBlockWindow]
          | none => exact endTurn_phase_not_windows _
        · simp [h0, h1, Phase.isActionChallenge, Phase.isBlockChallenge, Phase.isBlockWindow]

theorem resolveAction_phase_not_windows (g : Game) (actor : Nat) (action : Action) :
    (resolveAction g actor action).phase.isActionChallenge = false ∧
      (resolveAction g actor action).phase.isBlockChallenge = false ∧
      (resolveAction g actor action).phase.isBlockWindow = false := by
  unfold resolveAction
  cases hw : g.livingWinner with
  | some w => simp [Phase.isActionChallenge, Phase.isBlockChallenge, Phase.isBlockWindow]
  | none =>
    cases action with
    | income =>
      simp [Game.takeTreasury]
      exact endTurn_phase_not_windows _
    | foreignAid =>
      simp [Game.takeTreasury]
      exact endTurn_phase_not_windows _
    | tax =>
      simp [Game.takeTreasury]
      exact endTurn_phase_not_windows _
    | coup t =>
      cases hp : g.player? t with
      | none => simp [hp]; exact endTurn_phase_not_windows g
      | some p =>
        by_cases hl : p.living
        · simp [hp, hl]; exact loseInfluenceThenEnd_phase_not_windows g t
        · simp [hp, hl]; exact endTurn_phase_not_windows g
    | assassinate t =>
      cases hp : g.player? t with
      | none => simp [hp]; exact endTurn_phase_not_windows g
      | some p =>
        by_cases hl : p.living
        · simp [hp, hl]; exact loseInfluenceThenEnd_phase_not_windows g t
        · simp [hp, hl]; exact endTurn_phase_not_windows g
    | steal t =>
      cases ha : g.player? actor with
      | none =>
        cases ht : g.player? t <;> simp [ha, ht] <;> exact endTurn_phase_not_windows g
      | some thief =>
        cases ht : g.player? t with
        | none => simp [ha, ht]; exact endTurn_phase_not_windows g
        | some target =>
          by_cases hl : target.living
          · simp [ha, ht, hl]
            cases hs : (g.setPlayer t { target with coins := target.coins - min 2 target.coins }).player? actor with
            | none => simp [hs]; exact endTurn_phase_not_windows _
            | some thief' => simp [hs]; exact endTurn_phase_not_windows _
          · simp [ha, ht, hl]; exact endTurn_phase_not_windows g
    | exchange =>
      by_cases hdeck : g.deck.length < 2
      · simp [hdeck]; exact endTurn_phase_not_windows g
      · simp [hdeck, Phase.isActionChallenge, Phase.isBlockChallenge, Phase.isBlockWindow]

theorem openBlockOrResolve_not_action_challenge (g : Game) (actor : Nat) (action : Action) :
    (openBlockOrResolve g actor action).phase.isActionChallenge = false := by
  unfold openBlockOrResolve
  cases hw : g.livingWinner with
  | some w => simp [Phase.isActionChallenge]
  | none =>
    simp
    split
    · exact (resolveAction_phase_not_windows g actor action).1
    · split
      · exact (resolveAction_phase_not_windows g actor action).1
      · simp [Phase.isActionChallenge]

theorem openBlockOrResolve_unblockable_not_block (g : Game) (actor : Nat) (action : Action)
    (hb : isBlockable action = false) :
    (openBlockOrResolve g actor action).phase.isBlockWindow = false := by
  unfold openBlockOrResolve
  cases hw : g.livingWinner with
  | some w => simp [Phase.isBlockWindow]
  | none =>
    simp [hb]
    exact (resolveAction_phase_not_windows g actor action).2.2

theorem openChallengeOrContinue_unchallengeable (g : Game) (actor : Nat) (action : Action)
    (h : claimedRoleForAction action = none) :
    openChallengeOrContinue g actor action = openBlockOrResolve g actor action := by
  simp [openChallengeOrContinue, h]

/-- Living flag of a seat, false when the seat is missing. -/
def livingAt (g : Game) (j : Nat) : Bool :=
  match g.player? j with
  | some p => p.living
  | none => false

theorem pay_player_self (g : Game) (pid n : Nat) (p : Player)
    (hp : g.player? pid = some p) :
    (g.payToTreasury pid n).player? pid =
      some { p with coins := p.coins - min n p.coins } := by
  have hp' : g.players[pid]? = some p := hp
  have hlt := player_some_lt hp
  unfold Game.payToTreasury Game.player? Game.setPlayer
  rw [hp']
  exact List.getElem?_set_self hlt

theorem pay_player_ne (g : Game) (pid n i : Nat) (hne : pid ≠ i) :
    (g.payToTreasury pid n).player? i = g.player? i := by
  unfold Game.payToTreasury Game.player?
  cases hp : g.players[pid]? with
  | none => rfl
  | some p =>
    simp [Game.setPlayer]
    exact List.getElem?_set_ne hne

theorem pay_length (g : Game) (pid n : Nat) :
    (g.payToTreasury pid n).players.length = g.players.length := by
  unfold Game.payToTreasury
  cases hp : g.player? pid with
  | none => rfl
  | some p => simp [Game.setPlayer, List.length_set]

theorem pay_livingAt (g : Game) (pid n i : Nat) :
    livingAt (g.payToTreasury pid n) i = livingAt g i := by
  by_cases h : pid = i
  · subst h
    cases hp : g.player? pid with
    | none =>
      have hpay : g.payToTreasury pid n = g := by simp [Game.payToTreasury, hp]
      simp [livingAt, hpay]
    | some p =>
      have hs := pay_player_self g pid n p hp
      simp [livingAt, hs, hp, Player.living]
  · simp [livingAt, pay_player_ne g pid n i h]

theorem pay_livingIds (g : Game) (pid n : Nat) :
    (g.payToTreasury pid n).livingIds = g.livingIds := by
  simp [Game.livingIds, pay_length]
  apply List.filter_congr
  intro i _
  have h := pay_livingAt g pid n i
  simp [livingAt, Game.player?] at h
  exact h

theorem pay_otherLiving (g : Game) (pid n : Nat) :
    (g.payToTreasury pid n).otherLiving pid = g.otherLiving pid := by
  simp [Game.otherLiving, pay_livingIds]

theorem pay_livingWinner (g : Game) (pid n : Nat) :
    (g.payToTreasury pid n).livingWinner = g.livingWinner := by
  simp [Game.livingWinner, pay_livingIds]

theorem pay_actor (g : Game) (pid n : Nat) :
    (g.payToTreasury pid n).actor = g.actor := by
  unfold Game.payToTreasury
  cases hp : g.player? pid with
  | none => rfl
  | some p => simp [Game.setPlayer]

theorem mem_livingIds (g : Game) (i : Nat) :
    i ∈ g.livingIds ↔ i < g.players.length ∧ livingAt g i = true := by
  constructor
  · intro h
    have h' := List.mem_filter.mp h
    refine ⟨List.mem_range.mp h'.1, ?_⟩
    unfold livingAt Game.player?
    exact h'.2
  · intro h
    apply List.mem_filter.mpr
    refine ⟨List.mem_range.mpr h.1, ?_⟩
    unfold livingAt Game.player? at h
    exact h.2

theorem livingIds_nodup (g : Game) : g.livingIds.Nodup :=
  List.Nodup.sublist List.filter_sublist List.nodup_range

theorem eraseDups_eq_self_of_nodup {xs : List Nat} (h : xs.Nodup) :
    xs.eraseDups = xs := by
  induction xs with
  | nil => rfl
  | cons a as ih =>
    have h' := List.nodup_cons.mp h
    rw [List.eraseDups_cons]
    have hfilter : (as.filter fun b => (!b == a)) = as := by
      apply List.filter_eq_self.mpr
      intro b hb
      have hne : b ≠ a := fun eq => h'.1 (eq ▸ hb)
      simp [hne]
    rw [hfilter, ih h'.2]

theorem nodupB_of_nodup {xs : List Nat} (h : xs.Nodup) : nodupB xs = true := by
  simp [nodupB, eraseDups_eq_self_of_nodup h]

theorem otherLiving_nodup (g : Game) (actor : Nat) : (g.otherLiving actor).Nodup :=
  List.Nodup.sublist List.filter_sublist (livingIds_nodup g)

theorem mem_otherLiving (g : Game) (actor i : Nat) :
    i ∈ g.otherLiving actor ↔ i ∈ g.livingIds ∧ i ≠ actor := by
  simp [Game.otherLiving, List.mem_filter, bne_iff_ne]

theorem livingIds_exists_of_ne_nil (g : Game) (h : g.livingIds ≠ []) :
    ∃ j, livingAt g j = true := by
  cases hl : g.livingIds with
  | nil => exact (h hl).elim
  | cons j js =>
    refine ⟨j, ?_⟩
    have : j ∈ g.livingIds := by simp [hl]
    exact (mem_livingIds g j).1 this |>.2

theorem mem_next_candidates (n fromSeat j : Nat) (hn : 0 < n) (hj : j < n) :
    j ∈ (List.range n).map (fun s => (fromSeat + 1 + s) % n) := by
  let start := (fromSeat + 1) % n
  let s := (j + n - start) % n
  have hs : s < n := Nat.mod_lt _ hn
  have hstart : start < n := Nat.mod_lt _ hn
  refine List.mem_map.mpr ⟨s, List.mem_range.mpr hs, ?_⟩
  have hmod : (fromSeat + 1 + s) % n = (start + s) % n := by
    simp [start, Nat.add_mod]
  rw [hmod]
  by_cases hjs : start ≤ j
  · have hdiff : j + n - start = (j - start) + n := by omega
    have hs' : s = j - start := by
      simp [s, hdiff, Nat.mod_eq_of_lt (show j - start < n by omega)]
    rw [hs']
    have : start + (j - start) = j := Nat.add_sub_of_le hjs
    simp [this, Nat.mod_eq_of_lt hj]
  · have hs' : s = j + n - start := by
      have : j + n - start < n := by omega
      simp [s, Nat.mod_eq_of_lt this]
    rw [hs']
    have hsum : start + (j + n - start) = j + n := by omega
    rw [hsum]
    simp [Nat.mod_eq_of_lt hj]

theorem nextLivingActor_living (g : Game) (fromSeat : Nat)
    (hn : 0 < g.players.length)
    (hex : ∃ j, livingAt g j = true) :
    livingAt g (g.nextLivingActor fromSeat) = true := by
  obtain ⟨j0, hj0⟩ := hex
  have hj0lt : j0 < g.players.length := by
    cases hp : g.player? j0 with
    | none => simp [livingAt, hp] at hj0
    | some p => exact player_some_lt hp
  have hmem := mem_next_candidates g.players.length fromSeat j0 hn hj0lt
  obtain ⟨s0, hs0mem, hs0eq⟩ := List.mem_map.mp hmem
  unfold Game.nextLivingActor
  have hn0 : ¬ g.players.length = 0 := Nat.ne_of_gt hn
  simp [hn0]
  cases hfind :
      List.find?
        ((fun j =>
            match g.player? j with
            | some p => p.living
            | none => false) ∘
          fun s => (fromSeat + 1 + s) % g.players.length)
        (List.range g.players.length) with
  | none =>
    have hnone := (List.find?_eq_none.mp hfind) s0 hs0mem
    have hj0' :
        ((fun j =>
            match g.player? j with
            | some p => p.living
            | none => false) ∘
          fun s => (fromSeat + 1 + s) % g.players.length) s0 = true := by
      simpa [hs0eq, livingAt] using hj0
    exact (hnone hj0').elim
  | some s =>
    have hpred := (List.find?_eq_some_iff_getElem.mp hfind).1
    simpa [livingAt] using hpred

end CoupResolution
