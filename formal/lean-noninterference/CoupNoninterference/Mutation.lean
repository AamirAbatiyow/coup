/-
  Mutation: leak even one opponent face-down card.

  `projectLeak` is identical to `project` except that every opponent's first
  influence, when present, is shown face-up. The witness below proves that
  this leaky projector is *not* non-interfering: two states that are
  `SecretIndistinguishable` for seat A still produce different leaked views.

  `scripts/mutation.sh` also patches `project` itself and checks that
  `projection_noninterference` then fails to compile.
-/

import CoupNoninterference.Theorems

set_option autoImplicit false

namespace Coup

def leakFirstOpponent (own : Bool) : List Card → List ProjectedCard
  | [] => []
  | c :: cs =>
      if own then
        visibleCard c :: cs.map visibleCard
      else
        visibleCard c :: cs.map (fun _ => hiddenCard)

def projectPlayerLeak (viewer : Viewer) (player : PlayerState) : ProjectedPlayer :=
  let own := viewerOwns viewer player.id
  { id := player.id
    coins := player.coins
    influenceCount := player.influences.length
    influences := leakFirstOpponent own player.influences
    revealed := player.revealed
    eliminated := !(isAlive player) }

def projectLeak (state : GameState) (viewer : Viewer) : ClientView :=
  { players := state.players.map (projectPlayerLeak viewer)
    deckCount := state.deck.length
    treasury := state.treasury
    bank := state.bank
    phase := projectPhase state viewer
    actor := state.actor
    turn := state.turn }

def card (id : String) (role : Role) : Card := { id := id, role := role }

def mutationPlayerA : PlayerState :=
  { id := "A"
    coins := 2
    influences := [card "card-0" .duke, card "card-1" .assassin]
    revealed := [] }

def mutationPlayerB1 : PlayerState :=
  { id := "B"
    coins := 2
    influences := [card "card-2" .captain, card "card-3" .contessa]
    revealed := [] }

def mutationPlayerB2 : PlayerState :=
  { id := "B"
    coins := 2
    influences := [card "card-8" .ambassador, card "card-9" .duke]
    revealed := [] }

def mutationDeck1 : List Card :=
  [ card "card-4" .duke
  , card "card-5" .assassin
  , card "card-6" .assassin
  , card "card-7" .captain
  , card "card-10" .captain
  , card "card-11" .ambassador
  , card "card-12" .ambassador
  , card "card-13" .contessa
  , card "card-14" .contessa
  ]

def mutationDeck2 : List Card :=
  [ card "card-4" .duke
  , card "card-5" .assassin
  , card "card-6" .assassin
  , card "card-7" .captain
  , card "card-2" .captain
  , card "card-3" .contessa
  , card "card-12" .ambassador
  , card "card-13" .contessa
  , card "card-14" .contessa
  ]

def mutationState1 : GameState :=
  { players := [mutationPlayerA, mutationPlayerB1]
    deck := mutationDeck1
    treasury := 46
    bank := 50
    phase := .awaitAction "A"
    actor := "A"
    turn := 1 }

def mutationState2 : GameState :=
  { players := [mutationPlayerA, mutationPlayerB2]
    deck := mutationDeck2
    treasury := 46
    bank := 50
    phase := .awaitAction "A"
    actor := "A"
    turn := 1 }

theorem mutation_states_indistinguishable_for_A :
    SecretIndistinguishable (.Player "A") mutationState1 mutationState2 := by
  simp [SecretIndistinguishable, PublicAgree, OwnSecretsAgree, PlayersPublicEq,
    PlayersOwnAgree, playerPublicEq, PublicPhaseEq, ExchangeBufferAgree,
    exchangeBuffer, mutationState1, mutationState2, mutationPlayerA,
    mutationPlayerB1, mutationPlayerB2, mutationDeck1, mutationDeck2,
    viewerOwns, card]

theorem honest_projection_hides_mutation :
    project mutationState1 (.Player "A") = project mutationState2 (.Player "A") :=
  projection_noninterference (.Player "A") mutationState1 mutationState2
    mutation_states_indistinguishable_for_A

theorem leak_projection_distinguishes_mutation :
    projectLeak mutationState1 (.Player "A") ≠
      projectLeak mutationState2 (.Player "A") := by
  decide

/-- Leaking one opponent card breaks non-interference. -/
theorem mutation_breaks_noninterference :
    SecretIndistinguishable (.Player "A") mutationState1 mutationState2 ∧
    project mutationState1 (.Player "A") = project mutationState2 (.Player "A") ∧
    projectLeak mutationState1 (.Player "A") ≠
      projectLeak mutationState2 (.Player "A") :=
  ⟨ mutation_states_indistinguishable_for_A
  , honest_projection_hides_mutation
  , leak_projection_distinguishes_mutation ⟩

end Coup
