import CoupDeterminism.Reducer

/-!
Broken reducer used only for the mutation check.
It ignores the `commandId` deduplication set, so a duplicate accepted command
is applied again. The idempotency theorem is therefore false.
-/

namespace Coup.Mutation

open Coup

def applyCommandBroken (state : ReducerState) (envelope : Envelope) :
    ReducerState × Outcome :=
  match apply state.game envelope.playerId envelope.command state.rng with
  | .err code => (state, .rejected code)
  | .ok game rng =>
    ({ state with
        game := game
        rng := rng
        seen := state.seen ++ [envelope.commandId]
        log := state.log ++ [envelope] },
      .accepted envelope)

/--
This is the mutated copy of `duplicate_command_idempotent`.
`run.sh` requires this theorem to fail to compile.
-/
theorem duplicate_command_idempotent_broken
    (s : ReducerState) (e : Envelope)
    (_h : seenContains s.seen e.commandId = true) :
    (applyCommandBroken s e).1 = s := by
  simp [applyCommandBroken]

end Coup.Mutation
