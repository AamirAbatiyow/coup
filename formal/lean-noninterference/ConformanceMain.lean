/-
  JSON bridge for the TypeScript conformance script.

  stdin:  `{ "cases": [ { "state": GameState, "viewer": Viewer }, ... ] }`
  stdout: `{ "views": [ ClientView, ... ] }`

  Field names match `packages/coup-engine/src/types.ts` and `project.ts`.
-/

import Lean.Data.Json
import CoupNoninterference.Project

open Lean
open Coup

def jObj (fields : List (String × Json)) : Json :=
  Json.mkObj fields

def jStr (s : String) : Json := Json.str s
def jNat (n : Nat) : Json := Json.num n
def jBool (b : Bool) : Json := Json.bool b
def jArr (xs : List Json) : Json := Json.arr xs.toArray

def req (j : Json) (k : String) : Except String Json :=
  j.getObjVal? k

def parseList (parse : Json → Except String α) (j : Json) : Except String (List α) := do
  let arr ← j.getArr?
  arr.toList.mapM parse

def parseRole (j : Json) : Except String Role := do
  let s ← j.getStr?
  match Role.ofString? s with
  | some r => pure r
  | none => throw s!"unknown role {s}"

def parseCard (j : Json) : Except String Card := do
  let id ← (← req j "id").getStr?
  let role ← parseRole (← req j "role")
  pure { id := id, role := role }

def parseSeat (j : Json) : Except String Seat :=
  j.getStr?

def parsePlayer (j : Json) : Except String PlayerState := do
  let id ← (← req j "id").getStr?
  let coins ← (← req j "coins").getNat?
  let influences ← parseList parseCard (← req j "influences")
  let revealed ← parseList parseCard (← req j "revealed")
  pure { id := id, coins := coins, influences := influences, revealed := revealed }

def parseAction (j : Json) : Except String Action := do
  let kind ← (← req j "kind").getStr?
  match kind with
  | "income" => pure .income
  | "foreignAid" => pure .foreignAid
  | "tax" => pure .tax
  | "exchange" => pure .exchange
  | "coup" =>
      let target ← (← req j "target").getStr?
      pure (.coup target)
  | "assassinate" =>
      let target ← (← req j "target").getStr?
      pure (.assassinate target)
  | "steal" =>
      let target ← (← req j "target").getStr?
      pure (.steal target)
  | _ => throw s!"unknown action {kind}"

def parseSource (j : Json) : Except String ChallengeSource := do
  let s ← j.getStr?
  match s with
  | "action" => pure .action
  | "block" => pure .block
  | _ => throw s!"unknown challenge source {s}"

def parseContinuation (j : Json) : Except String Continuation := do
  let kind ← (← req j "kind").getStr?
  match kind with
  | "endTurn" => pure .endTurn
  | "blockSucceeded" => pure .blockSucceeded
  | "openBlockOrResolve" =>
      let action ← parseAction (← req j "action")
      let actor ← (← req j "actor").getStr?
      pure (.openBlockOrResolve action actor)
  | "resolveAction" =>
      let action ← parseAction (← req j "action")
      let actor ← (← req j "actor").getStr?
      pure (.resolveAction action actor)
  | "cancelAction" =>
      let action ← parseAction (← req j "action")
      let actor ← (← req j "actor").getStr?
      pure (.cancelAction action actor)
  | "afterFailedBlockChallenge" =>
      let action ← parseAction (← req j "action")
      let actor ← (← req j "actor").getStr?
      pure (.afterFailedBlockChallenge action actor)
  | _ => throw s!"unknown continuation {kind}"

def parsePhase (j : Json) : Except String Phase := do
  let kind ← (← req j "kind").getStr?
  match kind with
  | "awaitAction" =>
      let actor ← (← req j "actor").getStr?
      pure (.awaitAction actor)
  | "awaitActionChallenge" =>
      let actor ← (← req j "actor").getStr?
      let action ← parseAction (← req j "action")
      let claimedRole ← parseRole (← req j "claimedRole")
      let pending ← parseList parseSeat (← req j "pending")
      pure (.awaitActionChallenge actor action claimedRole pending)
  | "awaitProve" =>
      let claimant ← (← req j "claimant").getStr?
      let challenger ← (← req j "challenger").getStr?
      let claimedRole ← parseRole (← req j "claimedRole")
      let source ← parseSource (← req j "source")
      let action ← parseAction (← req j "action")
      let actor ← (← req j "actor").getStr?
      pure (.awaitProve claimant challenger claimedRole source action actor)
  | "awaitBlock" =>
      let actor ← (← req j "actor").getStr?
      let action ← parseAction (← req j "action")
      let pending ← parseList parseSeat (← req j "pending")
      pure (.awaitBlock actor action pending)
  | "awaitBlockChallenge" =>
      let actor ← (← req j "actor").getStr?
      let action ← parseAction (← req j "action")
      let blocker ← (← req j "blocker").getStr?
      let claimedRole ← parseRole (← req j "claimedRole")
      let pending ← parseList parseSeat (← req j "pending")
      pure (.awaitBlockChallenge actor action blocker claimedRole pending)
  | "awaitLoseInfluence" =>
      let actor ← (← req j "actor").getStr?
      let player ← (← req j "player").getStr?
      let thenCont ← parseContinuation (← req j "then")
      pure (.awaitLoseInfluence actor player thenCont)
  | "awaitExchange" =>
      let actor ← (← req j "actor").getStr?
      let drawn ← parseList parseCard (← req j "drawn")
      pure (.awaitExchange actor drawn)
  | "gameOver" =>
      let winner ← (← req j "winner").getStr?
      pure (.gameOver winner)
  | _ => throw s!"unknown phase {kind}"

def parseGameState (j : Json) : Except String GameState := do
  let players ← parseList parsePlayer (← req j "players")
  let deck ← parseList parseCard (← req j "deck")
  let treasury ← (← req j "treasury").getNat?
  let bank ← (← req j "bank").getNat?
  let phase ← parsePhase (← req j "phase")
  let actor ← (← req j "actor").getStr?
  let turn ← (← req j "turn").getNat?
  pure {
    players := players
    deck := deck
    treasury := treasury
    bank := bank
    phase := phase
    actor := actor
    turn := turn
  }

def parseViewer (j : Json) : Except String Viewer := do
  let kind ← (← req j "kind").getStr?
  match kind with
  | "spectator" => pure .Spectator
  | "player" =>
      let seat ← (← req j "seat").getStr?
      pure (.Player seat)
  | _ => throw s!"unknown viewer {kind}"

def encodeRole (r : Role) : Json := jStr r.toString

def encodeCard (c : Card) : Json :=
  jObj [("id", jStr c.id), ("role", encodeRole c.role)]

def encodeProjectedCard : ProjectedCard → Json
  | .hidden => jObj [("visibility", jStr "hidden")]
  | .visible id role =>
      jObj [("visibility", jStr "visible"), ("id", jStr id), ("role", encodeRole role)]

def encodeAction : Action → Json
  | .income => jObj [("kind", jStr "income")]
  | .foreignAid => jObj [("kind", jStr "foreignAid")]
  | .tax => jObj [("kind", jStr "tax")]
  | .exchange => jObj [("kind", jStr "exchange")]
  | .coup target => jObj [("kind", jStr "coup"), ("target", jStr target)]
  | .assassinate target => jObj [("kind", jStr "assassinate"), ("target", jStr target)]
  | .steal target => jObj [("kind", jStr "steal"), ("target", jStr target)]

def encodeSource : ChallengeSource → Json
  | .action => jStr "action"
  | .block => jStr "block"

def encodeContinuation : Continuation → Json
  | .endTurn => jObj [("kind", jStr "endTurn")]
  | .blockSucceeded => jObj [("kind", jStr "blockSucceeded")]
  | .openBlockOrResolve action actor =>
      jObj [("kind", jStr "openBlockOrResolve"), ("action", encodeAction action), ("actor", jStr actor)]
  | .resolveAction action actor =>
      jObj [("kind", jStr "resolveAction"), ("action", encodeAction action), ("actor", jStr actor)]
  | .cancelAction action actor =>
      jObj [("kind", jStr "cancelAction"), ("action", encodeAction action), ("actor", jStr actor)]
  | .afterFailedBlockChallenge action actor =>
      jObj [("kind", jStr "afterFailedBlockChallenge"), ("action", encodeAction action), ("actor", jStr actor)]

def encodeProjectedPhase : ProjectedPhase → Json
  | .awaitAction actor =>
      jObj [("kind", jStr "awaitAction"), ("actor", jStr actor)]
  | .awaitActionChallenge actor action claimedRole pending =>
      jObj [
        ("kind", jStr "awaitActionChallenge"),
        ("actor", jStr actor),
        ("action", encodeAction action),
        ("claimedRole", encodeRole claimedRole),
        ("pending", jArr (pending.map jStr))
      ]
  | .awaitProve claimant challenger claimedRole source action actor =>
      jObj [
        ("kind", jStr "awaitProve"),
        ("claimant", jStr claimant),
        ("challenger", jStr challenger),
        ("claimedRole", encodeRole claimedRole),
        ("source", encodeSource source),
        ("action", encodeAction action),
        ("actor", jStr actor)
      ]
  | .awaitBlock actor action pending =>
      jObj [
        ("kind", jStr "awaitBlock"),
        ("actor", jStr actor),
        ("action", encodeAction action),
        ("pending", jArr (pending.map jStr))
      ]
  | .awaitBlockChallenge actor action blocker claimedRole pending =>
      jObj [
        ("kind", jStr "awaitBlockChallenge"),
        ("actor", jStr actor),
        ("action", encodeAction action),
        ("blocker", jStr blocker),
        ("claimedRole", encodeRole claimedRole),
        ("pending", jArr (pending.map jStr))
      ]
  | .awaitLoseInfluence actor player thenCont =>
      jObj [
        ("kind", jStr "awaitLoseInfluence"),
        ("actor", jStr actor),
        ("player", jStr player),
        ("then", encodeContinuation thenCont)
      ]
  | .awaitExchange actor drawn drawnCount =>
      jObj [
        ("kind", jStr "awaitExchange"),
        ("actor", jStr actor),
        ("drawn", jArr (drawn.map encodeProjectedCard)),
        ("drawnCount", jNat drawnCount)
      ]
  | .gameOver winner =>
      jObj [("kind", jStr "gameOver"), ("winner", jStr winner)]

def encodeProjectedPlayer (p : ProjectedPlayer) : Json :=
  jObj [
    ("id", jStr p.id),
    ("coins", jNat p.coins),
    ("influenceCount", jNat p.influenceCount),
    ("influences", jArr (p.influences.map encodeProjectedCard)),
    ("revealed", jArr (p.revealed.map encodeCard)),
    ("eliminated", jBool p.eliminated)
  ]

def encodeClientView (v : ClientView) : Json :=
  jObj [
    ("players", jArr (v.players.map encodeProjectedPlayer)),
    ("deckCount", jNat v.deckCount),
    ("treasury", jNat v.treasury),
    ("bank", jNat v.bank),
    ("phase", encodeProjectedPhase v.phase),
    ("actor", jStr v.actor),
    ("turn", jNat v.turn)
  ]

def parseCase (j : Json) : Except String (GameState × Viewer) := do
  let state ← parseGameState (← req j "state")
  let viewer ← parseViewer (← req j "viewer")
  pure (state, viewer)

def runCases (input : String) : Except String Json := do
  let json ← Json.parse input
  let cases ← parseList parseCase (← req json "cases")
  let views := cases.map (fun (s, v) => encodeClientView (project s v))
  pure (jObj [("views", jArr views)])

def main : IO UInt32 := do
  let stdin ← IO.getStdin
  let input ← stdin.readToEnd
  match runCases input with
  | .ok json =>
      IO.println json.compress
      return 0
  | .error err =>
      IO.eprintln err
      return 1
