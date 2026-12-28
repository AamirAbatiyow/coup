/-
Machine-checked resolution theorems for Coup.
Every theorem is checked by the Lean kernel.
-/

import CoupResolution.Lemmas
import CoupResolution.Fixture
import CoupResolution.PhaseSoundness
import CoupResolution.ResponseSoundness

namespace CoupResolution

set_option maxHeartbeats 800000

/-! ### Successful-declare inversion -/

theorem step_income_ok (g g' : Game) (pid : Nat)
    (h : step g pid .income = .ok g') :
    g' = resolveAction g pid .income := by
  cases hphase : g.phase with
  | gameOver w =>
    simp [step, hphase] at h
  | awaitAction actor =>
    simp [step, hphase, Command.toAction, applyAction] at h
    cases hp : g.player? pid with
    | none => simp [hp] at h
    | some p =>
      simp [hp] at h
      split at h
      · split at h
        · split at h
          · cases h
          · simp [actionTarget, applyActionPaid, actionCost] at h
            exact h.symm
        · cases h
      · cases h
  | awaitActionChallenge a act c pending =>
    simp [step, hphase, Command.toAction, applyAction] at h
    cases hp : g.player? pid <;> simp [hp] at h
    split at h <;> cases h
  | awaitProve c ch r s a actor =>
    simp [step, hphase, Command.toAction, applyAction] at h
    cases hp : g.player? pid <;> simp [hp] at h
    split at h <;> cases h
  | awaitBlock a act pending =>
    simp [step, hphase, Command.toAction, applyAction] at h
    cases hp : g.player? pid <;> simp [hp] at h
    split at h <;> cases h
  | awaitBlockChallenge a act b c pending =>
    simp [step, hphase, Command.toAction, applyAction] at h
    cases hp : g.player? pid <;> simp [hp] at h
    split at h <;> cases h
  | awaitLoseInfluence a l n =>
    simp [step, hphase, Command.toAction, applyAction] at h
    cases hp : g.player? pid <;> simp [hp] at h
    split at h <;> cases h
  | awaitExchange a d =>
    simp [step, hphase, Command.toAction, applyAction] at h
    cases hp : g.player? pid <;> simp [hp] at h
    split at h <;> cases h

theorem step_foreignAid_ok (g g' : Game) (pid : Nat)
    (h : step g pid .foreignAid = .ok g') :
    g' = openBlockOrResolve g pid .foreignAid := by
  cases hphase : g.phase with
  | gameOver w =>
    simp [step, hphase] at h
  | awaitAction actor =>
    simp [step, hphase, Command.toAction, applyAction] at h
    cases hp : g.player? pid with
    | none => simp [hp] at h
    | some p =>
      simp [hp] at h
      split at h
      · split at h
        · split at h
          · cases h
          · simp [actionTarget, applyActionPaid, actionCost] at h
            exact h.symm
        · cases h
      · cases h
  | awaitActionChallenge a act c pending =>
    simp [step, hphase, Command.toAction, applyAction] at h
    cases hp : g.player? pid <;> simp [hp] at h
    split at h <;> cases h
  | awaitProve c ch r s a actor =>
    simp [step, hphase, Command.toAction, applyAction] at h
    cases hp : g.player? pid <;> simp [hp] at h
    split at h <;> cases h
  | awaitBlock a act pending =>
    simp [step, hphase, Command.toAction, applyAction] at h
    cases hp : g.player? pid <;> simp [hp] at h
    split at h <;> cases h
  | awaitBlockChallenge a act b c pending =>
    simp [step, hphase, Command.toAction, applyAction] at h
    cases hp : g.player? pid <;> simp [hp] at h
    split at h <;> cases h
  | awaitLoseInfluence a l n =>
    simp [step, hphase, Command.toAction, applyAction] at h
    cases hp : g.player? pid <;> simp [hp] at h
    split at h <;> cases h
  | awaitExchange a d =>
    simp [step, hphase, Command.toAction, applyAction] at h
    cases hp : g.player? pid <;> simp [hp] at h
    split at h <;> cases h

theorem step_tax_ok (g g' : Game) (pid : Nat)
    (h : step g pid .tax = .ok g') :
    g' = openChallengeOrContinue g pid .tax := by
  cases hphase : g.phase with
  | gameOver w =>
    simp [step, hphase] at h
  | awaitAction actor =>
    simp [step, hphase, Command.toAction, applyAction] at h
    cases hp : g.player? pid with
    | none => simp [hp] at h
    | some p =>
      simp [hp] at h
      split at h
      · split at h
        · split at h
          · cases h
          · simp [actionTarget, applyActionPaid, actionCost] at h
            exact h.symm
        · cases h
      · cases h
  | awaitActionChallenge a act c pending =>
    simp [step, hphase, Command.toAction, applyAction] at h
    cases hp : g.player? pid <;> simp [hp] at h
    split at h <;> cases h
  | awaitProve c ch r s a actor =>
    simp [step, hphase, Command.toAction, applyAction] at h
    cases hp : g.player? pid <;> simp [hp] at h
    split at h <;> cases h
  | awaitBlock a act pending =>
    simp [step, hphase, Command.toAction, applyAction] at h
    cases hp : g.player? pid <;> simp [hp] at h
    split at h <;> cases h
  | awaitBlockChallenge a act b c pending =>
    simp [step, hphase, Command.toAction, applyAction] at h
    cases hp : g.player? pid <;> simp [hp] at h
    split at h <;> cases h
  | awaitLoseInfluence a l n =>
    simp [step, hphase, Command.toAction, applyAction] at h
    cases hp : g.player? pid <;> simp [hp] at h
    split at h <;> cases h
  | awaitExchange a d =>
    simp [step, hphase, Command.toAction, applyAction] at h
    cases hp : g.player? pid <;> simp [hp] at h
    split at h <;> cases h

theorem step_exchange_ok (g g' : Game) (pid : Nat)
    (h : step g pid .exchange = .ok g') :
    g' = openChallengeOrContinue g pid .exchange := by
  cases hphase : g.phase with
  | gameOver w =>
    simp [step, hphase] at h
  | awaitAction actor =>
    simp [step, hphase, Command.toAction, applyAction] at h
    cases hp : g.player? pid with
    | none => simp [hp] at h
    | some p =>
      simp [hp] at h
      split at h
      · split at h
        · split at h
          · cases h
          · simp [actionTarget, applyActionPaid, actionCost] at h
            exact h.symm
        · cases h
      · cases h
  | awaitActionChallenge a act c pending =>
    simp [step, hphase, Command.toAction, applyAction] at h
    cases hp : g.player? pid <;> simp [hp] at h
    split at h <;> cases h
  | awaitProve c ch r s a actor =>
    simp [step, hphase, Command.toAction, applyAction] at h
    cases hp : g.player? pid <;> simp [hp] at h
    split at h <;> cases h
  | awaitBlock a act pending =>
    simp [step, hphase, Command.toAction, applyAction] at h
    cases hp : g.player? pid <;> simp [hp] at h
    split at h <;> cases h
  | awaitBlockChallenge a act b c pending =>
    simp [step, hphase, Command.toAction, applyAction] at h
    cases hp : g.player? pid <;> simp [hp] at h
    split at h <;> cases h
  | awaitLoseInfluence a l n =>
    simp [step, hphase, Command.toAction, applyAction] at h
    cases hp : g.player? pid <;> simp [hp] at h
    split at h <;> cases h
  | awaitExchange a d =>
    simp [step, hphase, Command.toAction, applyAction] at h
    cases hp : g.player? pid <;> simp [hp] at h
    split at h <;> cases h

theorem step_coup_ok (g g' : Game) (pid t : Nat)
    (h : step g pid (.coup t) = .ok g') :
    ∃ p, g.player? pid = some p ∧ coupCost ≤ p.coins ∧
      g' = resolveAction (g.payToTreasury pid coupCost) pid (.coup t) := by
  cases hphase : g.phase with
  | gameOver w =>
    simp [step, hphase] at h
  | awaitAction actor =>
    simp [step, hphase, Command.toAction, applyAction] at h
    cases hp : g.player? pid with
    | none => simp [hp] at h
    | some p =>
      simp [hp] at h
      split at h
      · split at h
        · split at h
          · cases h
          · simp [actionTarget] at h
            split at h
            · cases h
            · simp [applyActionPaid, actionCost] at h
              split at h
              · cases h
              · rename_i hcoins
                have hle : coupCost ≤ p.coins := Nat.not_lt.mp hcoins
                cases h
                refine ⟨p, ?_, hle, ?_⟩
                · simp [hp]
                · simp [coupCost]
        · cases h
      · cases h
  | awaitActionChallenge a act c pending =>
    simp [step, hphase, Command.toAction, applyAction] at h
    cases hp : g.player? pid <;> simp [hp] at h
    split at h <;> cases h
  | awaitProve c ch r s a actor =>
    simp [step, hphase, Command.toAction, applyAction] at h
    cases hp : g.player? pid <;> simp [hp] at h
    split at h <;> cases h
  | awaitBlock a act pending =>
    simp [step, hphase, Command.toAction, applyAction] at h
    cases hp : g.player? pid <;> simp [hp] at h
    split at h <;> cases h
  | awaitBlockChallenge a act b c pending =>
    simp [step, hphase, Command.toAction, applyAction] at h
    cases hp : g.player? pid <;> simp [hp] at h
    split at h <;> cases h
  | awaitLoseInfluence a l n =>
    simp [step, hphase, Command.toAction, applyAction] at h
    cases hp : g.player? pid <;> simp [hp] at h
    split at h <;> cases h
  | awaitExchange a d =>
    simp [step, hphase, Command.toAction, applyAction] at h
    cases hp : g.player? pid <;> simp [hp] at h
    split at h <;> cases h

theorem openChallengeOrContinue_not_block_of_challengeable
    (g : Game) (actor : Nat) (action : Action)
    (hc : isChallengeable action = true) :
    (openChallengeOrContinue g actor action).phase.isBlockWindow = false ∨
      (g.otherLiving actor) = [] := by
  have hclaim : claimedRoleForAction action ≠ none := by
    cases h : claimedRoleForAction action with
    | none => simp [isChallengeable, h] at hc
    | some r => simp
  cases hcr : claimedRoleForAction action with
  | none => exact (hclaim hcr).elim
  | some claimed =>
    simp [openChallengeOrContinue, hcr]
    split
    · exact Or.inr (by simp [List.isEmpty_iff] at *; assumption)
    · exact Or.inl (by simp [Phase.isBlockWindow])

theorem openChallengeOrContinue_tax_not_block (g : Game) (actor : Nat) :
    (openChallengeOrContinue g actor .tax).phase.isBlockWindow = false := by
  simp [openChallengeOrContinue, claimedRoleForAction]
  split
  · exact openBlockOrResolve_unblockable_not_block g actor .tax (by simp [isBlockable, legalBlockRoles])
  · simp [Phase.isBlockWindow]

theorem openChallengeOrContinue_exchange_not_block (g : Game) (actor : Nat) :
    (openChallengeOrContinue g actor .exchange).phase.isBlockWindow = false := by
  simp [openChallengeOrContinue, claimedRoleForAction]
  split
  · exact openBlockOrResolve_unblockable_not_block g actor .exchange (by simp [isBlockable, legalBlockRoles])
  · simp [Phase.isBlockWindow]

/-! ### Named theorems -/

/--
Income, Foreign Aid, and Coup claim no character, never open an action-challenge
window, and reject every subsequent `challenge` command.
-/
theorem unchallengeable_cannot_be_challenged
    (g g' : Game) (pid : Nat) (cmd : Command) (a : Action)
    (_hwf : WellFormed g)
    (hcmd : cmd.toAction = some a)
    (hunc : isUnchallengeable a = true)
    (hstep : step g pid cmd = .ok g') :
    claimedRoleForAction a = none ∧
      isChallengeable a = false ∧
      g'.phase.isActionChallenge = false ∧
      (∀ q : Nat, stepRejected g' q .challenge = true) := by
  have hnone : claimedRoleForAction a = none :=
    isChallengeable_false_claimed_none a (by simp [isUnchallengeable] at hunc; exact hunc)
  have hch : isChallengeable a = false := by
    simp [isUnchallengeable] at hunc; exact hunc
  have hphase : g'.phase.isActionChallenge = false := by
    cases cmd with
    | income =>
      simp [Command.toAction] at hcmd
      cases hcmd
      have := step_income_ok g g' pid (by simpa using hstep)
      subst this
      exact (resolveAction_phase_not_windows g pid .income).1
    | foreignAid =>
      simp [Command.toAction] at hcmd
      cases hcmd
      have := step_foreignAid_ok g g' pid (by simpa using hstep)
      subst this
      exact openBlockOrResolve_not_action_challenge g pid .foreignAid
    | coup t =>
      simp [Command.toAction] at hcmd
      cases hcmd
      obtain ⟨p, hp, hcoins, hg'⟩ := step_coup_ok g g' pid t (by simpa using hstep)
      subst hg'
      exact (resolveAction_phase_not_windows (g.payToTreasury pid coupCost) pid (.coup t)).1
    | tax =>
      cases hcmd
      simp [isUnchallengeable, isChallengeable, claimedRoleForAction] at hunc
    | assassinate t =>
      cases hcmd
      simp [isUnchallengeable, isChallengeable, claimedRoleForAction] at hunc
    | steal t =>
      cases hcmd
      simp [isUnchallengeable, isChallengeable, claimedRoleForAction] at hunc
    | exchange =>
      cases hcmd
      simp [isUnchallengeable, isChallengeable, claimedRoleForAction] at hunc
    | challenge => simp [Command.toAction] at hcmd
    | pass => simp [Command.toAction] at hcmd
    | block r => simp [Command.toAction] at hcmd
    | prove i => simp [Command.toAction] at hcmd
    | concede => simp [Command.toAction] at hcmd
    | reveal i => simp [Command.toAction] at hcmd
    | returnCards i j => simp [Command.toAction] at hcmd
  refine ⟨hnone, hch, hphase, ?_⟩
  intro q
  refine challenge_rejected_outside_windows g' q hphase ?_
  cases cmd with
  | income =>
    have := step_income_ok g g' pid (by simpa [hcmd] using hstep)
    subst this
    exact (resolveAction_phase_not_windows g pid .income).2.1
  | foreignAid =>
    have := step_foreignAid_ok g g' pid (by simpa [hcmd] using hstep)
    subst this
    unfold openBlockOrResolve
    cases hw : g.livingWinner with
    | some w => simp [Phase.isBlockChallenge]
    | none =>
      simp [isBlockable, legalBlockRoles]
      split
      · exact (resolveAction_phase_not_windows g pid .foreignAid).2.1
      · simp [Phase.isBlockChallenge]
  | coup t =>
    obtain ⟨p, hp, hcoins, hg'⟩ := step_coup_ok g g' pid t (by simpa [hcmd] using hstep)
    subst hg'
    exact (resolveAction_phase_not_windows (g.payToTreasury pid coupCost) pid (.coup t)).2.1
  | tax =>
    cases hcmd
    simp [isUnchallengeable, isChallengeable, claimedRoleForAction] at hunc
  | assassinate t =>
    cases hcmd
    simp [isUnchallengeable, isChallengeable, claimedRoleForAction] at hunc
  | steal t =>
    cases hcmd
    simp [isUnchallengeable, isChallengeable, claimedRoleForAction] at hunc
  | exchange =>
    cases hcmd
    simp [isUnchallengeable, isChallengeable, claimedRoleForAction] at hunc
  | challenge => simp [Command.toAction] at hcmd
  | pass => simp [Command.toAction] at hcmd
  | block r => simp [Command.toAction] at hcmd
  | prove i => simp [Command.toAction] at hcmd
  | concede => simp [Command.toAction] at hcmd
  | reveal i => simp [Command.toAction] at hcmd
  | returnCards i j => simp [Command.toAction] at hcmd

/--
Income, Coup, Tax, and Exchange have no blocking roles. Declaring them never
opens a block window, and every `block` command is rejected in the resulting state.
-/
theorem unblockable_cannot_be_blocked
    (g g' : Game) (pid : Nat) (cmd : Command) (a : Action)
    (_hwf : WellFormed g)
    (hcmd : cmd.toAction = some a)
    (hunb : isUnblockable a = true)
    (hstep : step g pid cmd = .ok g') :
    legalBlockRoles a = [] ∧
      isBlockable a = false ∧
      g'.phase.isBlockWindow = false ∧
      (∀ q : Nat, ∀ r : Role, stepRejected g' q (.block r) = true) := by
  have hroles : legalBlockRoles a = [] := by
    cases a <;> simp [isUnblockable, isBlockable, legalBlockRoles] at hunb ⊢
  have hnb : isBlockable a = false := by
    simp [isUnblockable] at hunb; exact hunb
  have hphase : g'.phase.isBlockWindow = false := by
    cases cmd with
    | income =>
      have := step_income_ok g g' pid (by simpa [hcmd] using hstep)
      subst this
      exact (resolveAction_phase_not_windows g pid .income).2.2
    | coup t =>
      obtain ⟨p, hp, hcoins, hg'⟩ := step_coup_ok g g' pid t (by simpa [hcmd] using hstep)
      subst hg'
      exact (resolveAction_phase_not_windows (g.payToTreasury pid coupCost) pid (.coup t)).2.2
    | tax =>
      have := step_tax_ok g g' pid (by simpa [hcmd] using hstep)
      subst this
      exact openChallengeOrContinue_tax_not_block g pid
    | exchange =>
      have := step_exchange_ok g g' pid (by simpa [hcmd] using hstep)
      subst this
      exact openChallengeOrContinue_exchange_not_block g pid
    | foreignAid =>
      cases hcmd
      simp [isUnblockable, isBlockable, legalBlockRoles] at hunb
    | assassinate t =>
      cases hcmd
      simp [isUnblockable, isBlockable, legalBlockRoles] at hunb
    | steal t =>
      cases hcmd
      simp [isUnblockable, isBlockable, legalBlockRoles] at hunb
    | challenge => simp [Command.toAction] at hcmd
    | pass => simp [Command.toAction] at hcmd
    | block r => simp [Command.toAction] at hcmd
    | prove i => simp [Command.toAction] at hcmd
    | concede => simp [Command.toAction] at hcmd
    | reveal i => simp [Command.toAction] at hcmd
    | returnCards i j => simp [Command.toAction] at hcmd
  refine ⟨hroles, hnb, hphase, ?_⟩
  intro q r
  exact block_rejected_outside_block_window g' q r hphase

/-- A player with 10 or more coins may not declare a non-Coup action. -/
theorem must_coup_at_ten
    (g : Game) (pid : Nat) (cmd : Command) (p : Player)
    (hphase : g.phase = .awaitAction pid)
    (hp : g.player? pid = some p)
    (hl : p.living = true)
    (hcoins : mustCoupCoins ≤ p.coins)
    (hnc : ∀ t, cmd ≠ .coup t)
    (hact : cmd.toAction ≠ none) :
    stepRejected g pid cmd = true := by
  cases cmd with
  | coup t => exact (hnc t rfl).elim
  | income =>
    unfold stepRejected step
    simp [hphase, hp, hl, Command.toAction, applyAction, isCoupAction, hcoins]
  | foreignAid =>
    unfold stepRejected step
    simp [hphase, hp, hl, Command.toAction, applyAction, isCoupAction, hcoins]
  | tax =>
    unfold stepRejected step
    simp [hphase, hp, hl, Command.toAction, applyAction, isCoupAction, hcoins]
  | assassinate t =>
    unfold stepRejected step
    simp [hphase, hp, hl, Command.toAction, applyAction, isCoupAction, hcoins]
  | steal t =>
    unfold stepRejected step
    simp [hphase, hp, hl, Command.toAction, applyAction, isCoupAction, hcoins]
  | exchange =>
    unfold stepRejected step
    simp [hphase, hp, hl, Command.toAction, applyAction, isCoupAction, hcoins]
  | challenge => simp [Command.toAction] at hact
  | pass => simp [Command.toAction] at hact
  | block r => simp [Command.toAction] at hact
  | prove i => simp [Command.toAction] at hact
  | concede => simp [Command.toAction] at hact
  | reveal i => simp [Command.toAction] at hact
  | returnCards i j => simp [Command.toAction] at hact

theorem proveClaim_length (g : Game) (claimant idx : Nat) (p : Player)
    (hp : g.player? claimant = some p)
    (hidx : idx < p.influences.length) :
    ∃ g', g.proveClaim claimant idx = some g' ∧
      g'.influenceCount claimant = p.influences.length := by
  have hswap := swapProvedCard_eq (influences := p.influences) (idx := idx) (deck := g.deck) hidx
  have hlen := swapProvedCard_length (influences := p.influences) (idx := idx) (deck := g.deck) hidx
  have hi := player_some_lt hp
  refine ⟨{ g.setPlayer claimant { p with influences := p.influences.eraseIdx idx ++ [(g.deck ++ [p.influences[idx]]).head!] } with
            deck := (g.deck ++ [p.influences[idx]]).tail }, ?_, ?_⟩
  · simp [Game.proveClaim, hp, hswap]
  · simp [Game.influenceCount, Game.setPlayer, Game.player?, List.getElem?_set_self hi, hlen]

theorem concede_action_ok (g g' : Game) (pid : Nat)
    (claimant challenger : Nat) (claimed : Role) (action : Action) (actor : Nat)
    (hphase : g.phase = .awaitProve claimant challenger claimed .action action actor)
    (h : step g pid .concede = .ok g') :
    pid = claimant ∧
      g' = loseInfluence (refundAssassinate g actor action) claimant .endTurn := by
  simp [step, hphase, Command.toAction, applyConcede] at h
  cases hp : g.player? pid with
  | none => simp [hp] at h
  | some p =>
    simp [hp] at h
    split at h
    · split at h
      · cases h
        rename_i hclaim
        exact ⟨hclaim.symm, rfl⟩
      · cases h
    · cases h

theorem prove_requires_matching_card
    (g : Game) (pid idx : Nat)
    (claimant challenger : Nat) (claimed : Role) (source : ChallengeSource)
    (action : Action) (actor : Nat) (p : Player)
    (hphase : g.phase = .awaitProve claimant challenger claimed source action actor)
    (hp : g.player? pid = some p)
    (hl : p.living = true)
    (hcard : p.influences[idx]? ≠ some claimed) :
    stepRejected g pid (.prove idx) = true := by
  unfold stepRejected step
  simp [hphase, hp, hl, Command.toAction, applyProve]
  by_cases hc : claimant = pid
  · simp [hc]
    cases hget : p.influences[idx]? with
    | none => simp
    | some card =>
      by_cases heq : card = claimed
      · exact (hcard (by simp [hget, heq])).elim
      · simp [heq]
  · simp [hc]

theorem reveal_one_card_count (g : Game) (pid : Nat) (p : Player)
    (hp : g.player? pid = some p)
    (h1 : p.influences.length = 1) :
    (g.revealInfluence pid 0).influenceCount pid = 0 := by
  have hp' : g.players[pid]? = some p := hp
  have hi := player_some_lt hp
  cases hinf : p.influences with
  | nil => simp [hinf] at h1
  | cons c cs =>
    have hcs : cs = [] := by simp [hinf] at h1; exact h1
    subst hcs
    have hget : ([c] : List Role)[0]? = some c := rfl
    by_cases hc : p.coins = 0
    · simp [Game.revealInfluence, Game.player?, hp', hinf, hget, List.eraseIdx,
        Game.eliminateIfDead, hc, Game.setPlayer, Game.influenceCount, List.getElem?_set_self hi]
    · simp [Game.revealInfluence, Game.player?, hp', hinf, hget, List.eraseIdx,
        Game.eliminateIfDead, hc, Game.setPlayer, Game.influenceCount, List.getElem?_set_self hi]

theorem loseInfluence_two_waits (g : Game) (pid : Nat) (next : Continuation) (p : Player)
    (hp : g.player? pid = some p)
    (h2 : p.influences.length = 2)
    (hw : g.livingWinner = none) :
    loseInfluence g pid next =
      { g with phase := .awaitLoseInfluence g.actor pid next } := by
  have hne0 : p.influences.length ≠ 0 := by omega
  have hne1 : p.influences.length ≠ 1 := by omega
  simp [loseInfluence, hw, hp, hne0, hne1]

/--
Challenge soundness:
* If the actor holds the claimed role and reveals a matching card, the
  challenger loses influence and the actor swaps the proved card.
* If the actor does not hold the claimed role, every prove is rejected, a
  concede makes the actor lose influence, and an action claim is canceled.
-/
theorem challenge_soundness
    (g : Game) (claimant challenger : Nat) (claimed : Role)
    (action : Action) (actor : Nat) (p : Player)
    (_hwf : WellFormed g)
    (hphase : g.phase = .awaitProve claimant challenger claimed .action action actor)
    (hp : g.player? claimant = some p)
    (hl : p.living = true) :
    (p.holds claimed = true →
      ∃ idx : Nat, ∃ g' : Game, ∃ gswap : Game,
        p.influences[idx]? = some claimed ∧
          g.proveClaim claimant idx = some gswap ∧
          gswap.influenceCount claimant = p.influences.length ∧
          step g claimant (.prove idx) = .ok g' ∧
          g' = loseInfluence gswap challenger (.openBlockOrResolve action actor)) ∧
    (p.holds claimed = false →
      (∀ idx, stepRejected g claimant (.prove idx) = true) ∧
        ∃ g' : Game,
          step g claimant .concede = .ok g' ∧
            g' = loseInfluence (refundAssassinate g actor action) claimant .endTurn) := by
  constructor
  · intro hholds
    obtain ⟨idx, hidx⟩ := (holds_iff_exists_index p claimed).1 hholds
    have hlt : idx < p.influences.length := (List.getElem?_eq_some_iff.mp hidx).1
    obtain ⟨gswap, hswapEq, hlen⟩ := proveClaim_length g claimant idx p hp hlt
    refine ⟨idx, loseInfluence gswap challenger (.openBlockOrResolve action actor), gswap,
      hidx, hswapEq, hlen, ?_, rfl⟩
    simp [step, hphase, hp, hl, Command.toAction, applyProve, hidx, hswapEq]
  · intro hnholds
    constructor
    · intro idx
      have hcard : p.influences[idx]? ≠ some claimed := by
        intro hget
        have hholds' : p.holds claimed = true := (holds_iff_exists_index p claimed).2 ⟨idx, hget⟩
        simp [hnholds] at hholds'
      exact prove_requires_matching_card g claimant idx claimant challenger claimed .action action actor p
        hphase hp hl hcard
    · refine ⟨loseInfluence (refundAssassinate g actor action) claimant .endTurn, ?_, rfl⟩
      simp [step, hphase, hp, hl, Command.toAction, applyConcede]

/-! ### Assassinate coin accounting -/

theorem coinsOf_phase (g : Game) (phase : Phase) (i : Nat) :
    ({ g with phase := phase }).coinsOf i = g.coinsOf i := by
  simp [Game.coinsOf, Game.player?]

theorem coinsOf_endTurn (g : Game) (i : Nat) :
    g.endTurn.coinsOf i = g.coinsOf i := by
  unfold Game.endTurn
  cases hw : g.livingWinner with
  | some w => simp [Game.coinsOf, Game.player?]
  | none =>
    cases hp : g.phase <;> simp [Game.coinsOf, Game.player?]

theorem step_assassinate_ok (g g' : Game) (pid t : Nat)
    (h : step g pid (.assassinate t) = .ok g') :
    ∃ p, g.player? pid = some p ∧ assassinateCost ≤ p.coins ∧
      g' = openChallengeOrContinue (g.payToTreasury pid assassinateCost) pid (.assassinate t) := by
  cases hphase : g.phase with
  | gameOver w =>
    simp [step, hphase] at h
  | awaitAction actor =>
    simp [step, hphase, Command.toAction, applyAction] at h
    cases hp : g.player? pid with
    | none => simp [hp] at h
    | some p =>
      simp [hp] at h
      split at h
      · split at h
        · split at h
          · cases h
          · simp [actionTarget] at h
            split at h
            · cases h
            · simp [applyActionPaid, actionCost] at h
              split at h
              · cases h
              · rename_i hcoins
                have hle : assassinateCost ≤ p.coins := Nat.not_lt.mp hcoins
                cases h
                refine ⟨p, ?_, hle, ?_⟩
                · simp [hp]
                · simp [assassinateCost]
        · cases h
      · cases h
  | awaitActionChallenge a act c pending =>
    simp [step, hphase, Command.toAction, applyAction] at h
    cases hp : g.player? pid <;> simp [hp] at h
    split at h <;> cases h
  | awaitProve c ch r s a actor =>
    simp [step, hphase, Command.toAction, applyAction] at h
    cases hp : g.player? pid <;> simp [hp] at h
    split at h <;> cases h
  | awaitBlock a act pending =>
    simp [step, hphase, Command.toAction, applyAction] at h
    cases hp : g.player? pid <;> simp [hp] at h
    split at h <;> cases h
  | awaitBlockChallenge a act b c pending =>
    simp [step, hphase, Command.toAction, applyAction] at h
    cases hp : g.player? pid <;> simp [hp] at h
    split at h <;> cases h
  | awaitLoseInfluence a l n =>
    simp [step, hphase, Command.toAction, applyAction] at h
    cases hp : g.player? pid <;> simp [hp] at h
    split at h <;> cases h
  | awaitExchange a d =>
    simp [step, hphase, Command.toAction, applyAction] at h
    cases hp : g.player? pid <;> simp [hp] at h
    split at h <;> cases h

theorem openChallenge_assassinate_coins_of_actor
    (g : Game) (actor t : Nat)
    (hpend : g.otherLiving actor ≠ []) :
    (openChallengeOrContinue g actor (.assassinate t)).coinsOf actor = g.coinsOf actor := by
  have : (g.otherLiving actor).isEmpty = false := by
    cases h : g.otherLiving actor with
    | nil => exact (hpend h).elim
    | cons x xs => simp
  simp [openChallengeOrContinue, claimedRoleForAction, this, Game.coinsOf, Game.player?]

theorem finishSuccessfulBlock_does_not_refund
    (g : Game) (actor t : Nat)
    (hflag : refundAssassinateOnSuccessfulBlock = false) :
    finishSuccessfulBlock g actor (.assassinate t) = g.endTurn := by
  simp [finishSuccessfulBlock, maybeRefundBlockedAssassinate, hflag]

/--
Assassinate coin accounting:
* declaring Assassinate pays 3 immediately;
* those 3 coins are refunded iff the Assassin claim itself is successfully challenged;
* a standing Contessa block does not refund the 3 coins.
-/
theorem assassinate_coin_accounting
    (g g' : Game) (pid t : Nat) (p : Player)
    (_hwf : WellFormed g)
    (hp : g.player? pid = some p)
    (hpend : g.otherLiving pid ≠ []) :
    (step g pid (.assassinate t) = .ok g' →
        g'.coinsOf pid = p.coins - assassinateCost) ∧
      (∀ (claimant challenger : Nat) (claimed : Role) (g1 g2 : Game) (p1 : Player),
        g1.phase = .awaitProve claimant challenger claimed .action (.assassinate t) pid →
        g1.player? pid = some p1 →
        step g1 pid .concede = .ok g2 →
        (refundAssassinate g1 pid (.assassinate t)).coinsOf pid =
          p1.coins + assassinateCost) ∧
      (refundAssassinateOnFailedActionClaim = true ∧
        refundAssassinateOnSuccessfulBlock = false) ∧
      (∀ actor,
        (finishSuccessfulBlock g actor (.assassinate t)).coinsOf pid = g.coinsOf pid) := by
  refine ⟨?_, ?_, ⟨rfl, rfl⟩, ?_⟩
  · intro hstep
    obtain ⟨p', hp', hle, hg'⟩ := step_assassinate_ok g g' pid t hstep
    have hpEq : p' = p := Option.some.inj (hp'.symm.trans hp)
    subst hpEq
    subst hg'
    have hpay := coinsOf_payToTreasury hp hle
    have hpend' : (g.payToTreasury pid assassinateCost).otherLiving pid ≠ [] := by
      simpa [pay_otherLiving] using hpend
    have hkeep :=
      openChallenge_assassinate_coins_of_actor
        (g.payToTreasury pid assassinateCost) pid t hpend'
    exact hkeep.trans hpay
  · intro claimant challenger claimed g1 g2 p1 hphase hp1 hconc
    have _ := concede_action_ok g1 g2 pid claimant challenger claimed (.assassinate t) pid hphase hconc
    exact coinsOf_refundAssassinate hp1 (by decide)
  · intro actor
    have hflag : refundAssassinateOnSuccessfulBlock = false := rfl
    rw [finishSuccessfulBlock_does_not_refund g actor t hflag]
    exact coinsOf_endTurn g pid

/-! ### Phase-transition soundness -/

theorem successful_declare_phase (g g' : Game) (pid : Nat) (cmd : Command) (action : Action)
    (hcmd : cmd.toAction = some action)
    (hstep : step g pid cmd = .ok g') :
    g.phase = .awaitAction pid := by
  cases hphase : g.phase with
  | awaitAction actor =>
    simp [step, hphase, hcmd, applyAction] at hstep
    cases hp : g.player? pid with
    | none => simp [hp] at hstep
    | some p =>
      simp [hp] at hstep
      split at hstep
      · split at hstep
        · rename_i _ hactor
          simp [hphase, hactor]
        · cases hstep
      · cases hstep
  | gameOver w => simp [step, hphase] at hstep
  | awaitActionChallenge a act c pending =>
    simp [step, hphase, hcmd, applyAction] at hstep
    cases hp : g.player? pid <;> simp [hp] at hstep
    split at hstep <;> cases hstep
  | awaitProve c ch r s a actor =>
    simp [step, hphase, hcmd, applyAction] at hstep
    cases hp : g.player? pid <;> simp [hp] at hstep
    split at hstep <;> cases hstep
  | awaitBlock a act pending =>
    simp [step, hphase, hcmd, applyAction] at hstep
    cases hp : g.player? pid <;> simp [hp] at hstep
    split at hstep <;> cases hstep
  | awaitBlockChallenge a act b c pending =>
    simp [step, hphase, hcmd, applyAction] at hstep
    cases hp : g.player? pid <;> simp [hp] at hstep
    split at hstep <;> cases hstep
  | awaitLoseInfluence a l n =>
    simp [step, hphase, hcmd, applyAction] at hstep
    cases hp : g.player? pid <;> simp [hp] at hstep
    split at hstep <;> cases hstep
  | awaitExchange a d =>
    simp [step, hphase, hcmd, applyAction] at hstep
    cases hp : g.player? pid <;> simp [hp] at hstep
    split at hstep <;> cases hstep

theorem targeted_declare_targetError (g g' : Game) (pid t : Nat) (action : Action)
    (hphase : g.phase = .awaitAction pid)
    (hta : actionTarget action = some t)
    (hstep : step g pid (match action with
      | .coup t => .coup t
      | .assassinate t => .assassinate t
      | .steal t => .steal t
      | _ => .income) = .ok g') :
    targetError g pid t = none := by
  cases action with
  | coup t' =>
    simp [actionTarget] at hta; subst hta
    simp [step, hphase, Command.toAction, applyAction] at hstep
    cases hp : g.player? pid with
    | none => simp [hp] at hstep
    | some p =>
      simp [hp] at hstep
      split at hstep
      · split at hstep
        · cases hstep
        · simp [actionTarget] at hstep
          split at hstep
          · cases hstep
          · assumption
      · cases hstep
  | assassinate t' =>
    simp [actionTarget] at hta; subst hta
    simp [step, hphase, Command.toAction, applyAction] at hstep
    cases hp : g.player? pid with
    | none => simp [hp] at hstep
    | some p =>
      simp [hp] at hstep
      split at hstep
      · split at hstep
        · cases hstep
        · simp [actionTarget] at hstep
          split at hstep
          · cases hstep
          · assumption
      · cases hstep
  | steal t' =>
    simp [actionTarget] at hta; subst hta
    simp [step, hphase, Command.toAction, applyAction] at hstep
    cases hp : g.player? pid with
    | none => simp [hp] at hstep
    | some p =>
      simp [hp] at hstep
      split at hstep
      · split at hstep
        · cases hstep
        · simp [actionTarget] at hstep
          split at hstep
          · cases hstep
          · assumption
      · cases hstep
  | income => simp [actionTarget] at hta
  | foreignAid => simp [actionTarget] at hta
  | tax => simp [actionTarget] at hta
  | exchange => simp [actionTarget] at hta

theorem step_steal_ok (g g' : Game) (pid t : Nat)
    (h : step g pid (.steal t) = .ok g') :
    g' = openChallengeOrContinue g pid (.steal t) := by
  cases hphase : g.phase with
  | gameOver w => simp [step, hphase] at h
  | awaitAction actor =>
    simp [step, hphase, Command.toAction, applyAction] at h
    cases hp : g.player? pid with
    | none => simp [hp] at h
    | some p =>
      simp [hp] at h
      split at h
      · split at h
        · split at h
          · cases h
          · simp [actionTarget] at h
            split at h
            · cases h
            · simp [applyActionPaid, actionCost] at h
              exact h.symm
        · cases h
      · cases h
  | awaitActionChallenge a act c pending =>
    simp [step, hphase, Command.toAction, applyAction] at h
    cases hp : g.player? pid <;> simp [hp] at h
    split at h <;> cases h
  | awaitProve c ch r s a actor =>
    simp [step, hphase, Command.toAction, applyAction] at h
    cases hp : g.player? pid <;> simp [hp] at h
    split at h <;> cases h
  | awaitBlock a act pending =>
    simp [step, hphase, Command.toAction, applyAction] at h
    cases hp : g.player? pid <;> simp [hp] at h
    split at h <;> cases h
  | awaitBlockChallenge a act b c pending =>
    simp [step, hphase, Command.toAction, applyAction] at h
    cases hp : g.player? pid <;> simp [hp] at h
    split at h <;> cases h
  | awaitLoseInfluence a l n =>
    simp [step, hphase, Command.toAction, applyAction] at h
    cases hp : g.player? pid <;> simp [hp] at h
    split at h <;> cases h
  | awaitExchange a d =>
    simp [step, hphase, Command.toAction, applyAction] at h
    cases hp : g.player? pid <;> simp [hp] at h
    split at h <;> cases h

/--
Every successful resolution step lands in a well-formed phase: challenge windows
carry a challengeable claim, block windows carry a blockable action, block
challenges carry a legal blocking role, and terminal phases name the unique
living winner.
-/
theorem phase_transition_soundness
    (g g' : Game) (pid : Nat) (cmd : Command)
    (hwf : WellFormed g)
    (hstep : step g pid cmd = .ok g') :
    phaseWellFormed g' = true := by
  have hng := step_ok_not_gameOver hstep
  have hpw := wf_phase g hwf
  have hb := wf_bounds g hwf
  have hn : 0 < g.players.length := Nat.lt_of_lt_of_le (by decide : 0 < 2) hb.1
  have hwin := livingWinner_none_of_wf_nonterminal g hwf hng
  have h2 := wf_living_two g hwf hng
  have hne : g.livingIds ≠ [] := by
    intro hnil; simp [hnil] at h2
  have hex := livingIds_exists_of_ne_nil g hne
  have hactorLt := wf_actor_lt g hwf
  have hinfl : ∀ i p, g.player? i = some p → p.influences.length ≤ 2 :=
    fun i p hp => wf_player_influences g hwf hp
  cases hcmd : cmd.toAction with
  | some action =>
    have hphase := successful_declare_phase g g' pid cmd action hcmd hstep
    obtain ⟨hactorEq, hpidLt, hpidLiving⟩ :=
      phaseWellFormed_awaitAction_actor g pid hphase hpw
    have hmem : pid ∈ g.livingIds := (mem_livingIds g pid).2 ⟨hpidLt, hpidLiving⟩
    cases cmd with
    | income =>
      have htarget : targetWellFormed g pid .income = true := by
        simp [targetWellFormed, actionTarget]
      have := step_income_ok g g' pid hstep
      subst this
      exact resolveAction_phaseWellFormed g pid .income hn hwin hex h2 hng hactorEq hactorLt
        hpidLiving htarget hinfl
    | foreignAid =>
      have htarget : targetWellFormed g pid .foreignAid = true := by
        simp [targetWellFormed, actionTarget]
      have := step_foreignAid_ok g g' pid hstep
      subst this
      exact openBlockOrResolve_phaseWellFormed g pid .foreignAid hn hwin hex h2 hng hactorEq
        hactorLt hpidLiving htarget hinfl
    | tax =>
      have htarget : targetWellFormed g pid .tax = true := by
        simp [targetWellFormed, actionTarget]
      have := step_tax_ok g g' pid hstep
      subst this
      exact openChallengeOrContinue_phaseWellFormed g pid .tax hn hwin hex h2 hng hactorEq
        hactorLt hpidLiving hmem htarget hinfl
    | exchange =>
      have htarget : targetWellFormed g pid .exchange = true := by
        simp [targetWellFormed, actionTarget]
      have := step_exchange_ok g g' pid hstep
      subst this
      exact openChallengeOrContinue_phaseWellFormed g pid .exchange hn hwin hex h2 hng hactorEq
        hactorLt hpidLiving hmem htarget hinfl
    | coup t =>
      have herr := targeted_declare_targetError g g' pid t (.coup t) hphase rfl hstep
      have htarget : targetWellFormed g pid (.coup t) = true :=
        targetWellFormed_of_targetError g pid (.coup t) (by simp [actionTarget, herr])
      obtain ⟨p, hp, hle, hg'⟩ := step_coup_ok g g' pid t hstep
      subst hg'
      let gp := g.payToTreasury pid coupCost
      have hactorPay : pid = gp.actor := by
        simpa [gp, pay_actor] using hactorEq
      refine resolveAction_phaseWellFormed gp pid (.coup t) ?_ ?_ ?_ ?_ ?_ hactorPay ?_ ?_ ?_ ?_
      · exact pay_length_pos g pid coupCost hn
      · simpa [gp, pay_livingWinner] using hwin
      · exact pay_exists_living g pid coupCost hex
      · simpa [gp, pay_livingIds] using h2
      · exact pay_phase_ne_over g pid coupCost hng
      · simpa [gp, pay_actor, pay_length] using hactorLt
      · simpa [gp, pay_livingAt] using hpidLiving
      · exact pay_targetWellFormed g pid coupCost pid (.coup t) htarget
      · exact pay_influences_le g pid coupCost hinfl
    | assassinate t =>
      have herr := targeted_declare_targetError g g' pid t (.assassinate t) hphase rfl hstep
      have htarget : targetWellFormed g pid (.assassinate t) = true :=
        targetWellFormed_of_targetError g pid (.assassinate t) (by simp [actionTarget, herr])
      obtain ⟨p, hp, hle, hg'⟩ := step_assassinate_ok g g' pid t hstep
      subst hg'
      let gp := g.payToTreasury pid assassinateCost
      have hactorPay : pid = gp.actor := by
        simpa [gp, pay_actor] using hactorEq
      refine openChallengeOrContinue_phaseWellFormed gp pid (.assassinate t)
        ?_ ?_ ?_ ?_ ?_ hactorPay ?_ ?_ ?_ ?_ ?_
      · exact pay_length_pos g pid assassinateCost hn
      · simpa [gp, pay_livingWinner] using hwin
      · exact pay_exists_living g pid assassinateCost hex
      · simpa [gp, pay_livingIds] using h2
      · exact pay_phase_ne_over g pid assassinateCost hng
      · simpa [gp, pay_actor, pay_length] using hactorLt
      · simpa [gp, pay_livingAt] using hpidLiving
      · exact (mem_livingIds gp pid).2 ⟨by simpa [gp, pay_length] using hpidLt,
          by simpa [gp, pay_livingAt] using hpidLiving⟩
      · exact pay_targetWellFormed g pid assassinateCost pid (.assassinate t) htarget
      · exact pay_influences_le g pid assassinateCost hinfl
    | steal t =>
      have herr := targeted_declare_targetError g g' pid t (.steal t) hphase rfl hstep
      have htarget : targetWellFormed g pid (.steal t) = true :=
        targetWellFormed_of_targetError g pid (.steal t) (by simp [actionTarget, herr])
      have := step_steal_ok g g' pid t hstep
      subst this
      exact openChallengeOrContinue_phaseWellFormed g pid (.steal t) hn hwin hex h2 hng hactorEq
        hactorLt hpidLiving hmem htarget hinfl
    | challenge => simp [Command.toAction] at hcmd
    | pass => simp [Command.toAction] at hcmd
    | block r => simp [Command.toAction] at hcmd
    | prove i => simp [Command.toAction] at hcmd
    | concede => simp [Command.toAction] at hcmd
    | reveal i => simp [Command.toAction] at hcmd
    | returnCards i j => simp [Command.toAction] at hcmd
  | none =>
    -- Response steps are proved from the well-formed phase of the current table.
    exact response_step_phaseWellFormed g g' pid cmd hwf hstep hcmd

end CoupResolution


