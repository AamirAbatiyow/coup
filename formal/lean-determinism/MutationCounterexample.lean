import CoupDeterminism.Reducer

/-!
Kernel-checked witness that a reducer which ignores `commandId` dedup is not
idempotent. After a full round, the original Income is legal again, so
re-applying the same envelope changes the board. `MutationBroken.lean` is the
companion file that must fail to prove the idempotency theorem.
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

def demoCfg : SeedConfig := {
  seed := 1
  playerIds := ["P1", "P2", "P3"]
  startingPlayerId := some "P1"
}

def env (id player : String) : Envelope := {
  commandId := id
  playerId := player
  command := .income
}

def coinsOf (s : ReducerState) (id : String) : Nat :=
  match s.game.players.find? (·.id == id) with
  | some p => p.coins
  | none => 0

def afterRound? : Option ReducerState :=
  match seed demoCfg with
  | none => none
  | some s0 =>
    let s1 := (applyCommand s0 (env "c1" "P1")).1
    let s2 := (applyCommand s1 (env "c2" "P2")).1
    some (applyCommand s2 (env "c3" "P3")).1

def replayedDuplicate? : Option ReducerState :=
  afterRound?.map fun s => (applyCommandBroken s (env "c1" "P1")).1

def afterRoundCoins : Nat :=
  match afterRound? with
  | some s => coinsOf s "P1"
  | none => 0

def replayedDuplicateCoins : Nat :=
  match replayedDuplicate? with
  | some s => coinsOf s "P1"
  | none => 0

#reduce afterRoundCoins
#reduce replayedDuplicateCoins

theorem after_round_coins : afterRoundCoins = 3 := by
  cbv

theorem replayed_duplicate_coins : replayedDuplicateCoins = 4 := by
  cbv

theorem broken_duplicate_changes_coins :
    afterRoundCoins ≠ replayedDuplicateCoins := by
  rw [after_round_coins, replayed_duplicate_coins]
  decide

#eval (afterRoundCoins, replayedDuplicateCoins)

end Coup.Mutation
