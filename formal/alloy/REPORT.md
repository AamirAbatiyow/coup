# Alloy relational verification of Coup

This report records a bounded Alloy analysis of the Coup engine in this repository. The analyzer is Alloy 6.2.0 (`org.alloytools.alloy.dist.jar`). The solver is Glucose, Alloy's SAT backend. Java 21 ran the JAR.

The model is `formal/alloy/coup.als`. The mutation variant is `formal/alloy/coup_mutation.als`. `formal/alloy/run.sh` downloads the pinned JAR, runs every command, and fails if a command misses its `expect` value.

## What the model covers

The signatures and relations follow the real engine and room server:

| Engine / server concept | Alloy encoding |
| --- | --- |
| Five roles, three copies each, 15 cards | `Role`, `Card.role`, facts `#Card = 15` and three cards per role |
| Seats, 2 to 6 players | `Seat`, `Room.seats`, `#Seat` between 2 and 6 |
| Spectators, host, started table | `Spectator`, `Room.host`, `Room.spectators` |
| Face-down and face-up influence | `State.faceDown`, `State.faceUp` |
| Court deck and Exchange draws | `State.deck`, `State.pendingCards` |
| Actions | `Income`, `ForeignAid`, `Coup`, `Tax`, `Assassinate`, `Steal`, `Exchange` |
| Claims | `claimedRole`, `claimant`, `claimSource` (`ActionClaim` / `BlockClaim`) |
| Blocks | `blocker`, `blockRole`, `legalBlockRoles` matching `query.ts` |
| Challenges | `challenger`, phase `AwaitProve` |
| Room membership | only `Room.seats` may act; spectators are a disjoint signature |

Base Coup in this repository has no Reformation team-alliance relation. Affiliation is room membership: a seat belongs to the room, a spectator never occupies a seat, and only seated living players issue commands.

Legal steps follow `packages/coup-engine/src/apply.ts` and `legalMoves.ts`: declare, pass, challenge, block, prove, concede, reveal, and return Exchange cards. Targeted actions are Coup, Assassinate, and Steal. Block roles are Duke vs Foreign Aid, Captain or Ambassador vs Steal, and Contessa vs Assassinate. Action claims are Duke/Tax, Assassin/Assassinate, Captain/Steal, Ambassador/Exchange.

## Scope

Every required assertion is checked at:

```
for 10 State, 6 Seat, exactly 15 Card, 3 Spectator, 6 Int
```

That is up to 10 ordered steps, 6 players, and exactly 15 cards. Integer bitwidth 6 is required so cardinalities through 15 do not overflow.

Non-vacuity runs:

- `LegalDeal` — 2 seats, 11 cards left in the Court deck
- `SixPlayerDeal` — 6 seats, 3 cards left in the Court deck
- `TenStepTrace` — a 10-state trace that includes at least one declared action

## Required assertions

| Assertion | Meaning |
| --- | --- |
| `NoCardDuplication` | no card belongs to two seats, or to both a seat and the deck |
| `ExactRoleCardinality` | always 3 of every role, 15 cards total |
| `ValidClaimAndBlockRelation` | every challenge targets an active claim; every block uses a legal counter-role |
| `NoSelfTargeting` | no action targets its own actor |
| `NoDeadActor` | no eliminated player (0 face-down cards) initiates or reacts |
| `RoomMembershipInvariant` | host and actors are seated; spectators stay off the felt |

## Analyzer results

Command: `bash formal/alloy/run.sh`

Alloy 6.2.0, solver `glucose`. Real model `coup.als`:

| Command | Expect | Result | Instances |
| --- | --- | --- | --- |
| `LegalDeal` | 1 | SAT | 1 |
| `SixPlayerDeal` | 1 | SAT | 1 |
| `TenStepTrace` | 1 | SAT | 1 (27859 ms) |
| `NoCardDuplication` | 0 | UNSAT | 0 |
| `ExactRoleCardinality` | 0 | UNSAT | 0 |
| `ValidClaimAndBlockRelation` | 0 | UNSAT | 0 |
| `NoSelfTargeting` | 0 | UNSAT | 0 |
| `NoDeadActor` | 0 | UNSAT | 0 |
| `RoomMembershipInvariant` | 0 | UNSAT | 0 |

All five required assertions, plus room membership, held with **0 counterexamples** at the stated scope.

## Mutation proof

`coup_mutation.als` is a broken variant of the same model:

1. `Declare` and `targetingShape` allow a living actor to target themselves.
2. `MutatedNoSelfTargeting` restates the real no-self-target property.
3. `BrokenNoTargetedActions` is an intentionally false assertion (`all st: State | no st.target`).

Alloy found counterexamples for both mutation commands (`expect 1`):

| Command | Expect | Result | Instances |
| --- | --- | --- | --- |
| `MutatedNoSelfTargeting` | 1 | SAT | 1 (28150 ms) |
| `BrokenNoTargetedActions` | 1 | SAT | 1 (15215 ms) |

The `MutatedNoSelfTargeting` instance includes `Assassinate` with `actor = Seat$2` and `target = Seat$2`. That is a concrete self-target the real engine rejects with `cannotTargetSelf`.

After the mutation run, the real model was checked again: every real assertion remained UNSAT, 0 counterexamples.

## How to reproduce

```bash
# Java 17+ required
bash formal/alloy/run.sh
```

The script stores the JAR under `formal/alloy/.alloy/` and writes instances plus `receipt.json` under `formal/alloy/out/`. Those paths are gitignored.

## Limits

This is bounded model checking, not an unbounded theorem. A clean result means Alloy found no counterexample inside 6 players, 15 cards, and 10 steps. Coin accounting, hidden-information projection, and WebSocket races are outside this relational model; they remain covered by the engine tests, fuzzer, and harness.
