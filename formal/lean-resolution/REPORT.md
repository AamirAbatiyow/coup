# Lean resolution report

Package: `formal/lean-resolution`
Toolchain: `leanprover/lean4:v4.37.1`

The package models Coup's declare, challenge, block, and block-challenge tree and checks the resolution theorems in the Lean kernel.

## Checked claims

- Income, Foreign Aid, and Coup are unchallengeable. `unchallengeable_cannot_be_challenged` shows a successful declare of those actions never opens an action-challenge window, and every later `challenge` is rejected.
- Income, Coup, Tax, and Exchange are unblockable. `unblockable_cannot_be_blocked` shows those declares never open a block window, and every `block` is rejected.
- Tax claims Duke, Assassinate claims Assassin and is blocked by Contessa, Steal claims Captain and is blocked by Captain or Ambassador, Exchange claims Ambassador, and Foreign Aid is blocked by Duke.
- A player with 10 or more coins must Coup. `must_coup_at_ten` rejects every other declare.
- `challenge_soundness`: a matching proof makes the challenger lose influence and swaps the proved card; a missing role rejects every proof, and a concede makes the actor lose influence and cancels the action.
- `assassinate_coin_accounting`: Assassinate pays 3 on declare. Those coins return only when the Assassin claim itself is successfully challenged. A standing Contessa block does not refund them.
- `phase_transition_soundness`: every successful step lands in a well-formed phase.

## Axiom output

Command: `lake env lean CoupResolution/CheckAxioms.lean`

```
'CoupResolution.unchallengeable_cannot_be_challenged' depends on axioms: [propext, Classical.choice, Quot.sound]
'CoupResolution.unblockable_cannot_be_blocked' depends on axioms: [propext, Classical.choice, Quot.sound]
'CoupResolution.challenge_soundness' depends on axioms: [propext, Classical.choice, Quot.sound]
'CoupResolution.assassinate_coin_accounting' depends on axioms: [propext, Classical.choice, Quot.sound]
'CoupResolution.phase_transition_soundness' depends on axioms: [propext, Classical.choice, Quot.sound]
'CoupResolution.must_coup_at_ten' depends on axioms: [propext, Classical.choice]
```

The printed axioms are the standard Lean axioms `propext`, `Classical.choice`, and `Quot.sound`. The build rejects `sorry`, `native_decide`, `sorryAx`, and `Lean.ofReduceBool`.

## Mutation checks

`./mutation-check.sh` edits `CoupResolution/Rules.lean`, expects `lake build CoupResolution.Theorems` to fail, then restores the file. The rejected mutations are:

- disable the Assassinate refund after a failed Assassin claim
- refund Assassinate after a successful block
- make Income claim Duke
- make Tax blockable by Duke

## Reproduce

```bash
cd formal/lean-resolution
./run.sh
./mutation-check.sh
```
