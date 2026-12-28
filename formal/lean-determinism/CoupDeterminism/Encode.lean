import CoupDeterminism.Reducer

/-!
Canonical JSON encoding shared with the TypeScript differential harness.
-/

namespace Coup

def jsonEscape (s : String) : String :=
  s.foldl (init := "") fun acc c =>
    acc ++
      match c with
      | '"' => "\\\""
      | '\\' => "\\\\"
      | '\n' => "\\n"
      | '\r' => "\\r"
      | '\t' => "\\t"
      | c => String.singleton c

def jsonStr (s : String) : String :=
  "\"" ++ jsonEscape s ++ "\""

def jsonNat (n : Nat) : String :=
  toString n

def jsonBool (b : Bool) : String :=
  if b then "true" else "false"

def jsonArr (xs : List String) : String :=
  "[" ++ String.intercalate "," xs ++ "]"

def jsonObj (fields : List (String × String)) : String :=
  "{" ++ String.intercalate "," (fields.map fun (k, v) => jsonStr k ++ ":" ++ v) ++ "}"

def encodeCard (card : Card) : String :=
  jsonObj [("id", jsonStr card.id), ("role", jsonStr card.role.toString)]

def encodePlayer (player : PlayerState) : String :=
  jsonObj [
    ("id", jsonStr player.id),
    ("coins", jsonNat player.coins),
    ("influences", jsonArr (player.influences.map encodeCard)),
    ("revealed", jsonArr (player.revealed.map encodeCard))
  ]

def encodeAction : Action → String
  | .income => jsonObj [("kind", jsonStr "income")]
  | .foreignAid => jsonObj [("kind", jsonStr "foreignAid")]
  | .coup target => jsonObj [("kind", jsonStr "coup"), ("target", jsonStr target)]
  | .tax => jsonObj [("kind", jsonStr "tax")]
  | .assassinate target =>
    jsonObj [("kind", jsonStr "assassinate"), ("target", jsonStr target)]
  | .steal target => jsonObj [("kind", jsonStr "steal"), ("target", jsonStr target)]
  | .exchange => jsonObj [("kind", jsonStr "exchange")]

def encodeContinuation : Continuation → String
  | .endTurn => jsonObj [("kind", jsonStr "endTurn")]
  | .openBlockOrResolve action actor =>
    jsonObj [
      ("kind", jsonStr "openBlockOrResolve"),
      ("action", encodeAction action),
      ("actor", jsonStr actor)
    ]
  | .resolveAction action actor =>
    jsonObj [
      ("kind", jsonStr "resolveAction"),
      ("action", encodeAction action),
      ("actor", jsonStr actor)
    ]
  | .cancelAction action actor =>
    jsonObj [
      ("kind", jsonStr "cancelAction"),
      ("action", encodeAction action),
      ("actor", jsonStr actor)
    ]
  | .blockSucceeded => jsonObj [("kind", jsonStr "blockSucceeded")]
  | .afterFailedBlockChallenge action actor =>
    jsonObj [
      ("kind", jsonStr "afterFailedBlockChallenge"),
      ("action", encodeAction action),
      ("actor", jsonStr actor)
    ]

def encodePhase : Phase → String
  | .awaitAction actor =>
    jsonObj [("kind", jsonStr "awaitAction"), ("actor", jsonStr actor)]
  | .awaitActionChallenge actor action claimedRole pending =>
    jsonObj [
      ("kind", jsonStr "awaitActionChallenge"),
      ("actor", jsonStr actor),
      ("action", encodeAction action),
      ("claimedRole", jsonStr claimedRole.toString),
      ("pending", jsonArr (pending.map jsonStr))
    ]
  | .awaitProve claimant challenger claimedRole source action actor =>
    jsonObj [
      ("kind", jsonStr "awaitProve"),
      ("claimant", jsonStr claimant),
      ("challenger", jsonStr challenger),
      ("claimedRole", jsonStr claimedRole.toString),
      ("source", jsonStr source.toString),
      ("action", encodeAction action),
      ("actor", jsonStr actor)
    ]
  | .awaitBlock actor action pending =>
    jsonObj [
      ("kind", jsonStr "awaitBlock"),
      ("actor", jsonStr actor),
      ("action", encodeAction action),
      ("pending", jsonArr (pending.map jsonStr))
    ]
  | .awaitBlockChallenge actor action blocker claimedRole pending =>
    jsonObj [
      ("kind", jsonStr "awaitBlockChallenge"),
      ("actor", jsonStr actor),
      ("action", encodeAction action),
      ("blocker", jsonStr blocker),
      ("claimedRole", jsonStr claimedRole.toString),
      ("pending", jsonArr (pending.map jsonStr))
    ]
  | .awaitLoseInfluence actor player thenCont =>
    jsonObj [
      ("kind", jsonStr "awaitLoseInfluence"),
      ("actor", jsonStr actor),
      ("player", jsonStr player),
      ("then", encodeContinuation thenCont)
    ]
  | .awaitExchange actor drawn =>
    jsonObj [
      ("kind", jsonStr "awaitExchange"),
      ("actor", jsonStr actor),
      ("drawn", jsonArr (drawn.map encodeCard))
    ]
  | .gameOver winner =>
    jsonObj [("kind", jsonStr "gameOver"), ("winner", jsonStr winner)]

def encodeGame (state : GameState) : String :=
  jsonObj [
    ("players", jsonArr (state.players.map encodePlayer)),
    ("deck", jsonArr (state.deck.map encodeCard)),
    ("treasury", jsonNat state.treasury),
    ("bank", jsonNat state.bank),
    ("phase", encodePhase state.phase),
    ("actor", jsonStr state.actor),
    ("turn", jsonNat state.turn)
  ]

def encodeCommand : Command → String
  | .income => jsonObj [("kind", jsonStr "income")]
  | .foreignAid => jsonObj [("kind", jsonStr "foreignAid")]
  | .coup target => jsonObj [("kind", jsonStr "coup"), ("target", jsonStr target)]
  | .tax => jsonObj [("kind", jsonStr "tax")]
  | .assassinate target =>
    jsonObj [("kind", jsonStr "assassinate"), ("target", jsonStr target)]
  | .steal target => jsonObj [("kind", jsonStr "steal"), ("target", jsonStr target)]
  | .exchange => jsonObj [("kind", jsonStr "exchange")]
  | .challenge => jsonObj [("kind", jsonStr "challenge")]
  | .pass => jsonObj [("kind", jsonStr "pass")]
  | .block role => jsonObj [("kind", jsonStr "block"), ("role", jsonStr role.toString)]
  | .prove idx => jsonObj [("kind", jsonStr "prove"), ("influenceIndex", jsonNat idx)]
  | .concede => jsonObj [("kind", jsonStr "concede")]
  | .reveal idx => jsonObj [("kind", jsonStr "reveal"), ("influenceIndex", jsonNat idx)]
  | .returnCards a b =>
    jsonObj [("kind", jsonStr "returnCards"), ("cardIds", jsonArr [jsonStr a, jsonStr b])]

def encodeEnvelope (envelope : Envelope) : String :=
  jsonObj [
    ("commandId", jsonStr envelope.commandId),
    ("playerId", jsonStr envelope.playerId),
    ("command", encodeCommand envelope.command)
  ]

def encodeOutcome : Outcome → String
  | .accepted event =>
    jsonObj [("kind", jsonStr "accepted"), ("event", encodeEnvelope event)]
  | .duplicate => jsonObj [("kind", jsonStr "duplicate")]
  | .rejected code =>
    jsonObj [("kind", jsonStr "rejected"), ("code", jsonStr code.toString)]

def encodeReducer (state : ReducerState) : String :=
  jsonObj [
    ("seed", jsonNat state.seed.toNat),
    ("playerIds", jsonArr (state.playerIds.map jsonStr)),
    ("rng", jsonNat state.rng.toNat),
    ("seen", jsonArr (state.seen.map jsonStr)),
    ("log", jsonArr (state.log.map encodeEnvelope)),
    ("game", encodeGame state.game)
  ]

end Coup
