import CoupDeterminism.Types

/-!
Helpers matching `packages/coup-engine/src/query.ts`.
-/

namespace Coup

def getPlayer (state : GameState) (id : String) : Option PlayerState :=
  state.players.find? (·.id == id)

def replacePlayer (state : GameState) (next : PlayerState) : GameState :=
  { state with
    players := state.players.map fun player =>
      if player.id == next.id then next else player }

def livingPlayers (state : GameState) : List PlayerState :=
  state.players.filter isAlive

def livingIds (state : GameState) : List String :=
  (livingPlayers state).map (·.id)

def otherLivingIds (state : GameState) (except : String) : List String :=
  (livingIds state).filter (· != except)

def nextLivingActor (state : GameState) (fromId : String) : Option String :=
  let ids := state.players.map (·.id)
  match ids.findIdx? (· == fromId) with
  | none => none
  | some start =>
    let n := ids.length
    let rec go (step : Nat) : Option String :=
      if step > n then
        none
      else
        match ids[(start + step) % n]? with
        | none => go (step + 1)
        | some id =>
          match getPlayer state id with
          | some player => if isAlive player then some id else go (step + 1)
          | none => go (step + 1)
      termination_by n + 1 - step
    if n = 0 then none else go 1

def claimedRoleForAction : Action → Option Role
  | .tax => some .duke
  | .assassinate _ => some .assassin
  | .steal _ => some .captain
  | .exchange => some .ambassador
  | _ => none

def legalBlockRoles : String → List Role
  | "foreignAid" => [.duke]
  | "steal" => [.captain, .ambassador]
  | "assassinate" => [.contessa]
  | _ => []

def isBlockable (actionKind : String) : Bool :=
  !(legalBlockRoles actionKind).isEmpty

end Coup
