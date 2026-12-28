import Lean.Data.Json
import CoupDeterminism.Encode

open Lean
open Coup

def parseRole (s : String) : Except String Role :=
  match Role.ofString? s with
  | some role => .ok role
  | none => .error s!"unknown role {s}"

def parseAction (j : Json) : Except String Action := do
  let kind ← j.getObjValAs? String "kind"
  match kind with
  | "income" => pure .income
  | "foreignAid" => pure .foreignAid
  | "tax" => pure .tax
  | "exchange" => pure .exchange
  | "coup" => pure (.coup (← j.getObjValAs? String "target"))
  | "assassinate" => pure (.assassinate (← j.getObjValAs? String "target"))
  | "steal" => pure (.steal (← j.getObjValAs? String "target"))
  | other => throw s!"unknown action {other}"

def parseCommand (j : Json) : Except String Coup.Command := do
  let kind ← j.getObjValAs? String "kind"
  match kind with
  | "income" => pure .income
  | "foreignAid" => pure .foreignAid
  | "tax" => pure .tax
  | "exchange" => pure .exchange
  | "challenge" => pure .challenge
  | "pass" => pure .pass
  | "concede" => pure .concede
  | "coup" => pure (.coup (← j.getObjValAs? String "target"))
  | "assassinate" => pure (.assassinate (← j.getObjValAs? String "target"))
  | "steal" => pure (.steal (← j.getObjValAs? String "target"))
  | "block" => pure (.block (← parseRole (← j.getObjValAs? String "role")))
  | "prove" => pure (.prove (← j.getObjValAs? Nat "influenceIndex"))
  | "reveal" => pure (.reveal (← j.getObjValAs? Nat "influenceIndex"))
  | "returnCards" =>
    let ids ← j.getObjValAs? (Array String) "cardIds"
    match ids[0]?, ids[1]? with
    | some a, some b => pure (.returnCards a b)
    | _, _ => throw "returnCards needs two card ids"
  | other => throw s!"unknown command {other}"

def parseEnvelope (j : Json) : Except String Envelope := do
  pure {
    commandId := ← j.getObjValAs? String "commandId"
    playerId := ← j.getObjValAs? String "playerId"
    command := ← parseCommand (← j.getObjVal? "command")
  }

def outcomeKind : Outcome → String
  | .accepted _ => "accepted"
  | .duplicate => "duplicate"
  | .rejected _ => "rejected"

def main (args : List String) : IO UInt32 := do
  let path := args.headD "differential/out/trace.jsonl"
  let raw ← IO.FS.readFile path
  let mut current : Option ReducerState := none
  let mut cfg : Option SeedConfig := none
  let mut lineNo := 0
  for line in raw.splitOn "\n" do
    lineNo := lineNo + 1
    let trimmed := line.trimAscii.toString
    if trimmed.isEmpty then
      continue
    match Json.parse trimmed with
    | .error err =>
      IO.eprintln s!"line {lineNo}: invalid JSON: {err}"
      return 1
    | .ok json =>
      let kind ←
        match json.getObjValAs? String "kind" with
        | .ok k => pure k
        | .error err =>
          IO.eprintln s!"line {lineNo}: {err}"
          return 1
      match kind with
      | "seed" =>
        let seedVal ←
          match json.getObjValAs? Nat "seed" with
          | .ok n => pure n
          | .error err =>
            IO.eprintln s!"line {lineNo}: {err}"
            return 1
        let playerIds ←
          match json.getObjValAs? (Array String) "playerIds" with
          | .ok ids => pure ids.toList
          | .error err =>
            IO.eprintln s!"line {lineNo}: {err}"
            return 1
        let seedCfg : SeedConfig := {
          seed := UInt32.ofNat seedVal
          playerIds := playerIds
          startingPlayerId := playerIds.head?
        }
        match seed seedCfg with
        | none =>
          IO.eprintln s!"line {lineNo}: seed failed"
          return 1
        | some state =>
          current := some state
          cfg := some seedCfg
          let expected ←
            match json.getObjValAs? String "expect" with
            | .ok s => pure s
            | .error err =>
              IO.eprintln s!"line {lineNo}: {err}"
              return 1
          if encodeReducer state != expected then
            IO.eprintln s!"line {lineNo}: seed mismatch"
            IO.eprintln s!"lean: {encodeReducer state}"
            IO.eprintln s!"ts:   {expected}"
            return 1
      | "step" =>
        match current with
        | none =>
          IO.eprintln s!"line {lineNo}: step before seed"
          return 1
        | some state =>
          let envelope ←
            match parseEnvelope json with
            | .ok e => pure e
            | .error err =>
              IO.eprintln s!"line {lineNo}: {err}"
              return 1
          let (next, outcome) := applyCommand state envelope
          current := some next
          let expectedKind ←
            match json.getObjValAs? String "outcome" with
            | .ok s => pure s
            | .error err =>
              IO.eprintln s!"line {lineNo}: {err}"
              return 1
          if outcomeKind outcome != expectedKind then
            IO.eprintln s!"line {lineNo}: outcome {outcomeKind outcome} != {expectedKind}"
            return 1
          let expected ←
            match json.getObjValAs? String "expect" with
            | .ok s => pure s
            | .error err =>
              IO.eprintln s!"line {lineNo}: {err}"
              return 1
          if encodeReducer next != expected then
            IO.eprintln s!"line {lineNo}: state mismatch after {envelope.commandId}"
            IO.eprintln s!"lean: {encodeReducer next}"
            IO.eprintln s!"ts:   {expected}"
            return 1
      | "replay" =>
        match current, cfg with
        | some live, some seedCfg =>
          match replayFromSeed seedCfg live.log with
          | none =>
            IO.eprintln s!"line {lineNo}: replay seed failed"
            return 1
          | some replayed =>
            if encodeReducer replayed != encodeReducer live then
              IO.eprintln s!"line {lineNo}: replay mismatch"
              IO.eprintln s!"live:    {encodeReducer live}"
              IO.eprintln s!"replay:  {encodeReducer replayed}"
              return 1
        | _, _ =>
          IO.eprintln s!"line {lineNo}: replay before seed"
          return 1
      | other =>
        IO.eprintln s!"line {lineNo}: unknown record {other}"
        return 1
  IO.println "DIFFCHECK PASS"
  return 0
