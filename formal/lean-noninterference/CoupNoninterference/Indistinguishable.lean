/-
  Public agreement and secret indistinguishability.

  Two states are indistinguishable to a viewer when they agree on every
  public field and on that viewer's own hidden cards. For a seated player
  those hidden cards are the viewer's face-down influences, plus the
  Ambassador exchange buffer when the viewer is the exchanging actor.
  A spectator has no private cards, so public agreement is enough.
-/

import CoupNoninterference.Project

set_option autoImplicit false

namespace Coup

def playerPublicEq (p1 p2 : PlayerState) : Prop :=
  p1.id = p2.id ∧
  p1.coins = p2.coins ∧
  p1.influences.length = p2.influences.length ∧
  p1.revealed = p2.revealed

def PlayersPublicEq : List PlayerState → List PlayerState → Prop
  | [], [] => True
  | p1 :: ps1, p2 :: ps2 => playerPublicEq p1 p2 ∧ PlayersPublicEq ps1 ps2
  | _, _ => False

/-- Public phase equality: Exchange draws contribute only their count. -/
def PublicPhaseEq (p1 p2 : Phase) : Prop :=
  match p1, p2 with
  | .awaitExchange a1 d1, .awaitExchange a2 d2 =>
      a1 = a2 ∧ d1.length = d2.length
  | .awaitExchange _ _, _ => False
  | _, .awaitExchange _ _ => False
  | x, y => x = y

def PublicAgree (s1 s2 : GameState) : Prop :=
  PlayersPublicEq s1.players s2.players ∧
  s1.deck.length = s2.deck.length ∧
  s1.treasury = s2.treasury ∧
  s1.bank = s2.bank ∧
  PublicPhaseEq s1.phase s2.phase ∧
  s1.actor = s2.actor ∧
  s1.turn = s2.turn

/--
  Own hidden cards agree. Every player record whose id is the viewer's seat
  must carry the same face-down influences, matching `projectPlayer`'s
  `player.id === viewer` test. Spectators own nothing.
-/
def PlayersOwnAgree (viewer : Viewer) : List PlayerState → List PlayerState → Prop
  | [], [] => True
  | p1 :: ps1, p2 :: ps2 =>
      (viewerOwns viewer p1.id = true → p1.influences = p2.influences) ∧
      PlayersOwnAgree viewer ps1 ps2
  | _, _ => False

def exchangeBuffer (state : GameState) (seat : Seat) : Option (List Card) :=
  match state.phase with
  | .awaitExchange actor drawn =>
      if actor == seat then some drawn else none
  | _ => none

def ExchangeBufferAgree (viewer : Viewer) (s1 s2 : GameState) : Prop :=
  match viewer with
  | .Spectator => True
  | .Player seat => exchangeBuffer s1 seat = exchangeBuffer s2 seat

def OwnSecretsAgree (viewer : Viewer) (s1 s2 : GameState) : Prop :=
  PlayersOwnAgree viewer s1.players s2.players ∧
  ExchangeBufferAgree viewer s1 s2

/--
  `SecretIndistinguishable v s1 s2` holds when `s1` and `s2` agree on public
  state and on `v`'s own hidden cards (and the Ambassador exchange buffer
  when `v` is the exchanging actor).
-/
def SecretIndistinguishable (viewer : Viewer) (s1 s2 : GameState) : Prop :=
  PublicAgree s1 s2 ∧ OwnSecretsAgree viewer s1 s2

def outsideActiveExchange (state : GameState) : Prop :=
  state.phase.isAwaitExchange = false

end Coup
