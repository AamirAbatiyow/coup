import CoupDeterminism.CreateGame

/-!
Event-sourced command reducer.

This is the certified API named in the verification task:
`seed`, `applyCommand`, `replayLog`, the `commandId` deduplication set, and PRNG state.

Semantics, matching the live table's duplicate-command rule:
* A previously seen `commandId` is a no-op: state, RNG, seen-set, and log stay put.
* A rejected command leaves game, RNG, seen-set, and log unchanged, so the
  `commandId` is not consumed.
* An accepted command records the `commandId`, appends the envelope to the log,
  and commits the engine transition, including any PRNG consumption.
-/

namespace Coup

structure Envelope where
  commandId : String
  playerId : String
  command : Command
  deriving DecidableEq, BEq, Repr, Inhabited

structure SeedConfig where
  seed : UInt32
  playerIds : List String
  startingPlayerId : Option String := none
  bank : Nat := defaultBank
  deriving DecidableEq, BEq, Repr, Inhabited

structure ReducerState where
  seed : UInt32
  playerIds : List String
  game : GameState
  rng : Rng
  seen : List String
  log : List Envelope
  deriving DecidableEq, BEq, Repr, Inhabited

inductive Outcome where
  | accepted (event : Envelope)
  | duplicate
  | rejected (code : ErrorCode)
  deriving DecidableEq, BEq, Repr

def seenContains (seen : List String) (commandId : String) : Bool :=
  seen.contains commandId

/-- Initial reducer state from a seed. Corresponds to `startMatch`. -/
def seed (cfg : SeedConfig) : Option ReducerState :=
  match createGame cfg.playerIds cfg.seed cfg.startingPlayerId cfg.bank with
  | none => none
  | some (game, rng) =>
    some {
      seed := cfg.seed
      playerIds := cfg.playerIds
      game := game
      rng := rng
      seen := []
      log := []
    }

/--
Event-sourced `applyCommand`.
Returns the next reducer state and the outcome, including emitted events.
-/
def applyCommand (state : ReducerState) (envelope : Envelope) :
    ReducerState × Outcome :=
  if seenContains state.seen envelope.commandId then
    (state, .duplicate)
  else
    match apply state.game envelope.playerId envelope.command state.rng with
    | .err code => (state, .rejected code)
    | .ok game rng =>
      ({ state with
          game := game
          rng := rng
          seen := state.seen ++ [envelope.commandId]
          log := state.log ++ [envelope] },
        .accepted envelope)

def emittedEvents : Outcome → List Envelope
  | .accepted event => [event]
  | .duplicate => []
  | .rejected _ => []

/-- Fold `applyCommand` over a command stream, keeping the live reducer state. -/
def runCommands (state : ReducerState) : List Envelope → ReducerState
  | [] => state
  | envelope :: rest => runCommands (applyCommand state envelope).1 rest

/-- Replay a recorded event log from an initial reducer state. -/
def replayLog (state : ReducerState) (events : List Envelope) : ReducerState :=
  runCommands state events

def replayFromSeed (cfg : SeedConfig) (events : List Envelope) : Option ReducerState :=
  match seed cfg with
  | none => none
  | some initial => some (replayLog initial events)

/-- Canonical bit string of a reducer state, used for bit-for-bit replay checks. -/
def ReducerState.canonical (s : ReducerState) : String :=
  reprStr s

end Coup
