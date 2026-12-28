import CoupDeterminism.Types

/-!
Mulberry32 PRNG matching `packages/coup-engine/src/rng.ts`.
The TypeScript closure stores `t`; here the counter is explicit state.
-/

namespace Coup

abbrev Rng := UInt32

def rngSeed (seed : UInt32) : Rng := seed

/-- One `createRng(seed).next()` step. Returns `(nextCounter, uint32Output)`. -/
def rngNext (t : Rng) : Rng × UInt32 :=
  let t1 := t + 0x6d2b79f5
  let r1 := (t1 ^^^ (t1 >>> 15)) * (1 ||| t1)
  let r2 := r1 ^^^ (r1 + (r1 ^^^ (r1 >>> 7)) * (61 ||| r1))
  let out := r2 ^^^ (r2 >>> 14)
  (t1, out)

/--
`Math.floor(rng.next() * maxExclusive)` for the engine's small bounds.
Because `next()` is `u / 2^32` and `u * maxExclusive < 2^53`, IEEE-754
multiplication is exact, so this integer formula matches JavaScript.
-/
def randomInt (rng : Rng) (maxExclusive : Nat) : Rng × Nat :=
  let (rng', u) := rngNext rng
  if maxExclusive = 0 then
    (rng', 0)
  else
    (rng', (u.toNat * maxExclusive) / 4294967296)

def shuffleCards (items : List Card) (rng : Rng) : List Card × Rng :=
  let arr0 := items.toArray
  let rec go (arr : Array Card) (i : Nat) (rng : Rng) : Array Card × Rng :=
    if i = 0 then
      (arr, rng)
    else
      let (rng', j) := randomInt rng (i + 1)
      let arr' := arr.swapIfInBounds i j
      go arr' (i - 1) rng'
    termination_by i
  if arr0.size ≤ 1 then
    (items, rng)
  else
    let (arr, rng') := go arr0 (arr0.size - 1) rng
    (arr.toList, rng')

def drawCards (deck : List Card) (count : Nat) : Option (List Card × List Card) :=
  if deck.length < count then
    none
  else
    some (deck.take count, deck.drop count)

end Coup
