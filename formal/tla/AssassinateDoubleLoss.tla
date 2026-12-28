------------------------- MODULE AssassinateDoubleLoss -------------------------
(*
  Assassination timing and double-loss.

  Code this describes:
    packages/coup-engine/src/apply.ts
      applyAction (assassinate pays 3), applyChallenge, applyProve,
      applyConcede, applyBlock, loseInfluence, refundAssassinate,
      resolveAction (assassinate)

  Paths:
    1. Target challenges Assassin, actor proves, target loses 1.
       If the target still has influence, assassination continues
       and can remove a second influence.
    2. Target has 1 influence and loses the challenge: eliminated,
       no second reveal.
    3. Target bluffs Contessa and loses: lose 1, then assassination
       removes a second influence if still alive.
    4. Failed Assassin claim refunds the 3 coins and cancels.

  Bounds: target starts with 1 or 2 influence. Actor holds Assassin
  on the prove path and does not hold Assassin on the concede path.
*)
EXTENDS Naturals, TLC

VARIABLES
  phase,
  actorCoins,
  targetInf,
  actorHasAssassin,
  feePaid,
  firstLoss,
  secondLoss,
  refunded

vars == <<phase, actorCoins, targetInf, actorHasAssassin, feePaid, firstLoss, secondLoss, refunded>>

Init ==
  /\ phase = "idle"
  /\ actorCoins = 5
  /\ targetInf \in {1, 2}
  /\ actorHasAssassin \in BOOLEAN
  /\ feePaid = FALSE
  /\ firstLoss = 0
  /\ secondLoss = 0
  /\ refunded = FALSE

Declare ==
  /\ phase = "idle"
  /\ actorCoins >= 3
  /\ actorCoins' = actorCoins - 3
  /\ feePaid' = TRUE
  /\ phase' = "actionChallenge"
  /\ UNCHANGED <<targetInf, actorHasAssassin, firstLoss, secondLoss, refunded>>

TargetChallenges ==
  /\ phase = "actionChallenge"
  /\ phase' = "prove"
  /\ UNCHANGED <<actorCoins, targetInf, actorHasAssassin, feePaid, firstLoss, secondLoss, refunded>>

ActorProves ==
  /\ phase = "prove"
  /\ actorHasAssassin
  /\ targetInf' = targetInf - 1
  /\ firstLoss' = 1
  /\ phase' = IF targetInf - 1 = 0 THEN "eliminated" ELSE "block"
  /\ UNCHANGED <<actorCoins, actorHasAssassin, feePaid, secondLoss, refunded>>

ActorConcedes ==
  /\ phase = "prove"
  /\ actorCoins' = actorCoins + 3
  /\ feePaid' = FALSE
  /\ refunded' = TRUE
  /\ firstLoss' = 1
  /\ phase' = "cancelled"
  /\ UNCHANGED <<targetInf, actorHasAssassin, secondLoss>>

PassChallenge ==
  /\ phase = "actionChallenge"
  /\ phase' = "block"
  /\ UNCHANGED <<actorCoins, targetInf, actorHasAssassin, feePaid, firstLoss, secondLoss, refunded>>

TargetBlocksContessa ==
  /\ phase = "block"
  /\ phase' = "blockChallenge"
  /\ UNCHANGED <<actorCoins, targetInf, actorHasAssassin, feePaid, firstLoss, secondLoss, refunded>>

ActorChallengesBlock ==
  /\ phase = "blockChallenge"
  /\ phase' = "blockProve"
  /\ UNCHANGED <<actorCoins, targetInf, actorHasAssassin, feePaid, firstLoss, secondLoss, refunded>>

TargetLosesBlockChallenge ==
  /\ phase = "blockProve"
  /\ targetInf' = targetInf - 1
  /\ firstLoss' = 1
  /\ phase' = IF targetInf - 1 = 0 THEN "eliminated" ELSE "resolve"
  /\ UNCHANGED <<actorCoins, actorHasAssassin, feePaid, secondLoss, refunded>>

PassBlock ==
  /\ phase = "block"
  /\ phase' = "resolve"
  /\ UNCHANGED <<actorCoins, targetInf, actorHasAssassin, feePaid, firstLoss, secondLoss, refunded>>

ResolveAssassination ==
  /\ phase = "resolve"
  /\ targetInf > 0
  /\ targetInf' = targetInf - 1
  /\ secondLoss' = 1
  /\ phase' = "done"
  /\ UNCHANGED <<actorCoins, actorHasAssassin, feePaid, firstLoss, refunded>>

SkipDeadTarget ==
  /\ phase = "eliminated"
  /\ targetInf = 0
  /\ phase' = "done"
  /\ UNCHANGED <<actorCoins, targetInf, actorHasAssassin, feePaid, firstLoss, secondLoss, refunded>>

FinishCancel ==
  /\ phase = "cancelled"
  /\ phase' = "done"
  /\ UNCHANGED <<actorCoins, targetInf, actorHasAssassin, feePaid, firstLoss, secondLoss, refunded>>

Done ==
  /\ phase = "done"
  /\ UNCHANGED vars

Next ==
  \/ Declare
  \/ TargetChallenges
  \/ ActorProves
  \/ ActorConcedes
  \/ PassChallenge
  \/ TargetBlocksContessa
  \/ ActorChallengesBlock
  \/ TargetLosesBlockChallenge
  \/ PassBlock
  \/ ResolveAssassination
  \/ SkipDeadTarget
  \/ FinishCancel
  \/ Done

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ phase \in {"idle", "actionChallenge", "prove", "block", "blockChallenge",
                "blockProve", "resolve", "eliminated", "cancelled", "done"}
  /\ actorCoins \in 0..5
  /\ targetInf \in 0..2
  /\ actorHasAssassin \in BOOLEAN
  /\ feePaid \in BOOLEAN
  /\ firstLoss \in 0..1
  /\ secondLoss \in 0..1
  /\ refunded \in BOOLEAN

FeeStaysSpentWhenClaimStands ==
  (phase \in {"block", "blockChallenge", "blockProve", "resolve", "eliminated"} /\ firstLoss = 1) =>
    /\ feePaid
    /\ ~refunded
    /\ actorCoins = 2

RefundOnlyWhenClaimFails ==
  refunded =>
    /\ phase \in {"cancelled", "done"}
    /\ actorCoins = 5
    /\ ~feePaid

NoSecondPromptWhenEliminated ==
  phase = "eliminated" =>
    /\ targetInf = 0
    /\ secondLoss = 0

DoubleLossWhenStillAlive ==
  (phase = "done" /\ firstLoss = 1 /\ secondLoss = 1) =>
    /\ targetInf = 0
    /\ feePaid
    /\ actorCoins = 2

AtMostTwoLosses ==
  firstLoss + secondLoss <= 2

EliminatedHasNoInfluence ==
  phase \in {"eliminated"} => targetInf = 0

=============================================================================
