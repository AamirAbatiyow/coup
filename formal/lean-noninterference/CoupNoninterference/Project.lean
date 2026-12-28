/-
  Client-state projection.

  Player seats follow `projectStateForPlayer` in
  `packages/coup-engine/src/project.ts` exactly:
  * a seat sees its own face-down cards
  * every other seat's face-down cards are `{ visibility: "hidden" }`
  * the Court deck is reduced to `deckCount`
  * Exchange draws are visible only to the exchanging actor

  Spectators follow `buildSnapshot(..., "spectator")` in
  `src/shared/snapshot.ts`: no owned seat, so every face-down card and
  every Exchange draw is hidden. Public coins, revealed cards, counts,
  and phase metadata remain visible.
-/

import CoupNoninterference.Types

set_option autoImplicit false

namespace Coup

def visibleCard (card : Card) : ProjectedCard :=
  .visible card.id card.role

def hiddenCard : ProjectedCard :=
  .hidden

/-- True when `viewer` is the seated player `playerId`. Spectators own no seat. -/
def viewerOwns (viewer : Viewer) (playerId : Seat) : Bool :=
  match viewer with
  | .Player seat => seat == playerId
  | .Spectator => false

def projectInfluence (own : Bool) (card : Card) : ProjectedCard :=
  if own then visibleCard card else hiddenCard

def projectPlayer (viewer : Viewer) (player : PlayerState) : ProjectedPlayer :=
  let own := viewerOwns viewer player.id
  { id := player.id
    coins := player.coins
    influenceCount := player.influences.length
    influences := player.influences.map (projectInfluence own)
    revealed := player.revealed
    eliminated := !(isAlive player) }

def liftPublicPhase : Phase → ProjectedPhase
  | .awaitAction actor => .awaitAction actor
  | .awaitActionChallenge actor action claimedRole pending =>
      .awaitActionChallenge actor action claimedRole pending
  | .awaitProve claimant challenger claimedRole source action actor =>
      .awaitProve claimant challenger claimedRole source action actor
  | .awaitBlock actor action pending =>
      .awaitBlock actor action pending
  | .awaitBlockChallenge actor action blocker claimedRole pending =>
      .awaitBlockChallenge actor action blocker claimedRole pending
  | .awaitLoseInfluence actor player thenCont =>
      .awaitLoseInfluence actor player thenCont
  | .awaitExchange actor drawn =>
      .awaitExchange actor (drawn.map (fun _ => hiddenCard)) drawn.length
  | .gameOver winner => .gameOver winner

def seesExchangeDraws (viewer : Viewer) (actor : Seat) : Bool :=
  match viewer with
  | .Player seat => seat == actor
  | .Spectator => false

def projectPhase (state : GameState) (viewer : Viewer) : ProjectedPhase :=
  match state.phase with
  | .awaitExchange actor drawn =>
      let reveal := seesExchangeDraws viewer actor
      .awaitExchange actor (drawn.map (projectInfluence reveal)) drawn.length
  | phase => liftPublicPhase phase

/--
  `project s v` is the client view of `s` for viewer `v`.
  Argument order matches the Lean statement `project (s : GameState) (v : Viewer)`.
-/
def project (state : GameState) (viewer : Viewer) : ClientView :=
  { players := state.players.map (projectPlayer viewer)
    deckCount := state.deck.length
    treasury := state.treasury
    bank := state.bank
    phase := projectPhase state viewer
    actor := state.actor
    turn := state.turn }

def withDeck (state : GameState) (deck : List Card) : GameState :=
  { state with deck := deck }

end Coup
