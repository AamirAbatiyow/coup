/-
  Initial Coup states.

  Maps to `packages/coup-engine/src/createGame.ts` (`createGame`):
  shuffle the 15-card deck, deal two influences to each of 2..6 players,
  assign starting coins, and place the remainder in the Court deck.
-/

import CoupConservation.Lemmas

namespace Coup

def dealGame (nPlayers start : Nat) (deck : List Card) (bank : Int) : GameState :=
  let dealt := dealHands nPlayers deck
  let players := mkPlayers dealt.1 nPlayers start
  { players
    deck := dealt.2
    treasury := bank - paidCoins nPlayers start
    bank
    phase := .awaitAction start
    actor := start
    turn := 1 }

inductive Initial : GameState → Prop where
  | mk
      (nPlayers start : Nat) (deck : List Card) (bank : Int)
      (hn : 2 ≤ nPlayers ∧ nPlayers ≤ 6)
      (hstart : start < nPlayers)
      (hperm : deck.Perm standardDeck)
      (hbank : paidCoins nPlayers start ≤ bank) :
      Initial (dealGame nPlayers start deck bank)

theorem two_mul_le_fifteen {n : Nat} (h : n ≤ 6) : startingInfluence * n ≤ cardCount := by
  simp [startingInfluence, cardCount]
  omega

theorem initial_player_count {s : GameState} (h : Initial s) : playerCountOK s := by
  cases h with
  | mk n start deck bank hn hstart hperm hbank =>
    simp [playerCountOK, dealGame, mkPlayers_length, dealHands_length_hands]
    exact hn

theorem initial_allCards_perm {n start : Nat} {deck : List Card} {bank : Int}
    (hperm : deck.Perm standardDeck) :
    (allCards (dealGame n start deck bank)).Perm standardDeck := by
  have hdeal := dealHands_perm n deck
  simp [allCards, handCards, revealedCards, dealGame, pendingCards,
    influencesOf_mkPlayers, mkPlayers_revealed_nil]
  exact hdeal.trans hperm

theorem initial_card_count {s : GameState} (h : Initial s) : cardCountOK s := by
  cases h with
  | mk n start deck bank hn hstart hperm hbank =>
    have hp := initial_allCards_perm (n := n) (start := start) (bank := bank) hperm
    have hlen : (allCards (dealGame n start deck bank)).length = standardDeck.length :=
      hp.length_eq
    simp [cardCountOK, totalCards_eq_allCards_length, hlen, standardDeck_length]

theorem initial_role_multiset {s : GameState} (h : Initial s) : roleMultisetOK s := by
  cases h with
  | mk n start deck bank hn hstart hperm hbank =>
    intro r
    have hp := initial_allCards_perm (n := n) (start := start) (bank := bank) hperm
    have := roleCount_perm (r := r) hp
    simpa [roleMultisetOK, standardDeck_roleCount r] using this

theorem initial_coins_nonneg {s : GameState} (h : Initial s) : coinsNonneg s := by
  cases h with
  | mk n start deck bank hn hstart hperm hbank =>
    constructor
    · intro p hp
      exact mkPlayers_coins_nonneg _ _ _ p hp
    · simp [dealGame]
      exact hbank

theorem initial_live_influences {n start : Nat} {deck : List Card} {bank : Int}
    (hn : n ≤ 6) (hperm : deck.Perm standardDeck) :
    liveInfluenceCount (dealGame n start deck bank) = startingInfluence * n := by
  have hlenDeck : deck.length = cardCount := by
    simpa [standardDeck_length] using hperm.length_eq
  have hneed : startingInfluence * n ≤ deck.length := by
    simpa [hlenDeck] using two_mul_le_fifteen hn
  have hhands := dealHands_hand_length n deck hneed
  have hcount : (dealHands n deck).1.length = n := dealHands_length_hands n deck
  -- live influences = sum of hand lengths = 2 * n
  have hlive :
      liveInfluenceCount (dealGame n start deck bank) =
        ((dealHands n deck).1.map List.length).sum := by
    simp [liveInfluenceCount, dealGame]
    -- mkPlayers preserves hand lengths
    have hmap :
        (mkPlayers (dealHands n deck).1 n start).map (fun p => p.influences.length) =
          (dealHands n deck).1.map List.length := by
      -- recursive mkPlayersFrom
      let hands := (dealHands n deck).1
      have :
          ∀ index,
            (mkPlayersFrom hands n start index).map (fun p => p.influences.length) =
              hands.map List.length := by
        intro index
        induction hands generalizing index with
        | nil => simp [mkPlayersFrom]
        | cons h hs ih => simp [mkPlayersFrom, ih]
      simpa [mkPlayers, hands] using this 0
    simp [hmap]
  have hsum : ((dealHands n deck).1.map List.length).sum = startingInfluence * n := by
    have hall : ∀ hand ∈ (dealHands n deck).1, hand.length = startingInfluence := hhands
    -- sum of n copies of 2
    have :
        ∀ (hs : List (List Card)),
          (∀ hand ∈ hs, hand.length = startingInfluence) →
            (hs.map List.length).sum = startingInfluence * hs.length := by
      intro hs
      induction hs with
      | nil =>
        intro _
        simp
      | cons h hs ih =>
        intro hall'
        have hh : h.length = startingInfluence := hall' h List.mem_cons_self
        have ht : ∀ hand ∈ hs, hand.length = startingInfluence :=
          fun hand hm => hall' hand (List.mem_cons_of_mem h hm)
        simp [List.map, List.sum_cons, hh, ih ht, Nat.mul_succ, Nat.add_comm]
    simpa [hcount] using this (dealHands n deck).1 hall
  simp [hlive, hsum]

end Coup
