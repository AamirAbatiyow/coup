------------------------------ MODULE MustCoup ------------------------------
(*
  Mandatory Coup at 10 or more coins.

  Code this describes:
    packages/coup-engine/src/apply.ts        applyAction
    packages/coup-engine/src/legalMoves.ts   actionCommands
    packages/coup-engine/src/types.ts        MUST_COUP_COINS, COUP_COST

  A living actor with 10 or more coins may only Coup. Every other
  action is rejected with mustCoup. Coup still requires 7 coins.
*)
EXTENDS Naturals, TLC

CONSTANTS MaxCoins, MustCoupCoins, CoupCost

ASSUME MaxCoins \in Nat /\ MaxCoins >= MustCoupCoins
ASSUME MustCoupCoins = 10
ASSUME CoupCost = 7

Actions == {"income", "foreignAid", "tax", "assassinate", "steal", "exchange", "coup"}

VARIABLES coins, lastAction, lastResult

vars == <<coins, lastAction, lastResult>>

Init ==
  /\ coins \in 0..MaxCoins
  /\ lastAction = "none"
  /\ lastResult = "none"

Try(action) ==
  /\ lastAction' = action
  /\ IF coins >= MustCoupCoins /\ action /= "coup" THEN
       /\ lastResult' = "mustCoup"
       /\ UNCHANGED coins
     ELSE IF action = "coup" /\ coins < CoupCost THEN
       /\ lastResult' = "insufficientCoins"
       /\ UNCHANGED coins
     ELSE IF action = "coup" THEN
       /\ coins' = coins - CoupCost
       /\ lastResult' = "ok"
     ELSE IF action = "assassinate" /\ coins < 3 THEN
       /\ lastResult' = "insufficientCoins"
       /\ UNCHANGED coins
     ELSE
       /\ lastResult' = "ok"
       /\ UNCHANGED coins

Next ==
  \/ /\ lastAction = "none"
     /\ \E action \in Actions: Try(action)
  \/ /\ lastAction /= "none"
     /\ UNCHANGED vars

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ coins \in 0..MaxCoins
  /\ lastAction \in (Actions \cup {"none"})
  /\ lastResult \in {"none", "ok", "mustCoup", "insufficientCoins"}

MustCoupRejectsOthers ==
  (lastAction \in (Actions \ {"coup"}) /\ lastResult = "ok") =>
    coins < MustCoupCoins

MustCoupWhenRich ==
  (lastAction /= "none" /\ lastAction /= "coup") =>
    (coins >= MustCoupCoins => lastResult = "mustCoup")

CoupPaysSeven ==
  (lastAction = "coup" /\ lastResult = "ok") =>
    coins <= MaxCoins - CoupCost

RichCannotIncome ==
  (lastAction = "income" /\ lastResult = "ok") => coins < MustCoupCoins

=============================================================================
