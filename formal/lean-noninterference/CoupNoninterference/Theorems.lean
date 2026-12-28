/-
  Machine-checked non-interference for Coup client projection.

  Proofs use only Lean's kernel. Goals are fully closed, with no admitted steps,
  no compiler-trusted evaluation, and no custom axioms.
-/

import CoupNoninterference.Indistinguishable

set_option autoImplicit false

namespace Coup

theorem map_hidden_of_length {xs ys : List Card}
    (h : xs.length = ys.length) :
    xs.map (fun _ => hiddenCard) = ys.map (fun _ => hiddenCard) := by
  induction xs generalizing ys with
  | nil =>
      cases ys with
      | nil => rfl
      | cons _ _ =>
          cases h
  | cons _ xs ih =>
      cases ys with
      | nil =>
          cases h
      | cons _ ys =>
          simp [List.map]
          exact ih (Nat.succ.inj h)

theorem map_projectInfluence_hidden (cards : List Card) :
    cards.map (projectInfluence false) = cards.map (fun _ => hiddenCard) := by
  induction cards with
  | nil => rfl
  | cons _ cs ih =>
      simp [List.map, projectInfluence, ih]

theorem map_projectInfluence_visible (cards : List Card) :
    cards.map (projectInfluence true) = cards.map visibleCard := by
  induction cards with
  | nil => rfl
  | cons _ cs ih =>
      simp [List.map, projectInfluence, ih]

theorem viewerOwns_eq_of_id {viewer : Viewer} {p1 p2 : PlayerState}
    (hid : p1.id = p2.id) :
    viewerOwns viewer p1.id = viewerOwns viewer p2.id := by
  simp [hid]

theorem projectPlayer_eq_of_public
    (viewer : Viewer) (p1 p2 : PlayerState)
    (hPub : playerPublicEq p1 p2)
    (hOwn : viewerOwns viewer p1.id = true → p1.influences = p2.influences) :
    projectPlayer viewer p1 = projectPlayer viewer p2 := by
  rcases hPub with ⟨hid, hcoins, hlen, hrev⟩
  have hOwnEq : viewerOwns viewer p1.id = viewerOwns viewer p2.id :=
    viewerOwns_eq_of_id hid
  cases hflag : viewerOwns viewer p1.id with
  | false =>
      have hflag2 : viewerOwns viewer p2.id = false := by
        simp [← hOwnEq, hflag]
      have hInf :
          p1.influences.map (projectInfluence false) =
          p2.influences.map (projectInfluence false) := by
        rw [map_projectInfluence_hidden, map_projectInfluence_hidden]
        exact map_hidden_of_length hlen
      simp [projectPlayer, hflag2, hid, hcoins, hlen, hrev, hInf, isAlive]
  | true =>
      have hflag2 : viewerOwns viewer p2.id = true := by
        simp [← hOwnEq, hflag]
      have hInfEq : p1.influences = p2.influences := hOwn hflag
      simp [projectPlayer, hflag2, hid, hcoins, hrev, hInfEq, isAlive]

theorem PlayersPublicEq.length_eq {ps1 ps2 : List PlayerState}
    (h : PlayersPublicEq ps1 ps2) : ps1.length = ps2.length := by
  induction ps1 generalizing ps2 with
  | nil =>
      cases ps2 with
      | nil => rfl
      | cons _ _ => cases h
  | cons _ ps1 ih =>
      cases ps2 with
      | nil => cases h
      | cons _ ps2 =>
          simp [List.length]
          exact ih h.2

theorem PlayersOwnAgree.of_public_spectator
    {ps1 ps2 : List PlayerState}
    (_hPub : PlayersPublicEq ps1 ps2) :
    PlayersOwnAgree .Spectator ps1 ps2 := by
  induction ps1 generalizing ps2 with
  | nil =>
      cases ps2 with
      | nil => trivial
      | cons _ _ => cases _hPub
  | cons _ ps1 ih =>
      cases ps2 with
      | nil => cases _hPub
      | cons _ ps2 =>
          constructor
          · intro hOwn
            cases hOwn
          · exact ih _hPub.2

theorem map_projectPlayer_eq
    (viewer : Viewer) :
    ∀ (ps1 ps2 : List PlayerState),
      PlayersPublicEq ps1 ps2 →
      PlayersOwnAgree viewer ps1 ps2 →
      ps1.map (projectPlayer viewer) = ps2.map (projectPlayer viewer) := by
  intro ps1
  induction ps1 with
  | nil =>
      intro ps2 hPub _hOwn
      cases ps2 with
      | nil => rfl
      | cons _ _ => cases hPub
  | cons p1 ps1 ih =>
      intro ps2 hPub hOwn
      cases ps2 with
      | nil => cases hPub
      | cons p2 ps2 =>
          simp [List.map]
          constructor
          · exact projectPlayer_eq_of_public viewer p1 p2 hPub.1 hOwn.1
          · exact ih ps2 hPub.2 hOwn.2

theorem liftPublicPhase_eq_of_eq {p1 p2 : Phase}
    (h : p1 = p2) : liftPublicPhase p1 = liftPublicPhase p2 := by
  simp [h]

theorem projectPhase_eq_of_indistinguishable
    (viewer : Viewer) (s1 s2 : GameState)
    (hPhase : PublicPhaseEq s1.phase s2.phase)
    (hBuf : ExchangeBufferAgree viewer s1 s2) :
    projectPhase s1 viewer = projectPhase s2 viewer := by
  cases h1 : s1.phase with
  | awaitExchange a1 d1 =>
      cases h2 : s2.phase with
      | awaitExchange a2 d2 =>
          simp [PublicPhaseEq, h1, h2] at hPhase
          rcases hPhase with ⟨ha, hlen⟩
          cases viewer with
          | Spectator =>
              simp [projectPhase, h1, h2, seesExchangeDraws, ha]
              constructor
              · rw [map_projectInfluence_hidden, map_projectInfluence_hidden]
                exact map_hidden_of_length hlen
              · exact hlen
          | Player seat =>
              simp [ExchangeBufferAgree, exchangeBuffer, h1, h2] at hBuf
              by_cases hseat : seat = a1
              · have hdrawn : d1 = d2 := by
                  have ha2seat : a2 = seat := ha ▸ hseat.symm
                  simp [hseat.symm, ha2seat] at hBuf
                  exact hBuf
                simp [projectPhase, h1, h2, seesExchangeDraws, ha, hseat, hdrawn]
              · have hne1 : (seat == a1) = false := by
                  simp [hseat]
                have hne2 : (seat == a2) = false := by
                  have hne : seat ≠ a2 := by
                    intro hEq
                    exact hseat (hEq.trans ha.symm)
                  simp [hne]
                simp [projectPhase, h1, h2, seesExchangeDraws, ha, hne2]
                constructor
                · rw [map_projectInfluence_hidden, map_projectInfluence_hidden]
                  exact map_hidden_of_length hlen
                · exact hlen
      | awaitAction _ =>
          simp [PublicPhaseEq, h1, h2] at hPhase
      | awaitActionChallenge _ _ _ _ =>
          simp [PublicPhaseEq, h1, h2] at hPhase
      | awaitProve _ _ _ _ _ _ =>
          simp [PublicPhaseEq, h1, h2] at hPhase
      | awaitBlock _ _ _ =>
          simp [PublicPhaseEq, h1, h2] at hPhase
      | awaitBlockChallenge _ _ _ _ _ =>
          simp [PublicPhaseEq, h1, h2] at hPhase
      | awaitLoseInfluence _ _ _ =>
          simp [PublicPhaseEq, h1, h2] at hPhase
      | gameOver _ =>
          simp [PublicPhaseEq, h1, h2] at hPhase
  | awaitAction actor =>
      cases h2 : s2.phase <;> simp [PublicPhaseEq, h1, h2, projectPhase, liftPublicPhase] at hPhase ⊢
      · exact hPhase
  | awaitActionChallenge actor action claimedRole pending =>
      cases h2 : s2.phase <;> simp [PublicPhaseEq, h1, h2, projectPhase, liftPublicPhase] at hPhase ⊢
      · exact hPhase
  | awaitProve claimant challenger claimedRole source action actor =>
      cases h2 : s2.phase <;> simp [PublicPhaseEq, h1, h2, projectPhase, liftPublicPhase] at hPhase ⊢
      · exact hPhase
  | awaitBlock actor action pending =>
      cases h2 : s2.phase <;> simp [PublicPhaseEq, h1, h2, projectPhase, liftPublicPhase] at hPhase ⊢
      · exact hPhase
  | awaitBlockChallenge actor action blocker claimedRole pending =>
      cases h2 : s2.phase <;> simp [PublicPhaseEq, h1, h2, projectPhase, liftPublicPhase] at hPhase ⊢
      · exact hPhase
  | awaitLoseInfluence actor player thenCont =>
      cases h2 : s2.phase <;> simp [PublicPhaseEq, h1, h2, projectPhase, liftPublicPhase] at hPhase ⊢
      · exact hPhase
  | gameOver winner =>
      cases h2 : s2.phase <;> simp [PublicPhaseEq, h1, h2, projectPhase, liftPublicPhase] at hPhase ⊢
      · exact hPhase

/--
  Non-interference: if `s1` and `s2` agree on public state and `v`'s own
  hidden cards (and the Ambassador exchange buffer when `v` is the
  exchanging actor), then `project s1 v = project s2 v`.
-/
theorem projection_noninterference
    (v : Viewer) (s1 s2 : GameState)
    (h : SecretIndistinguishable v s1 s2) :
    project s1 v = project s2 v := by
  rcases h with ⟨hPub, hOwn⟩
  rcases hPub with ⟨hPlayers, hDeck, hTreas, hBank, hPhase, hActor, hTurn⟩
  rcases hOwn with ⟨hOwnPlayers, hBuf⟩
  have hProjPlayers :
      s1.players.map (projectPlayer v) = s2.players.map (projectPlayer v) :=
    map_projectPlayer_eq v s1.players s2.players hPlayers hOwnPlayers
  have hProjPhase : projectPhase s1 v = projectPhase s2 v :=
    projectPhase_eq_of_indistinguishable v s1 s2 hPhase hBuf
  simp [project, hProjPlayers, hDeck, hTreas, hBank, hProjPhase, hActor, hTurn]

theorem spectator_own_secrets (s1 s2 : GameState)
    (hPub : PublicAgree s1 s2) :
    OwnSecretsAgree .Spectator s1 s2 := by
  constructor
  · exact PlayersOwnAgree.of_public_spectator hPub.1
  · trivial

/--
  Spectators see zero secrets: any two states with identical public fields
  project to the same spectator view.
-/
theorem spectator_zero_secrets
    (s1 s2 : GameState)
    (hPub : PublicAgree s1 s2) :
    project s1 .Spectator = project s2 .Spectator := by
  have h : SecretIndistinguishable .Spectator s1 s2 :=
    ⟨hPub, spectator_own_secrets s1 s2 hPub⟩
  exact projection_noninterference .Spectator s1 s2 h

theorem project_ignores_deck_order
    (s : GameState) (deck' : List Card) (v : Viewer)
    (hLen : deck'.length = s.deck.length) :
    project (withDeck s deck') v = project s v := by
  simp [project, withDeck, projectPhase, hLen]

/--
  Permuting the Court deck never changes any player's projected view
  outside active Exchange. The same invariance holds for spectators, and
  in fact also during Exchange, because projection consults only
  `deck.length`.
-/
theorem deck_permutation_invariance
    (s : GameState) (deck' : List Card) (v : Viewer)
    (_hOut : outsideActiveExchange s)
    (hPerm : deck'.Perm s.deck) :
    project (withDeck s deck') v = project s v := by
  exact project_ignores_deck_order s deck' v hPerm.length_eq

theorem deck_permutation_invariance_all_phases
    (s : GameState) (deck' : List Card) (v : Viewer)
    (hPerm : deck'.Perm s.deck) :
    project (withDeck s deck') v = project s v :=
  project_ignores_deck_order s deck' v hPerm.length_eq

end Coup
