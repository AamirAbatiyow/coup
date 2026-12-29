# TLA+ / TLC report: Coup core state machine

TLC completed the bounded Coup model with **0 errors**. The same run then
injected a scratch bug, recorded the counterexample, reverted the scratch
copy, and re-checked the original spec to completion with **0 errors**.

Reproduce with:

```bash
./scripts/verify-formal.sh --full
```

## Result

| Check | Outcome |
| --- | --- |
| SANY parse of `Coup.tla` | passed |
| TLC `Coup2.cfg` | `Model checking completed. No error has been found.` |
| Mutation (`Reveal` drops the lost card) | TLC reported `Invariant CardConservation is violated.` |
| Recheck of the original spec after revert | `Model checking completed. No error has been found.` |

### States explored (`Coup2.cfg`)

These figures are from the completing TLC run on this suite:

- **40,503,266** states generated
- **9,265,861** distinct states
- **0** states left on queue
- complete state-graph depth **27**
- average outdegree 1, maximum outdegree 30
- TLC2 Version 2026.12.27.014309 (`tla2tools.jar` v1.8.0, SHA1 `125b1b2e65ce3d6568a7a0d4b6305f3b64ecd23b`)
- fingerprint collision estimate on the passing run: optimistic `1.6E-5`, actual fingerprints `2.9E-6`

The post-mutation recheck explored the same 40,503,266 / 9,265,861 graph and
again found no error.

## Bounds

The engine supports 2 to 6 players and a default bank of 50. TLC checked this
finite instance to completion:

| Parameter | Value | Why |
| --- | --- | --- |
| Players | 2 (`p1`, `p2`) | smallest legal game; still exercises every action and window |
| Bank | 10 | keeps coin states finite and still reaches the mandatory-Coup threshold of 10 |
| Starting coins | `p1 = 1`, `p2 = 2` | `createGame.ts` `startingCoins` for a 2-player game |
| Starting influence | 2 hidden cards each | `STARTING_INFLUENCE` in `types.ts` |
| Opening deal | fixed | `p1`: Duke+Assassin, `p2`: Captain+Contessa; remaining 11 cards stay in the court bag |
| Court deck | 11 cards | `15 - 4` after the deal |

A 3-player probe of the same spec grew past several million distinct states
while still at shallow depth, so that configuration is not part of this
completing suite. The TLA+ module remains parameterized by `NumPlayers`.

## Assumptions and abstractions

These are the only differences between the TLA+ model and the TypeScript
engine. Each one is required for TLC termination or is unread by the engine
transition function.

1. **Card ids are abstracted.** `Card.id` exists so the engine can name a
   physical card. After that abstraction, two cards of the same role are
   indistinguishable. Hands, revealed piles, the court deck, and Exchange
   draws are therefore role bags. `prove` / `reveal` choose a held role,
   which is the same decision as the engine choosing an `influenceIndex`
   whose card has that role.
2. **Shuffle is a nondeterministic bag draw.** `rng.ts` `shuffle` then
   `drawCards` is modeled as drawing any remaining role from the court bag.
   That over-approximates every shuffle outcome.
3. **The opening deal is fixed.** Later `proveClaim` and Exchange draws still
   remix roles through the court bag. TLC does not enumerate every opening
   shuffle.
4. **`GameState.turn` is omitted.** `apply.ts` and `legalMoves.ts` never read
   `turn`. Only `endTurn` increments it.
5. **`GameState.bank` is the constant `Bank`.**
6. **History variables `lastDeclared` and `coinsAtDeclare` are model-only.**
   They record the action and coin count at declaration so
   `MandatoryCoupAtTen` can be checked after Assassinate pays and may later
   refund.
7. **Network, timers, bots, and UI are out of scope.** The model is the pure
   engine state machine.

No engine source file was changed for this verification.

## Invariants proved

| Invariant | Meaning | Engine counterpart |
| --- | --- | --- |
| `CardConservation` | hidden + revealed + deck + Exchange draws = 15, and each role appears exactly 3 times | `collectAllCards`, `checkInvariants` `cardCount` / `cardMultiset` |
| `CoinsNonNegative` | every player and the treasury have coins `>= 0` | `checkInvariants` `negativeCoins` |
| `MandatoryCoupAtTen` | no non-Coup action is declared when the actor has `>= 10` coins | `applyAction` `mustCoup`, `actionCommands` |
| `SingleWinnerOrActive` | `gameOver` iff exactly one living player remains, and that player is the winner | `checkInvariants` `winner`, `livingWinner` |
| `NoDeadlock` | every non-terminal state has a successor; `gameOver` takes the stutter step `Terminating` | `checkInvariants` `deadlock`, `legalMoves` empty at `gameOver` |

TLC deadlock checking is on. `Terminating` is the valid end-state stutter
required by the task: `phase = "gameOver" /\ UNCHANGED vars`.

Additional checked invariants that match `checkInvariants`:

- `CoinAccounting`: player coins + treasury = bank
- `EliminatedCoinsReturned`: a player with no hidden cards has 0 coins
- `TypeOK`: every variable stays in its engine-shaped domain

## Actions modeled

All 7 Coup actions, both challenge windows, the block window, mandatory Coup,
and lose-influence resolution are in `Next`:

| Engine command / rule | TLA+ action | Engine function |
| --- | --- | --- |
| Income | `Income` | `applyAction` → `resolveAction` |
| Foreign Aid | `ForeignAid` | `applyAction` → `openBlockOrResolve` |
| Coup | `Coup(t)` | `applyAction` pays 7, then `resolveAction` |
| Tax / Duke | `Tax` | `applyAction` → `openChallengeOrContinue` |
| Assassinate / Assassin | `Assassinate(t)` | `applyAction` pays 3, then `openChallengeOrContinue` |
| Steal / Captain | `Steal(t)` | `applyAction` → `openChallengeOrContinue` |
| Exchange / Ambassador | `Exchange` | `applyAction` → `openChallengeOrContinue`; `resolveAction` draws 2 |
| Challenge window | `Challenge(p)`, `Pass(p)` | `applyChallenge`, `applyPass` |
| Block window | `Block(p, role)`, `Pass(p)` | `applyBlock`, `applyPass` |
| Block-challenge window | `Challenge(p)`, `Pass(p)` | `applyChallenge`, `applyPass` |
| Prove / concede | `Prove(role)`, `Concede` | `applyProve`, `proveClaim`, `applyConcede` |
| Lose influence | `Reveal(role)` | `applyReveal`, `loseInfluence`, `revealInfluence` |
| Exchange return | `ReturnCards(r1, r2)` | `applyReturnCards` |
| Mandatory Coup at `>= 10` | guards on every non-Coup action | `applyAction`, `actionCommands` |
| Game over | `Terminating` | `apply` rejects commands; `endTurn` / `livingWinner` |

`Commit` performs the Exchange draw in the same step as `resolveAction`,
matching the engine.

## Coverage map

Modeled engine commit: `75e5522637e4203c24f53263fcc702a5444de5d9`

| File | Functions / symbols mapped into `Coup.tla` |
| --- | --- |
| `packages/coup-engine/src/types.ts` | `ROLES`, `COPIES_PER_ROLE`, `CARD_COUNT`, `COUP_COST`, `ASSASSINATE_COST`, `MUST_COUP_COINS`, `PlayerState`, `Action`, `Phase`, `Continuation`, `GameState`, `Command`, `isAlive` |
| `packages/coup-engine/src/createGame.ts` | `createGame`, `startingCoins` |
| `packages/coup-engine/src/apply.ts` | `apply`, `applyAction`, `applyPass`, `applyChallenge`, `applyBlock`, `applyProve`, `applyConcede`, `applyReveal`, `applyReturnCards`, `resolveAction`, `openChallengeOrContinue`, `openBlockOrResolve`, `eligibleBlockers`, `loseInfluence`, `revealInfluence`, `eliminateIfDead`, `proveClaim`, `runContinuation`, `endTurn`, `cancelAction`, `refundAssassinate`, `takeTreasury`, `payToTreasury`, `livingWinner` |
| `packages/coup-engine/src/legalMoves.ts` | `legalMoves`, `actionCommands` |
| `packages/coup-engine/src/query.ts` | `claimedRoleForAction`, `legalBlockRoles`, `isBlockable`, `nextLivingActor`, `otherLivingIds`, `livingPlayers`, `collectAllCards`, `pendingExchangeCards` |
| `packages/coup-engine/src/invariants.ts` | `checkInvariants` |
| `packages/coup-engine/src/cards.ts` | `standardDeck`, `roleCounts`, `COPIES_PER_ROLE`, `CARD_COUNT` |
| `packages/coup-engine/src/rng.ts` | `shuffle`, `drawCards` (abstracted as nondeterministic bag draws) |
| `docs/COUP_RULES_SPEC.md` | turn structure, action table, challenge/block rules, assassination timing, Exchange, engine invariants |

Out of scope for this core model: `project.ts` hidden-information projection,
`src/server`, bots, and the browser UI.

## Mutation proof

`./scripts/verify-formal.sh` copies `Coup.tla` to `formal/.cache/tla-core-scratch/`,
then changes `Reveal` so a lost influence is removed from the hand and never
added to `revealed`. That is a real conservation bug: the card vanishes.

TLC found this 5-step counterexample:

1. Initial 2-player state. `p1` holds Duke+Assassin with 1 coin. `p2` holds
   Captain+Contessa with 2 coins. Court bag has 11 cards. 15 cards total.
2. `p1` declares Tax.
3. `p2` challenges the Duke claim.
4. `p1` proves Duke and redraws. `p2` must lose influence.
5. Mutant `Reveal("captain")` removes `p2`'s Captain and does **not** add it
   to `revealed`. `p2` now has 1 hidden card and 0 revealed cards. The 15
   cards are no longer conserved.

TLC output:

```
Error: Invariant CardConservation is violated.
```

The scratch directory is deleted after the trace is saved. The original
`Coup.tla` is unchanged. The recheck of that original spec completed with
0 errors.

## How to read a failure

If `./scripts/verify-formal.sh` exits non-zero:

- an invariant or deadlock error on the real spec is in `formal/.cache/out/tla-core.log`
- a mutation that TLC fails to catch is in `formal/.cache/out/tla-core-mutant.log`
