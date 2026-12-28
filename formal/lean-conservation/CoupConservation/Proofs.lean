/-
  Machine-checked conservation theorems for Coup's card economy and coins.

  Every theorem is proved for the inductive reachable set: any 2–6 player
  initial deal, then any finite sequence of legal engine steps.
-/

import CoupConservation.Transitions

namespace Coup

/-! ### Packed-card helpers -/

theorem packedCards_perm_allCards_symm (s : GameState) :
    (allCards s).Perm (packedCards s) :=
  (packedCards_perm_allCards s).symm

theorem packedPlayers_set_cards
    (ps : List Player) (i : Nat) (p p' : Player)
    (hi : i < ps.length) (hp : ps[i] = p)
    (hperm : (p'.influences ++ p'.revealed).Perm (p.influences ++ p.revealed)) :
    (packedPlayers (ps.set i p')).Perm (packedPlayers ps) := by
  rw [packedPlayers_set ps i p' hi, packedPlayers_split ps i hi, hp]
  have hmid := List.Perm.append_right (packedPlayers (ps.drop (i + 1))) hperm
  simpa [List.append_assoc] using List.Perm.append_left (packedPlayers (ps.take i)) hmid

theorem packedCards_set_cards
    (s : GameState) (i : Nat) (p p' : Player)
    (hp : s.players[i]? = some p)
    (hperm : (p'.influences ++ p'.revealed).Perm (p.influences ++ p.revealed)) :
    (packedCards { s with players := s.players.set i p' }).Perm (packedCards s) := by
  obtain ⟨hi, hget⟩ := get_of_getElem? hp
  have := packedPlayers_set_cards s.players i p p' hi hget hperm
  simpa [packedCards] using
    List.Perm.append_right (pendingCards s.phase ++ s.deck) this

theorem packedCards_same_players_deck_pending
    {s t : GameState}
    (hplayers : t.players = s.players)
    (hdeck : t.deck = s.deck)
    (hpending : pendingCards t.phase = pendingCards s.phase) :
    packedCards t = packedCards s := by
  simp [packedCards, hplayers, hdeck, hpending]

theorem perm_reveal_player (p : Player) (idx : Nat) (card : Card)
    (hcard : p.influences[idx]? = some card) :
    ((revealPlayer p idx card).influences ++ (revealPlayer p idx card).revealed).Perm
      (p.influences ++ p.revealed) := by
  have hinf : (revealPlayer p idx card).influences = p.influences.eraseIdx idx := by
    unfold revealPlayer; split <;> rfl
  have hrev : (revealPlayer p idx card).revealed = p.revealed ++ [card] := by
    unfold revealPlayer; split <;> rfl
  rw [hinf, hrev]
  have hmove : (p.influences.eraseIdx idx ++ (p.revealed ++ [card])).Perm
      (p.influences.eraseIdx idx ++ ([card] ++ p.revealed)) :=
    List.Perm.append_left _ List.perm_append_comm
  have hassoc : p.influences.eraseIdx idx ++ ([card] ++ p.revealed) =
      (p.influences.eraseIdx idx ++ [card]) ++ p.revealed := by
    simp [List.append_assoc]
  have hcardp := perm_eraseIdx_card p.influences idx card hcard
  exact hmove.trans (by
    simpa [hassoc] using List.Perm.append_right p.revealed hcardp)

theorem length_set_players (ps : List Player) (i : Nat) (p : Player) :
    (ps.set i p).length = ps.length :=
  List.length_set

/-- Replace a contiguous player block and the trailing deck, allowing a permutation. -/
theorem perm_replace_block
    (pre suf A B rest deck : List Card)
    (h : (A ++ rest).Perm (B ++ deck)) :
    (pre ++ A ++ suf ++ rest).Perm (pre ++ B ++ suf ++ deck) := by
  have h1 : (A ++ suf ++ rest).Perm (A ++ rest ++ suf) := by
    have : (suf ++ rest).Perm (rest ++ suf) := List.perm_append_comm
    simpa [List.append_assoc] using List.Perm.append_left A this
  have h2 : (A ++ rest ++ suf).Perm (B ++ deck ++ suf) :=
    List.Perm.append_right suf h
  have h3 : (B ++ deck ++ suf).Perm (B ++ suf ++ deck) := by
    have : (deck ++ suf).Perm (suf ++ deck) := List.perm_append_comm
    simpa [List.append_assoc] using List.Perm.append_left B this
  have hmid := h1.trans (h2.trans h3)
  simpa [List.append_assoc] using List.Perm.append_left pre hmid

/-! ### Step preserves packed cards up to permutation -/

theorem packedCards_applyTake (s : GameState) (actor : Nat) (p : Player) (want : Int)
    (hp : s.players[actor]? = some p) :
    packedCards (applyTake s actor p want) = packedCards s := by
  have hperm :
      (({ p with coins := p.coins + min want s.treasury }).influences ++
        ({ p with coins := p.coins + min want s.treasury }).revealed).Perm
        (p.influences ++ p.revealed) :=
    List.Perm.refl _
  have := packedCards_set_cards s actor p { p with coins := p.coins + min want s.treasury } hp hperm
  -- set preserves packed up to perm; actually cards are identical, so equality holds
  -- Use permutation plus length? Equality is nicer:
  obtain ⟨hi, hget⟩ := get_of_getElem? hp
  simp [packedCards, applyTake, packedPlayers_set s.players actor _ hi,
    packedPlayers_split s.players actor hi, hget]

theorem packedCards_applyPay (s : GameState) (actor : Nat) (p : Player) (cost : Int)
    (hp : s.players[actor]? = some p) :
    packedCards (applyPay s actor p cost) = packedCards s := by
  obtain ⟨hi, hget⟩ := get_of_getElem? hp
  simp [packedCards, applyPay, packedPlayers_set s.players actor _ hi,
    packedPlayers_split s.players actor hi, hget]

theorem packedCards_applyRefund (s : GameState) (actor : Nat) (p : Player)
    (hp : s.players[actor]? = some p) :
    packedCards (applyRefund s actor p) = packedCards s := by
  obtain ⟨hi, hget⟩ := get_of_getElem? hp
  simp [packedCards, applyRefund, packedPlayers_set s.players actor _ hi,
    packedPlayers_split s.players actor hi, hget]

theorem packedCards_applySteal
    (s : GameState) (thiefIdx targetIdx : Nat) (thief target : Player)
    (hthief : s.players[thiefIdx]? = some thief)
    (htarget : s.players[targetIdx]? = some target)
    (hne : thiefIdx ≠ targetIdx) :
    packedCards (applySteal s thiefIdx targetIdx thief target) = packedCards s := by
  obtain ⟨ht, hgetT⟩ := get_of_getElem? htarget
  obtain ⟨hf, hgetF⟩ := get_of_getElem? hthief
  let amount := min 2 target.coins
  let target' : Player := { target with coins := target.coins - amount }
  let thief' : Player := { thief with coins := thief.coins + amount }
  let s1 : GameState := { s with players := s.players.set targetIdx target' }
  have hlen1 : s1.players.length = s.players.length := by simp [s1, List.length_set]
  have hf1 : thiefIdx < s1.players.length := by simpa [hlen1] using hf
  have hthief1 : s1.players[thiefIdx] = thief := by
    have : s1.players[thiefIdx] = s.players[thiefIdx] := by
      simp [s1, List.getElem_set_ne hne.symm]
    simpa [hgetF] using this
  have hpack1 : packedCards s1 = packedCards s := by
    simp [packedCards, s1, packedPlayers_set s.players targetIdx target' ht,
      packedPlayers_split s.players targetIdx ht, hgetT, target']
  have hpack2 : packedCards (applySteal s thiefIdx targetIdx thief target) = packedCards s1 := by
    simp [packedCards, applySteal, s1, amount, target', thief',
      packedPlayers_set s1.players thiefIdx thief' hf1,
      packedPlayers_split s1.players thiefIdx hf1, hthief1]
  exact hpack2.trans hpack1

theorem packedCards_reveal_perm
    (s : GameState) (pid idx : Nat) (p : Player) (card : Card)
    (hp : s.players[pid]? = some p)
    (hcard : p.influences[idx]? = some card) :
    (packedCards (applyReveal s pid idx p card)).Perm (packedCards s) := by
  have hperm := perm_reveal_player p idx card hcard
  have hset := packedCards_set_cards s pid p (revealPlayer p idx card) hp hperm
  -- treasury may change on elimination; packed cards ignore treasury
  simpa [packedCards, applyReveal] using hset

theorem packedCards_prove_perm
    (s : GameState) (claimant idx : Nat) (p : Player) (card drawn : Card)
    (rest shuffled : List Card)
    (hp : s.players[claimant]? = some p)
    (hcard : p.influences[idx]? = some card)
    (hshuf : shuffled.Perm (s.deck ++ [card]))
    (hdrawn : shuffled = drawn :: rest) :
    (packedCards (applyProveReplace s claimant idx p drawn rest)).Perm (packedCards s) := by
  obtain ⟨hi, hget⟩ := get_of_getElem? hp
  let p' : Player := { p with influences := p.influences.eraseIdx idx ++ [drawn] }
  have hnew :
      packedCards (applyProveReplace s claimant idx p drawn rest) =
        packedPlayers (s.players.take claimant) ++ (p'.influences ++ p'.revealed) ++
          packedPlayers (s.players.drop (claimant + 1)) ++ pendingCards s.phase ++ rest := by
    simp [packedCards, applyProveReplace, p', packedPlayers_set s.players claimant _ hi]
  have hold :
      packedCards s =
        packedPlayers (s.players.take claimant) ++ (p.influences ++ p.revealed) ++
          packedPlayers (s.players.drop (claimant + 1)) ++ pendingCards s.phase ++ s.deck := by
    simp [packedCards, packedPlayers_split s.players claimant hi, hget]
  rw [hnew, hold]
  -- p'.inf ++ p'.rev ++ rest  ~  p.inf ++ p.rev ++ deck
  -- because erase ++ [drawn] ++ rest  ~ erase ++ deck ++ [card]  ~ inf ++ deck
  have hshuf' : (drawn :: rest).Perm (s.deck ++ [card]) := by simpa [hdrawn] using hshuf
  have hplayer :
      ((p.influences.eraseIdx idx ++ [drawn]) ++ p.revealed ++ rest).Perm
        (p.influences ++ p.revealed ++ s.deck) := by
    have h1 :
        ((p.influences.eraseIdx idx ++ [drawn]) ++ p.revealed ++ rest).Perm
          ((p.influences.eraseIdx idx ++ p.revealed) ++ (drawn :: rest)) := by
      -- erase ++ [drawn] ++ rev ++ rest  ~ erase ++ rev ++ drawn :: rest
      have hswap : ([drawn] ++ p.revealed).Perm (p.revealed ++ [drawn]) := List.perm_append_comm
      have := List.Perm.append_left (p.influences.eraseIdx idx)
        (List.Perm.append_right rest hswap)
      -- erase ++ drawn ++ rev ++ rest ~ erase ++ rev ++ drawn ++ rest
      simpa [List.append_assoc] using this
    have h2 :
        ((p.influences.eraseIdx idx ++ p.revealed) ++ (drawn :: rest)).Perm
          ((p.influences.eraseIdx idx ++ p.revealed) ++ (s.deck ++ [card])) :=
      List.Perm.append_left _ hshuf'
    have h3 :
        ((p.influences.eraseIdx idx ++ p.revealed) ++ (s.deck ++ [card])).Perm
          ((p.influences.eraseIdx idx ++ [card] ++ p.revealed) ++ s.deck) := by
      let L := p.influences.eraseIdx idx
      have hs1 : (L ++ p.revealed ++ (s.deck ++ [card])).Perm
          (L ++ p.revealed ++ ([card] ++ s.deck)) :=
        List.Perm.append_left _ List.perm_append_comm
      have hs2 : (L ++ (p.revealed ++ [card]) ++ s.deck).Perm
          (L ++ ([card] ++ p.revealed) ++ s.deck) := by
        simpa [List.append_assoc] using
          List.Perm.append_left L
            (List.Perm.append_right s.deck
              (List.perm_append_comm (l₁ := p.revealed) (l₂ := [card])))
      have := hs1.trans (by
        simpa [List.append_assoc] using hs2)
      simpa [L, List.append_assoc] using this
    have h4 :
        ((p.influences.eraseIdx idx ++ [card] ++ p.revealed) ++ s.deck).Perm
          ((p.influences ++ p.revealed) ++ s.deck) := by
      have hcardp := perm_eraseIdx_card p.influences idx card hcard
      have := List.Perm.append_right p.revealed hcardp
      simpa [List.append_assoc] using List.Perm.append_right s.deck this
    exact h1.trans (h2.trans (h3.trans h4))
  have hpending : pendingCards (applyProveReplace s claimant idx p drawn rest).phase =
      pendingCards s.phase := by
    simp [applyProveReplace]
  -- pending is unchanged; fold it into the suffix
  let pre := packedPlayers (s.players.take claimant)
  let suf := packedPlayers (s.players.drop (claimant + 1)) ++ pendingCards s.phase
  have hA : p'.influences ++ p'.revealed = (p.influences.eraseIdx idx ++ [drawn]) ++ p.revealed := by
    simp [p']
  have hblock :
      ((p'.influences ++ p'.revealed) ++ rest).Perm ((p.influences ++ p.revealed) ++ s.deck) := by
    simpa [hA, List.append_assoc] using hplayer
  have := perm_replace_block pre suf (p'.influences ++ p'.revealed) (p.influences ++ p.revealed)
    rest s.deck hblock
  simpa [pre, suf, List.append_assoc] using this

theorem packedCards_exchangeDraw_perm
    (s : GameState) (actor : Nat) (_hdeck : 2 ≤ s.deck.length)
    (hpending : pendingCards s.phase = []) :
    (packedCards (applyExchangeDraw s actor)).Perm (packedCards s) := by
  have hnew :
      packedCards (applyExchangeDraw s actor) =
        packedPlayers s.players ++ s.deck.take 2 ++ s.deck.drop 2 := by
    simp [packedCards, applyExchangeDraw, pendingCards, List.append_assoc]
  have hold :
      packedCards s = packedPlayers s.players ++ s.deck := by
    simp [packedCards, hpending]
  rw [hnew, hold]
  simp [List.take_append_drop]

theorem packedCards_exchangeReturn_perm
    (s : GameState) (actor : Nat) (p : Player) (drawn keep : List Card)
    (c1 c2 : Card) (shuffled : List Card)
    (hphase : s.phase = .awaitExchange actor drawn)
    (hp : s.players[actor]? = some p)
    (hpool : (keep ++ [c1, c2]).Perm (p.influences ++ drawn))
    (hshuf : shuffled.Perm (s.deck ++ [c1, c2])) :
    (packedCards (applyExchangeReturn s actor p keep shuffled)).Perm (packedCards s) := by
  obtain ⟨hi, hget⟩ := get_of_getElem? hp
  have hpending : pendingCards s.phase = drawn := by simp [hphase, pendingCards]
  have hnew :
      packedCards (applyExchangeReturn s actor p keep shuffled) =
        packedPlayers (s.players.take actor) ++ (keep ++ p.revealed) ++
          packedPlayers (s.players.drop (actor + 1)) ++ [] ++ shuffled := by
    simp [packedCards, applyExchangeReturn, pendingCards,
      packedPlayers_set s.players actor _ hi]
  have hold :
      packedCards s =
        packedPlayers (s.players.take actor) ++ (p.influences ++ p.revealed) ++
          packedPlayers (s.players.drop (actor + 1)) ++ drawn ++ s.deck := by
    simp [packedCards, packedPlayers_split s.players actor hi, hget, hpending]
  rw [hnew, hold]
  -- keep ++ rev ++ shuffled  ~ inf ++ rev ++ drawn ++ deck
  have hcards :
      ((keep ++ p.revealed) ++ shuffled).Perm
        ((p.influences ++ p.revealed) ++ drawn ++ s.deck) := by
    have h1 : ((keep ++ p.revealed) ++ shuffled).Perm ((keep ++ p.revealed) ++ (s.deck ++ [c1, c2])) :=
      List.Perm.append_left _ hshuf
    have h2 :
        ((keep ++ p.revealed) ++ (s.deck ++ [c1, c2])).Perm
          ((keep ++ [c1, c2] ++ p.revealed) ++ s.deck) := by
      have hs1 : (keep ++ p.revealed ++ (s.deck ++ [c1, c2])).Perm
          (keep ++ p.revealed ++ ([c1, c2] ++ s.deck)) :=
        List.Perm.append_left _ List.perm_append_comm
      have hs2 : (keep ++ (p.revealed ++ [c1, c2]) ++ s.deck).Perm
          (keep ++ ([c1, c2] ++ p.revealed) ++ s.deck) := by
        simpa [List.append_assoc] using
          List.Perm.append_left keep
            (List.Perm.append_right s.deck
              (List.perm_append_comm (l₁ := p.revealed) (l₂ := [c1, c2])))
      have := hs1.trans (by
        simpa [List.append_assoc] using hs2)
      simpa [List.append_assoc] using this
    have h3 :
        ((keep ++ [c1, c2] ++ p.revealed) ++ s.deck).Perm
          ((p.influences ++ drawn ++ p.revealed) ++ s.deck) := by
      have := List.Perm.append_right p.revealed hpool
      simpa [List.append_assoc] using List.Perm.append_right s.deck this
    have h4 :
        ((p.influences ++ drawn ++ p.revealed) ++ s.deck).Perm
          ((p.influences ++ p.revealed ++ drawn) ++ s.deck) := by
      have hswap : (drawn ++ p.revealed).Perm (p.revealed ++ drawn) := List.perm_append_comm
      have := List.Perm.append_left p.influences hswap
      simpa [List.append_assoc] using List.Perm.append_right s.deck this
    exact h1.trans (by
      simpa [List.append_assoc] using h2.trans (h3.trans h4))
  let pre := packedPlayers (s.players.take actor)
  let suf := packedPlayers (s.players.drop (actor + 1))
  have hblock :
      ((keep ++ p.revealed) ++ shuffled).Perm
        ((p.influences ++ p.revealed) ++ (drawn ++ s.deck)) := by
    simpa [List.append_assoc] using hcards
  have := perm_replace_block pre suf (keep ++ p.revealed) (p.influences ++ p.revealed)
    shuffled (drawn ++ s.deck) hblock
  simpa [pre, suf, List.append_assoc] using this

theorem packedCards_endTurn (s : GameState) (h : pendingCards s.phase = []) :
    packedCards (endTurn s) = packedCards s := by
  simp [packedCards, endTurn_players, endTurn_deck, endTurn_pending s h, h]

/-! ### Every legal step preserves the 15-card multiset -/

theorem step_packed_perm {s t : GameState} (h : Step s t) :
    (packedCards t).Perm (packedCards s) := by
  cases h with
  | phaseOnly hplayers hdeck _ hpending =>
    simp [packedCards, hplayers, hdeck, hpending]
  | endTurnStep hpending =>
    simp [packedCards_endTurn _ hpending]
  | @income actor p hphase hp _ _ =>
    have htake := packedCards_applyTake s actor p 1 hp
    have hpend : pendingCards (applyTake s actor p 1).phase = [] := by
      simp [applyTake, hphase, pendingCards]
    have hend := packedCards_endTurn (applyTake s actor p 1) hpend
    simp [hend, htake]
  | @foreignAidResolve actor p hp _ hpending =>
    have htake := packedCards_applyTake s actor p 2 hp
    have hpend : pendingCards (applyTake s actor p 2).phase = [] := by
      simpa [applyTake] using hpending
    have hend := packedCards_endTurn (applyTake s actor p 2) hpend
    simp [hend, htake]
  | @taxResolve actor p hp _ hpending =>
    have htake := packedCards_applyTake s actor p 3 hp
    have hpend : pendingCards (applyTake s actor p 3).phase = [] := by
      simpa [applyTake] using hpending
    have hend := packedCards_endTurn (applyTake s actor p 3) hpend
    simp [hend, htake]
  | @coupPay actor p _ hp _ _ =>
    simp [packedCards_applyPay s actor p coupCost hp]
  | @assassinatePay actor p _ hp _ _ _ =>
    simp [packedCards_applyPay s actor p assassinateCost hp]
  | @stealResolve thiefIdx targetIdx thief target hthief htarget hne hpending =>
    have hsteal := packedCards_applySteal s thiefIdx targetIdx thief target hthief htarget hne
    have hpend : pendingCards (applySteal s thiefIdx targetIdx thief target).phase = [] := by
      simpa [applySteal] using hpending
    have hend := packedCards_endTurn (applySteal s thiefIdx targetIdx thief target) hpend
    simp [hend, hsteal]
  | @refund actor p hp _ =>
    simp [packedCards_applyRefund s actor p hp]
  | @reveal pid idx p card hp hcard _ =>
    exact packedCards_reveal_perm s pid idx p card hp hcard
  | @proveReplace claimant idx p card drawn rest shuffled hp hcard hshuf hdrawn _ =>
    exact packedCards_prove_perm s claimant idx p card drawn rest shuffled hp hcard hshuf hdrawn
  | @exchangeDraw actor _ _ _ hdeck hpending =>
    exact packedCards_exchangeDraw_perm s actor hdeck hpending
  | @exchangeReturn actor p drawn keep c1 c2 shuffled hphase hp hpool _ hshuf =>
    have hret := packedCards_exchangeReturn_perm s actor p drawn keep c1 c2 shuffled
      hphase hp hpool hshuf
    have hpend : pendingCards (applyExchangeReturn s actor p keep shuffled).phase = [] := by
      simp [applyExchangeReturn, pendingCards]
    have hend := packedCards_endTurn (applyExchangeReturn s actor p keep shuffled) hpend
    simpa [hend] using hret

theorem step_allCards_perm {s t : GameState} (h : Step s t) :
    (allCards t).Perm (allCards s) :=
  (packedCards_perm_allCards t).symm.trans
    ((step_packed_perm h).trans (packedCards_perm_allCards s))

theorem step_card_count {s t : GameState} (hs : cardCountOK s) (h : Step s t) :
    cardCountOK t := by
  have hp := step_allCards_perm h
  calc
    totalCards t = (allCards t).length := totalCards_eq_allCards_length t
    _ = (allCards s).length := hp.length_eq
    _ = totalCards s := (totalCards_eq_allCards_length s).symm
    _ = cardCount := hs

theorem step_role_multiset {s t : GameState} (hs : roleMultisetOK s) (h : Step s t) :
    roleMultisetOK t := by
  intro r
  have hp := step_allCards_perm h
  have := roleCount_perm (r := r) hp
  simpa [roleMultisetOK, hs r] using this

theorem step_player_count {s t : GameState} (hs : playerCountOK s) (h : Step s t) :
    playerCountOK t := by
  cases h with
  | phaseOnly hplayers _ _ _ => simpa [playerCountOK, hplayers] using hs
  | endTurnStep _ => simpa [playerCountOK, endTurn_players] using hs
  | income _ _ _ _ =>
    simp [playerCountOK, endTurn_players, applyTake, List.length_set]
    exact hs
  | foreignAidResolve _ _ _ =>
    simp [playerCountOK, endTurn_players, applyTake, List.length_set]
    exact hs
  | taxResolve _ _ _ =>
    simp [playerCountOK, endTurn_players, applyTake, List.length_set]
    exact hs
  | coupPay _ _ _ _ =>
    simp [playerCountOK, applyPay, List.length_set]
    exact hs
  | assassinatePay _ _ _ _ _ =>
    simp [playerCountOK, applyPay, List.length_set]
    exact hs
  | stealResolve _ _ _ _ =>
    simp [playerCountOK, endTurn_players, applySteal, List.length_set]
    exact hs
  | refund _ _ =>
    simp [playerCountOK, applyRefund, List.length_set]
    exact hs
  | reveal _ _ _ =>
    simp [playerCountOK, applyReveal, List.length_set]
    exact hs
  | proveReplace _ _ _ _ _ =>
    simp [playerCountOK, applyProveReplace, List.length_set]
    exact hs
  | exchangeDraw _ _ _ _ =>
    simp [playerCountOK, applyExchangeDraw]
    exact hs
  | exchangeReturn _ _ _ _ _ =>
    simp [playerCountOK, endTurn_players, applyExchangeReturn, List.length_set]
    exact hs

/-! ### Coins never underflow -/

theorem coins_nonneg_set_player
    {s : GameState} {i : Nat} {p p' : Player}
    (hs : coinsNonneg s) (hp : 0 ≤ p'.coins) :
    playerCoinsNonneg { s with players := s.players.set i p' } :=
  coins_nonneg_set hs.1 hp

theorem coins_applyTake
    (s : GameState) (actor : Nat) (p : Player) (want : Int)
    (hs : coinsNonneg s) (hp : s.players[actor]? = some p) (hw : 0 ≤ want) :
    coinsNonneg (applyTake s actor p want) := by
  have hmem : p ∈ s.players := List.mem_of_getElem? hp
  have hpcoins : 0 ≤ p.coins := hs.1 p hmem
  have hbounds := take_min_bounds hs.2 hw
  constructor
  · apply coins_nonneg_set_player (p := p) (p' := { p with coins := p.coins + min want s.treasury }) hs
    exact Int.add_nonneg hpcoins hbounds.1
  · simpa [applyTake] using treasury_after_take hs.2 hw

theorem coins_applyPay
    (s : GameState) (actor : Nat) (p : Player) (cost : Int)
    (hs : coinsNonneg s) (hp : s.players[actor]? = some p)
    (hcost0 : 0 ≤ cost) (hcost : cost ≤ p.coins) :
    coinsNonneg (applyPay s actor p cost) := by
  constructor
  · apply coins_nonneg_set_player (p := p) (p' := { p with coins := p.coins - cost }) hs
    exact Int.sub_nonneg.mpr hcost
  · simpa [applyPay] using Int.add_nonneg hs.2 hcost0

theorem coins_applyRefund
    (s : GameState) (actor : Nat) (p : Player)
    (hs : coinsNonneg s) (hp : s.players[actor]? = some p)
    (htreasury : assassinateCost ≤ s.treasury) :
    coinsNonneg (applyRefund s actor p) := by
  have hmem : p ∈ s.players := List.mem_of_getElem? hp
  have hpcoins : 0 ≤ p.coins := hs.1 p hmem
  have hcost0 : 0 ≤ assassinateCost := by decide
  constructor
  · apply coins_nonneg_set_player (p := p)
      (p' := { p with coins := p.coins + assassinateCost }) hs
    exact Int.add_nonneg hpcoins hcost0
  · simpa [applyRefund] using Int.sub_nonneg.mpr htreasury

theorem min_two_coins_bounds {c : Int} (hc : 0 ≤ c) :
    0 ≤ min 2 c ∧ min 2 c ≤ c :=
  ⟨min_nonneg_of_nonneg (by decide) hc, Int.min_le_right _ _⟩

theorem coins_applySteal
    (s : GameState) (thiefIdx targetIdx : Nat) (thief target : Player)
    (hs : coinsNonneg s)
    (hthief : s.players[thiefIdx]? = some thief)
    (htarget : s.players[targetIdx]? = some target)
    (hne : thiefIdx ≠ targetIdx) :
    coinsNonneg (applySteal s thiefIdx targetIdx thief target) := by
  have hthiefMem : thief ∈ s.players := List.mem_of_getElem? hthief
  have htargetMem : target ∈ s.players := List.mem_of_getElem? htarget
  have hthiefC : 0 ≤ thief.coins := hs.1 thief hthiefMem
  have htargetC : 0 ≤ target.coins := hs.1 target htargetMem
  have hbounds := min_two_coins_bounds htargetC
  let amount := min 2 target.coins
  let target' : Player := { target with coins := target.coins - amount }
  let thief' : Player := { thief with coins := thief.coins + amount }
  let s1 : GameState := { s with players := s.players.set targetIdx target' }
  have hs1coins : playerCoinsNonneg s1 :=
    coins_nonneg_set hs.1 (Int.sub_nonneg.mpr hbounds.2)
  have hs1 : coinsNonneg s1 := ⟨hs1coins, hs.2⟩
  obtain ⟨hf, _⟩ := get_of_getElem? hthief
  have hf1 : thiefIdx < s1.players.length := by
    simpa [s1, List.length_set] using hf
  have hthief1 : s1.players[thiefIdx]? = some thief := by
    have hne' : targetIdx ≠ thiefIdx := hne.symm
    have : s1.players[thiefIdx]? = s.players[thiefIdx]? := by
      simp [s1, List.getElem?_set, hne']
    simpa [this] using hthief
  have hthief1mem : thief ∈ s1.players := List.mem_of_getElem? hthief1
  constructor
  · apply coins_nonneg_set (ps := s1.players) (i := thiefIdx) (p := thief') hs1.1
    exact Int.add_nonneg hthiefC hbounds.1
  · simpa [applySteal, s1, amount, target', thief'] using hs.2

theorem coins_set_same_coins
    (s : GameState) (i : Nat) (p p' : Player)
    (hs : coinsNonneg s) (hp : s.players[i]? = some p) (hcoins : p'.coins = p.coins) :
    coinsNonneg { s with players := s.players.set i p' } := by
  have hmem : p ∈ s.players := List.mem_of_getElem? hp
  constructor
  · apply coins_nonneg_set_player (p := p) (p' := p') hs
    simpa [hcoins] using hs.1 p hmem
  · exact hs.2

theorem coins_applyReveal
    (s : GameState) (pid idx : Nat) (p : Player) (card : Card)
    (hs : coinsNonneg s) (hp : s.players[pid]? = some p) :
    coinsNonneg (applyReveal s pid idx p card) := by
  have hmem : p ∈ s.players := List.mem_of_getElem? hp
  have hpcoins : 0 ≤ p.coins := hs.1 p hmem
  by_cases hdead : (p.influences.eraseIdx idx).length = 0
  · have hrev : revealPlayer p idx card =
        { p with
          influences := p.influences.eraseIdx idx
          revealed := p.revealed ++ [card]
          coins := 0 } := by
      simp [revealPlayer, hdead]
    have hret : coinsReturnedOnReveal p idx = p.coins := by
      simp [coinsReturnedOnReveal, hdead]
    constructor
    · apply coins_nonneg_set_player (p := p) (p' := revealPlayer p idx card) hs
      simp [hrev]
    · simp [applyReveal, hret]
      exact Int.add_nonneg hs.2 hpcoins
  · have hrev : (revealPlayer p idx card).coins = p.coins := by
      simp [revealPlayer, hdead]
    have hret : coinsReturnedOnReveal p idx = 0 := by
      simp [coinsReturnedOnReveal, hdead]
    constructor
    · apply coins_nonneg_set_player (p := p) (p' := revealPlayer p idx card) hs
      simpa [hrev] using hpcoins
    · simp [applyReveal, hret]
      exact hs.2

theorem step_coins_nonneg {s t : GameState} (hs : coinsNonneg s) (h : Step s t) :
    coinsNonneg t := by
  cases h with
  | phaseOnly hplayers _ htreasury _ =>
    constructor
    · intro p hp
      exact hs.1 p (by simpa [hplayers] using hp)
    · simpa [htreasury] using hs.2
  | endTurnStep _ =>
    exact endTurn_coins s hs
  | income _ hp _ _ =>
    exact endTurn_coins _ (coins_applyTake s _ _ 1 hs hp (by decide))
  | foreignAidResolve hp _ _ =>
    exact endTurn_coins _ (coins_applyTake s _ _ 2 hs hp (by decide))
  | taxResolve hp _ _ =>
    exact endTurn_coins _ (coins_applyTake s _ _ 3 hs hp (by decide))
  | coupPay _ hp _ hcost =>
    exact coins_applyPay s _ _ coupCost hs hp (by decide) hcost
  | assassinatePay _ hp _ _ hcost =>
    exact coins_applyPay s _ _ assassinateCost hs hp (by decide) hcost
  | stealResolve hthief htarget hne _ =>
    exact endTurn_coins _ (coins_applySteal s _ _ _ _ hs hthief htarget hne)
  | refund hp htreasury =>
    exact coins_applyRefund s _ _ hs hp htreasury
  | reveal hp _ _ =>
    exact coins_applyReveal s _ _ _ _ hs hp
  | @proveReplace claimant idx p card drawn rest shuffled hp _ _ _ _ =>
    have hcoins := coins_set_same_coins s claimant p
      { p with influences := p.influences.eraseIdx idx ++ [drawn] } hs hp rfl
    constructor
    · simpa [playerCoinsNonneg, applyProveReplace] using hcoins.1
    · simpa [applyProveReplace] using hs.2
  | exchangeDraw _ _ _ _ =>
    exact hs
  | @exchangeReturn actor p drawn keep c1 c2 shuffled _ hp _ _ _ =>
    have hcoins := coins_set_same_coins s actor p { p with influences := keep } hs hp rfl
    have hret : coinsNonneg (applyExchangeReturn s actor p keep shuffled) :=
      ⟨by simpa [playerCoinsNonneg, applyExchangeReturn] using hcoins.1,
        by simpa [applyExchangeReturn] using hs.2⟩
    exact endTurn_coins _ hret

/-! ### Live influences never increase -/

theorem live_set_le
    (s : GameState) (i : Nat) (p p' : Player)
    (hp : s.players[i]? = some p)
    (hle : p'.influences.length ≤ p.influences.length) :
    liveInfluenceCount { s with players := s.players.set i p' } ≤ liveInfluenceCount s := by
  obtain ⟨hi, hget⟩ := get_of_getElem? hp
  have hle' : p'.influences.length ≤ s.players[i].influences.length := by
    simpa [hget] using hle
  simpa [liveInfluenceCount] using live_sum_set_le hi hle'

theorem live_set_eq
    (s : GameState) (i : Nat) (p p' : Player)
    (hp : s.players[i]? = some p)
    (heq : p'.influences.length = p.influences.length) :
    liveInfluenceCount { s with players := s.players.set i p' } = liveInfluenceCount s := by
  obtain ⟨hi, hget⟩ := get_of_getElem? hp
  have heq' : p'.influences.length = s.players[i].influences.length := by
    simpa [hget] using heq
  simpa [liveInfluenceCount] using live_sum_set_eq hi heq'

theorem reveal_length_le (p : Player) (idx : Nat) (card : Card)
    (hcard : p.influences[idx]? = some card) :
    (revealPlayer p idx card).influences.length ≤ p.influences.length := by
  have hi : idx < p.influences.length := (List.getElem?_eq_some_iff.mp hcard).1
  have hlen : (revealPlayer p idx card).influences.length = p.influences.length - 1 := by
    unfold revealPlayer
    split <;> simp [List.length_eraseIdx_of_lt hi]
  omega

theorem prove_length_eq (p : Player) (idx : Nat) (card drawn : Card)
    (hcard : p.influences[idx]? = some card) :
    (p.influences.eraseIdx idx ++ [drawn]).length = p.influences.length := by
  have hi : idx < p.influences.length := (List.getElem?_eq_some_iff.mp hcard).1
  simp [List.length_eraseIdx_of_lt hi]
  omega

theorem live_eq_of_players {s t : GameState} (h : t.players = s.players) :
    liveInfluenceCount t = liveInfluenceCount s := by
  simp [liveInfluenceCount, h]

theorem live_coins_only
    (s : GameState) (i : Nat) (p p' : Player)
    (hp : s.players[i]? = some p)
    (hinf : p'.influences = p.influences) :
    liveInfluenceCount { s with players := s.players.set i p' } = liveInfluenceCount s :=
  live_set_eq s i p p' hp (by simp [hinf])

theorem step_live_le {s t : GameState} (h : Step s t) :
    liveInfluenceCount t ≤ liveInfluenceCount s := by
  cases h with
  | phaseOnly hplayers _ _ _ =>
    simp [liveInfluenceCount, hplayers]
  | endTurnStep _ =>
    simp [endTurn_live]
  | @income actor p _ hp _ _ =>
    have htake := live_coins_only s actor p { p with coins := p.coins + min 1 s.treasury } hp rfl
    have htake' : liveInfluenceCount (applyTake s actor p 1) = liveInfluenceCount s := by
      simpa [liveInfluenceCount, applyTake] using htake
    have : liveInfluenceCount (endTurn (applyTake s actor p 1)) = liveInfluenceCount s :=
      (endTurn_live _).trans htake'
    exact Nat.le_of_eq this
  | @foreignAidResolve actor p hp _ _ =>
    have htake := live_coins_only s actor p { p with coins := p.coins + min 2 s.treasury } hp rfl
    have htake' : liveInfluenceCount (applyTake s actor p 2) = liveInfluenceCount s := by
      simpa [liveInfluenceCount, applyTake] using htake
    have : liveInfluenceCount (endTurn (applyTake s actor p 2)) = liveInfluenceCount s :=
      (endTurn_live _).trans htake'
    exact Nat.le_of_eq this
  | @taxResolve actor p hp _ _ =>
    have htake := live_coins_only s actor p { p with coins := p.coins + min 3 s.treasury } hp rfl
    have htake' : liveInfluenceCount (applyTake s actor p 3) = liveInfluenceCount s := by
      simpa [liveInfluenceCount, applyTake] using htake
    have : liveInfluenceCount (endTurn (applyTake s actor p 3)) = liveInfluenceCount s :=
      (endTurn_live _).trans htake'
    exact Nat.le_of_eq this
  | @coupPay actor p _ hp _ _ =>
    have hpay := live_coins_only s actor p { p with coins := p.coins - coupCost } hp rfl
    have : liveInfluenceCount (applyPay s actor p coupCost) = liveInfluenceCount s := by
      simpa [liveInfluenceCount, applyPay] using hpay
    exact Nat.le_of_eq this
  | @assassinatePay actor p _ hp _ _ _ =>
    have hpay := live_coins_only s actor p { p with coins := p.coins - assassinateCost } hp rfl
    have : liveInfluenceCount (applyPay s actor p assassinateCost) = liveInfluenceCount s := by
      simpa [liveInfluenceCount, applyPay] using hpay
    exact Nat.le_of_eq this
  | @stealResolve thiefIdx targetIdx thief target hthief htarget hne _ =>
    let amount := min 2 target.coins
    let s1 : GameState :=
      { s with players := s.players.set targetIdx { target with coins := target.coins - amount } }
    have h1 := live_coins_only s targetIdx target
      { target with coins := target.coins - amount } htarget rfl
    have hthief1 : s1.players[thiefIdx]? = some thief := by
      have : s1.players[thiefIdx]? = s.players[thiefIdx]? := by
        simp [s1, List.getElem?_set, Ne.symm hne]
      simpa [this] using hthief
    have h2 := live_coins_only s1 thiefIdx thief
      { thief with coins := thief.coins + amount } hthief1 rfl
    have hsteal : liveInfluenceCount (applySteal s thiefIdx targetIdx thief target) =
        liveInfluenceCount s := by
      simpa [applySteal, s1, amount] using h2.trans h1
    have : liveInfluenceCount (endTurn (applySteal s thiefIdx targetIdx thief target)) =
        liveInfluenceCount s := by
      simpa [endTurn_live] using hsteal
    exact Nat.le_of_eq this
  | @refund actor p hp _ =>
    have href := live_coins_only s actor p { p with coins := p.coins + assassinateCost } hp rfl
    have : liveInfluenceCount (applyRefund s actor p) = liveInfluenceCount s := by
      simpa [liveInfluenceCount, applyRefund] using href
    exact Nat.le_of_eq this
  | @reveal pid idx p card hp hcard _ =>
    have hle := reveal_length_le p idx card hcard
    have hrev := live_set_le s pid p (revealPlayer p idx card) hp hle
    have : liveInfluenceCount (applyReveal s pid idx p card) ≤ liveInfluenceCount s := by
      simpa [liveInfluenceCount, applyReveal] using hrev
    exact this
  | @proveReplace claimant idx p card drawn rest shuffled hp hcard _ _ _ =>
    have heq := prove_length_eq p idx card drawn hcard
    have hpr := live_set_eq s claimant p
      { p with influences := p.influences.eraseIdx idx ++ [drawn] } hp heq
    have : liveInfluenceCount (applyProveReplace s claimant idx p drawn rest) =
        liveInfluenceCount s := by
      simpa [liveInfluenceCount, applyProveReplace] using hpr
    exact Nat.le_of_eq this
  | exchangeDraw _ _ _ _ =>
    simp [liveInfluenceCount, applyExchangeDraw]
  | @exchangeReturn actor p drawn keep c1 c2 shuffled _ hp _ hkeep _ =>
    have hset := live_set_eq s actor p { p with influences := keep } hp hkeep
    have hret : liveInfluenceCount (applyExchangeReturn s actor p keep shuffled) =
        liveInfluenceCount s := by
      simpa [liveInfluenceCount, applyExchangeReturn] using hset
    have : liveInfluenceCount (endTurn (applyExchangeReturn s actor p keep shuffled)) =
        liveInfluenceCount s := by
      simpa [endTurn_live] using hret
    exact Nat.le_of_eq this

/-! ### Reachable states -/

theorem reachable_invariants {s : GameState} (h : Reachable s) :
    playerCountOK s ∧ cardCountOK s ∧ roleMultisetOK s ∧ coinsNonneg s := by
  induction h with
  | init hinit =>
    exact ⟨initial_player_count hinit, initial_card_count hinit,
      initial_role_multiset hinit, initial_coins_nonneg hinit⟩
  | step _ hstep ih =>
    exact ⟨step_player_count ih.1 hstep, step_card_count ih.2.1 hstep,
      step_role_multiset ih.2.2.1 hstep, step_coins_nonneg ih.2.2.2 hstep⟩

/-- For every reachable 2–6 player state, after any number of turns,
    hands (live influences plus pending Exchange draws) + revealed + Court deck = 15. -/
theorem card_count_preserved {s : GameState} (h : Reachable s) :
    2 ≤ s.players.length ∧ s.players.length ≤ 6 ∧
      (handCards s).length + (revealedCards s).length + s.deck.length = 15 := by
  have hi := reachable_invariants h
  refine ⟨hi.1.1, hi.1.2, ?_⟩
  simpa [cardCountOK, totalCards, cardCount] using hi.2.1

/-- Exact count of each role remains 3 across every reachable state. -/
theorem role_multiset_preserved {s : GameState} (h : Reachable s) :
    ∀ r : Role, roleCount r (allCards s) = 3 := by
  intro r
  simpa [roleMultisetOK, copiesPerRole] using (reachable_invariants h).2.2.1 r

/-- Coins never underflow below 0 in any reachable state. -/
theorem coins_nonneg_preserved {s : GameState} (h : Reachable s) :
    (∀ p ∈ s.players, 0 ≤ p.coins) ∧ 0 ≤ s.treasury :=
  (reachable_invariants h).2.2.2

/-- Total unrevealed influences never increase across a legal step. -/
theorem alive_influence_monotone {s t : GameState}
    (_hs : Reachable s) (hstep : Step s t) :
    liveInfluenceCount t ≤ liveInfluenceCount s :=
  step_live_le hstep

/-- Role multiset is preserved by draw, reveal, challenge-replacement, and Exchange. -/
theorem role_multiset_preserved_step {s t : GameState}
    (hs : Reachable s) (hstep : Step s t) :
    ∀ r : Role, roleCount r (allCards t) = roleCount r (allCards s) := by
  intro r
  have ht := role_multiset_preserved (Reachable.step hs hstep) r
  have hs' := role_multiset_preserved hs r
  simp [ht, hs']

end Coup
