# Coup

Online multiplayer Coup card game.

## Rules engine

The verified rules engine lives in `packages/coup-engine`. The rules contract is `docs/COUP_RULES_SPEC.md`.

```
npm install
npm test
npm run fuzz
```

`npm test` builds the engine, runs the edge-case suite, and plays 2,000 seeded games. `npm run fuzz` plays 100,000 random and adversarial 2 to 6 player games and checks card, coin, deadlock, hidden-information, and winner invariants after every transition.
