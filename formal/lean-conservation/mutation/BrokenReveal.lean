/-
  Mutation test: a deliberately broken reveal drops the lost influence
  instead of moving it onto the revealed pile.

  The real engine transition `applyReveal` preserves `totalCards`.
  This file repeats that conservation claim for the broken update.
  Lean must reject the proof. `test/mutation.sh` checks the failure.
-/

import CoupConservation

open Coup

/-- Broken transition: erase a live influence and do not place it anywhere. -/
def brokenReveal (s : GameState) (pid idx : Nat) (p : Player) : GameState :=
  { s with
    players := s.players.set pid { p with influences := p.influences.eraseIdx idx } }

/--
  Attempted conservation theorem for the broken reveal.
  The analogous statement for `applyReveal` is true; this one is not.
-/
theorem broken_reveal_preserves_card_count
    (s : GameState) (pid idx : Nat) (p : Player)
    (hp : s.players[pid]? = some p)
    (hidx : idx < p.influences.length)
    (hpending : pendingCards s.phase = [])
    (hcount : totalCards s = 15) :
    totalCards (brokenReveal s pid idx p) = 15 := by
  -- If the card were moved to `revealed`, lengths would match.
  -- Dropping it makes `totalCards` strictly smaller, so this cannot close.
  have hlen_erase : (p.influences.eraseIdx idx).length = p.influences.length - 1 :=
    List.length_eraseIdx_of_lt hidx
  simp [totalCards, handCards, revealedCards, brokenReveal, hpending] at hcount ⊢
  -- Remaining goal equates a strictly smaller influence total with 15.
  omega
