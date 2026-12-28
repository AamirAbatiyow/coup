import CoupDeterminism.Reducer

/-!
Machine-checked determinism, replay, idempotency, and rejection theorems.
No proof placeholders, no compiled evaluation, no custom axioms.
-/

namespace Coup

/-- Same state and same command produce identical next state and emitted events. -/
theorem reducer_deterministic
    (s1 s2 : ReducerState) (e1 e2 : Envelope)
    (hs : s1 = s2) (he : e1 = e2) :
    applyCommand s1 e1 = applyCommand s2 e2 := by
  cases hs
  cases he
  rfl

theorem apply_deterministic
    (g1 g2 : GameState) (p1 p2 : String) (c1 c2 : Command) (r1 r2 : Rng)
    (hg : g1 = g2) (hp : p1 = p2) (hc : c1 = c2) (hr : r1 = r2) :
    apply g1 p1 c1 r1 = apply g2 p2 c2 r2 := by
  cases hg
  cases hp
  cases hc
  cases hr
  rfl

theorem applyCommand_duplicate
    (s : ReducerState) (e : Envelope)
    (h : seenContains s.seen e.commandId = true) :
    applyCommand s e = (s, .duplicate) := by
  simp [applyCommand, h]

/-- Applying an already-seen `commandId` leaves the reducer state completely unchanged. -/
theorem duplicate_command_idempotent
    (s : ReducerState) (e : Envelope)
    (h : seenContains s.seen e.commandId = true) :
    (applyCommand s e).1 = s ∧ emittedEvents (applyCommand s e).2 = [] := by
  have hdup := applyCommand_duplicate s e h
  simp [hdup, emittedEvents]

theorem applyCommand_rejected
    (s : ReducerState) (e : Envelope) (code : ErrorCode)
    (hseen : seenContains s.seen e.commandId = false)
    (happly : apply s.game e.playerId e.command s.rng = .err code) :
    applyCommand s e = (s, .rejected code) := by
  simp [applyCommand, hseen, happly]

/--
Any invalid command leaves game, RNG, seen-set, and log unchanged.
The `commandId` is not consumed, so a later retry is not treated as a duplicate.
-/
theorem rejected_command_preserves_state
    (s : ReducerState) (e : Envelope) (code : ErrorCode)
    (hseen : seenContains s.seen e.commandId = false)
    (happly : apply s.game e.playerId e.command s.rng = .err code) :
    (applyCommand s e).1 = s ∧
      (applyCommand s e).1.game = s.game ∧
      (applyCommand s e).1.rng = s.rng ∧
      (applyCommand s e).1.seen = s.seen ∧
      (applyCommand s e).1.log = s.log ∧
      seenContains (applyCommand s e).1.seen e.commandId = false := by
  have hrej := applyCommand_rejected s e code hseen happly
  simp [hrej, hseen]

theorem applyCommand_accepted
    (s : ReducerState) (e : Envelope) (game : GameState) (rng : Rng)
    (hseen : seenContains s.seen e.commandId = false)
    (happly : apply s.game e.playerId e.command s.rng = .ok game rng) :
    applyCommand s e =
      ({ s with
          game := game
          rng := rng
          seen := s.seen ++ [e.commandId]
          log := s.log ++ [e] },
        .accepted e) := by
  simp [applyCommand, hseen, happly]

theorem runCommands_nil (s : ReducerState) : runCommands s [] = s :=
  rfl

theorem runCommands_cons (s : ReducerState) (e : Envelope) (es : List Envelope) :
    runCommands s (e :: es) = runCommands (applyCommand s e).1 es :=
  rfl

theorem replayLog_nil (s : ReducerState) : replayLog s [] = s :=
  rfl

theorem replayLog_cons (s : ReducerState) (e : Envelope) (es : List Envelope) :
    replayLog s (e :: es) = replayLog (applyCommand s e).1 es :=
  rfl

theorem applyCommand_log_prefix (s : ReducerState) (e : Envelope) :
    (applyCommand s e).1.log.take s.log.length = s.log := by
  unfold applyCommand
  split
  · simp
  · split
    · simp
    · simp

theorem take_append_left {α : Type} (xs ys : List α) :
    (xs ++ ys).take xs.length = xs := by
  simp

theorem runCommands_log_prefix (s : ReducerState) (cmds : List Envelope) :
    (runCommands s cmds).log.take s.log.length = s.log := by
  induction cmds generalizing s with
  | nil =>
    simp [runCommands]
  | cons e rest ih =>
    have hstep := applyCommand_log_prefix s e
    have hlen : s.log.length ≤ (applyCommand s e).1.log.length := by
      cases hdup : seenContains s.seen e.commandId with
      | true =>
        simp [applyCommand, hdup]
      | false =>
        cases happly : apply s.game e.playerId e.command s.rng with
        | err code =>
          simp [applyCommand, hdup, happly]
        | ok game rng =>
          simp [applyCommand, hdup, happly]
    have ih' := ih (applyCommand s e).1
    calc
      (runCommands s (e :: rest)).log.take s.log.length
          = (runCommands (applyCommand s e).1 rest).log.take s.log.length := by
            simp [runCommands]
      _ = ((runCommands (applyCommand s e).1 rest).log.take
              (applyCommand s e).1.log.length).take s.log.length := by
            rw [List.take_take, Nat.min_eq_left hlen]
      _ = ((applyCommand s e).1.log).take s.log.length := by
            simp [ih']
      _ = s.log := hstep

theorem accepted_log_suffix (s : ReducerState) (cmds : List Envelope) :
    (runCommands s cmds).log =
      s.log ++ (runCommands s cmds).log.drop s.log.length := by
  have hpref := runCommands_log_prefix s cmds
  calc
    (runCommands s cmds).log
        = (runCommands s cmds).log.take s.log.length ++
            (runCommands s cmds).log.drop s.log.length :=
          (List.take_append_drop _ _).symm
    _ = s.log ++ (runCommands s cmds).log.drop s.log.length := by
          simp [hpref]

/--
Replaying the newly recorded suffix of the event log reconstructs the live state.
-/
theorem replay_run_suffix
    (s : ReducerState) (cmds : List Envelope) :
    replayLog s ((runCommands s cmds).log.drop s.log.length) =
      runCommands s cmds := by
  induction cmds generalizing s with
  | nil =>
    simp [runCommands, replayLog]
  | cons e rest ih =>
    cases hcontains : seenContains s.seen e.commandId with
    | true =>
      have hdup := applyCommand_duplicate s e hcontains
      have hrun : runCommands s (e :: rest) = runCommands s rest := by
        simp [runCommands, hdup]
      simpa [hrun] using ih s
    | false =>
      cases happly : apply s.game e.playerId e.command s.rng with
      | err code =>
        have hrej := applyCommand_rejected s e code hcontains happly
        have hrun : runCommands s (e :: rest) = runCommands s rest := by
          simp [runCommands, hrej]
        simpa [hrun] using ih s
      | ok game rng =>
        let s' : ReducerState := (applyCommand s e).1
        have hacc := applyCommand_accepted s e game rng hcontains happly
        have hs' : s' =
            { s with
              game := game
              rng := rng
              seen := s.seen ++ [e.commandId]
              log := s.log ++ [e] } := by
          simp [s', hacc]
        have hrun : runCommands s (e :: rest) = runCommands s' rest := by
          simp [runCommands, s']
        have hdrop :
            (runCommands s (e :: rest)).log.drop s.log.length =
              e :: (runCommands s' rest).log.drop s'.log.length := by
          rw [hrun, accepted_log_suffix s' rest, hs']
          simp [List.append_assoc]
        have hreplay :
            replayLog s (e :: (runCommands s' rest).log.drop s'.log.length) =
              replayLog s' ((runCommands s' rest).log.drop s'.log.length) := by
          have hacc' : applyCommand s e = (s', .accepted e) := by
            simp [s', hacc]
          simp [replayLog, runCommands, hacc']
        have ih' := ih s'
        calc
          replayLog s ((runCommands s (e :: rest)).log.drop s.log.length)
              = replayLog s
                  (e :: (runCommands s' rest).log.drop s'.log.length) := by
                simp [hdrop]
          _ = replayLog s'
                ((runCommands s' rest).log.drop s'.log.length) :=
                hreplay
          _ = runCommands s' rest := ih'
          _ = runCommands s (e :: rest) := hrun.symm

theorem seed_log_empty
    (cfg : SeedConfig) (initial : ReducerState)
    (hseed : seed cfg = some initial) :
    initial.log = [] ∧ initial.seen = [] := by
  unfold seed at hseed
  cases hcg : createGame cfg.playerIds cfg.seed cfg.startingPlayerId cfg.bank with
  | none =>
    simp [hcg] at hseed
  | some pair =>
    simp [hcg] at hseed
    cases hseed
    simp

/--
Replaying the recorded event log from the initial seed reproduces the exact
final reducer state, including game, PRNG counter, seen-set, and log.
-/
theorem replay_equivalence
    (cfg : SeedConfig) (initial : ReducerState) (commands : List Envelope)
    (hseed : seed cfg = some initial) :
    replayLog initial (runCommands initial commands).log =
      runCommands initial commands := by
  have hlog := (seed_log_empty cfg initial hseed).1
  have hdrop : (runCommands initial commands).log.drop initial.log.length =
      (runCommands initial commands).log := by
    simp [hlog]
  simpa [hdrop] using replay_run_suffix initial commands

/-- Replay is bit-for-bit: the canonical encodings of both states are identical. -/
theorem replay_equivalence_bit_for_bit
    (cfg : SeedConfig) (initial : ReducerState) (commands : List Envelope)
    (hseed : seed cfg = some initial) :
    (replayLog initial (runCommands initial commands).log).canonical =
      (runCommands initial commands).canonical := by
  simp [replay_equivalence cfg initial commands hseed]

end Coup
