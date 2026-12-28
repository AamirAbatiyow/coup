import CoupDeterminism.Apply

/-!
Seeded setup matching `packages/coup-engine/src/createGame.ts`.
-/

namespace Coup

def startingCoins (playerCount index startIndex : Nat) : Nat :=
  if playerCount = 2 ∧ index = startIndex then 1 else 2

/--
`createGame({ playerIds, rng, startingPlayerId })`.
Returns `none` on the same setup failures as the TypeScript engine.
-/
def createGame (playerIds : List String) (seed : UInt32)
    (startingPlayerId : Option String := none) (bank : Nat := defaultBank) :
    Option (GameState × Rng) :=
  if playerIds.length < 2 ∨ playerIds.length > 6 then
    none
  else if playerIds.eraseDups.length != playerIds.length then
    none
  else if playerIds.any (·.isEmpty) then
    none
  else
    let startRaw := startingPlayerId.getD (playerIds.headD "")
    match playerIds.findIdx? (· == startRaw) with
    | none => none
    | some startIndex =>
      let rng0 := rngSeed seed
      let (deck, rng1) := shuffleCards standardDeck rng0
      let rec deal (ids : List String) (index cursor paid : Nat)
          (acc : List PlayerState) : Option (List PlayerState × Nat × Nat) :=
        match ids with
        | [] => some (acc.reverse, cursor, paid)
        | id :: rest =>
          let influences := (deck.drop cursor).take startingInfluence
          if influences.length != startingInfluence then
            none
          else
            let coins := startingCoins playerIds.length index startIndex
            deal rest (index + 1) (cursor + startingInfluence) (paid + coins)
              ({ id := id, coins := coins, influences := influences, revealed := [] } :: acc)
      match deal playerIds 0 0 0 [] with
      | none => none
      | some (players, cursor, paid) =>
        if paid > bank then
          none
        else
          some ({
            players := players
            deck := deck.drop cursor
            treasury := bank - paid
            bank := bank
            phase := .awaitAction startRaw
            actor := startRaw
            turn := 1
          }, rng1)

end Coup
