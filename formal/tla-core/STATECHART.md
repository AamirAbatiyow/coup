# Coup engine statechart

This chart follows `Phase` in `packages/coup-engine/src/types.ts` and the
transition matrix in `docs/COUP_RULES_SPEC.md`. The TLA+ actions in `Coup.tla`
use the same phase names.

```mermaid
stateDiagram-v2
    [*] --> awaitAction: createGame

    awaitAction --> awaitAction: Income / resolveAction
    awaitAction --> awaitBlock: Foreign Aid / openBlockOrResolve
    awaitAction --> awaitLoseInfluence: Coup / pay 7, resolveAction
    awaitAction --> gameOver: Coup that eliminates the last opponent
    awaitAction --> awaitActionChallenge: Tax, Assassinate, Steal, Exchange

    awaitActionChallenge --> awaitActionChallenge: pass, pending remain
    awaitActionChallenge --> awaitBlock: last pass, action is blockable
    awaitActionChallenge --> awaitAction: last pass, Tax/Exchange resolve
    awaitActionChallenge --> awaitExchange: last pass, Exchange claim stands
    awaitActionChallenge --> awaitProve: challenge

    awaitProve --> awaitLoseInfluence: prove or concede
    awaitProve --> awaitBlock: prove stands, action is blockable
    awaitProve --> awaitExchange: Ambassador prove stands
    awaitProve --> awaitAction: failed action claim, turn ends
    awaitProve --> awaitAction: successful block prove

    awaitBlock --> awaitBlock: pass, pending remain
    awaitBlock --> awaitAction: last pass, action resolves
    awaitBlock --> awaitExchange: last pass, Exchange resolves
    awaitBlock --> awaitBlockChallenge: block

    awaitBlockChallenge --> awaitBlockChallenge: pass, pending remain
    awaitBlockChallenge --> awaitAction: last pass, action cancelled
    awaitBlockChallenge --> awaitProve: challenge

    awaitLoseInfluence --> awaitAction: reveal, then endTurn
    awaitLoseInfluence --> awaitBlock: reveal, then openBlockOrResolve
    awaitLoseInfluence --> awaitExchange: reveal, then Exchange resolves
    awaitLoseInfluence --> gameOver: reveal leaves one living player

    awaitExchange --> awaitAction: returnCards, endTurn
    awaitExchange --> gameOver: returnCards leaves one living player

    gameOver --> gameOver: stutter (no commands accepted)
```

## Guards encoded in the model

- `awaitAction` with `coins >= 10`: only Coup (`applyAction` / `actionCommands`)
- Coup requires 7 coins; Assassinate requires 3 and pays immediately
- Income, Foreign Aid, and Coup skip the challenge window
- Foreign Aid, Steal, and Assassinate open a block window after any challenge
- A player with one remaining influence auto-reveals in `loseInfluence`
- `gameOver` accepts no engine command; TLC uses an explicit stutter step
