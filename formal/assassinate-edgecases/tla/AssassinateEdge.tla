--------------------------- MODULE AssassinateEdge ---------------------------
(***************************************************************************)
(* Formal model of Coup Assassinate / Contessa / challenge / lose-influence *)
(* resolution, transcribed from packages/coup-engine/src/apply.ts.          *)
(*                                                                         *)
(* Players: A = assassin actor, T = target, C = third party.               *)
(* Scenario = "SAFETY" explores every legal interleaving from the paid     *)
(* Assassinate declaration. Named scenarios force one edge-case script.    *)
(* Mutant injects a deliberate protocol bug so TLC must fail.               *)
(***************************************************************************)
EXTENDS Naturals, Sequences, FiniteSets, TLC

CONSTANTS A, T, C, Scenario, Mutant

Players == {A, T, C}

ASSUME A # T /\ T # C /\ A # C
ASSUME Scenario \in {
  "SAFETY", "EC1", "EC2", "EC3", "EC4A", "EC4B", "EC5A", "EC5B", "EC6"
}
ASSUME Mutant \in {
  "none", "refundOnContessa", "deadPrompt", "skipSecondHit", "noRefundOnChallenge"
}

Bank == 50
StartACoins == 5
PaidACoins == 2
Fee == 3

VARIABLE st
vars == <<st>>

WaitingPhases == {
  "awaitActionChallenge",
  "awaitProve",
  "awaitBlock",
  "awaitBlockChallenge",
  "awaitLoseInfluence"
}

-----------------------------------------------------------------------------
(* Coin / influence helpers. Eliminated players return remaining coins.     *)

RevealInf(inf, p) == [inf EXCEPT ![p] = inf[p] - 1]

RECURSIVE ReturnDeadCoins(_, _, _)
ReturnDeadCoins(inf, coins, treasury) ==
  LET dead == {p \in Players : inf[p] = 0 /\ coins[p] > 0}
  IN IF dead = {}
     THEN [inf |-> inf, coins |-> coins, treasury |-> treasury]
     ELSE LET p == CHOOSE q \in dead : TRUE
              rest == ReturnDeadCoins(inf, [coins EXCEPT ![p] = 0], treasury + coins[p])
          IN rest

ApplyReveal(s, p) ==
  LET inf1 == RevealInf(s.inf, p)
      settled == ReturnDeadCoins(inf1, s.coins, s.treasury)
  IN [s EXCEPT !.inf = settled.inf,
               !.coins = settled.coins,
               !.treasury = settled.treasury]

RefundFee(s) ==
  IF s.feeHeld
  THEN [s EXCEPT !.coins = [s.coins EXCEPT ![A] = s.coins[A] + Fee],
                 !.treasury = s.treasury - Fee,
                 !.feeHeld = FALSE,
                 !.refunded = TRUE]
  ELSE s

-----------------------------------------------------------------------------
(* Continuations and automatic stabilization, matching loseInfluence /     *)
(* runContinuation / openBlockOrResolve / resolveAction in apply.ts.       *)

RECURSIVE Stabilize(_)

EndTurn(s) ==
  [s EXCEPT !.phase = "done",
            !.pending = {},
            !.losePlayer = A,
            !.loseThen = "endTurn"]

ResolveHit(s) ==
  IF s.inf[T] = 0
  THEN EndTurn(s)
  ELSE [s EXCEPT !.phase = "awaitLoseInfluence",
                 !.losePlayer = T,
                 !.loseThen = "endTurn",
                 !.pending = {},
                 !.hitApplied = TRUE]

OpenBlockOrResolve(s) ==
  IF s.inf[T] = 0
  THEN EndTurn(s)
  ELSE [s EXCEPT !.phase = "awaitBlock",
                 !.pending = {T},
                 !.losePlayer = A,
                 !.loseThen = "endTurn"]

ApplyThen(s, then) ==
  CASE then = "endTurn" -> EndTurn(s)
    [] then = "openBlock" -> OpenBlockOrResolve(s)
    [] then = "resolveHit" -> ResolveHit(s)
    [] then = "blockOk" ->
         IF Mutant = "refundOnContessa"
         THEN EndTurn([RefundFee(s) EXCEPT !.contessaStood = TRUE])
         ELSE EndTurn([s EXCEPT !.contessaStood = TRUE])
    [] then = "afterFailedBlock" ->
         IF Mutant = "skipSecondHit"
         THEN EndTurn(s)
         ELSE ResolveHit(s)
    [] OTHER -> EndTurn(s)

LoseInfluence(s, p, then) ==
  IF s.inf[p] = 0
  THEN ApplyThen(s, then)
  ELSE IF s.inf[p] = 1
       THEN IF Mutant = "deadPrompt"
            THEN [ApplyReveal(s, p) EXCEPT !.phase = "awaitLoseInfluence",
                                           !.losePlayer = p,
                                           !.loseThen = then,
                                           !.pending = {}]
            ELSE ApplyThen(ApplyReveal(s, p), then)
       ELSE [s EXCEPT !.phase = "awaitLoseInfluence",
                      !.losePlayer = p,
                      !.loseThen = then,
                      !.pending = {}]

Stabilize(s) ==
  IF s.phase = "awaitLoseInfluence" /\ s.inf[s.losePlayer] = 0
  THEN IF Mutant = "deadPrompt"
       THEN s
       ELSE Stabilize(ApplyThen(s, s.loseThen))
  ELSE IF s.phase = "awaitLoseInfluence" /\ s.inf[s.losePlayer] = 1
       THEN Stabilize(LoseInfluence(s, s.losePlayer, s.loseThen))
  ELSE IF s.phase = "awaitBlock" /\ s.inf[T] = 0
       THEN Stabilize(EndTurn(s))
  ELSE s

-----------------------------------------------------------------------------
(* Initial paid Assassinate declaration.                                   *)

BaseState(tInf, cInf, aHas, tHas) ==
  [ inf |-> [p \in Players |-> IF p = T THEN tInf ELSE IF p = C THEN cInf ELSE 2],
    coins |-> [p \in Players |-> IF p = A THEN PaidACoins ELSE 2],
    treasury |-> 44,
    hasAssassin |-> aHas,
    hasContessa |-> tHas,
    phase |-> "awaitActionChallenge",
    pending |-> {T, C},
    claimant |-> A,
    challenger |-> T,
    claimSource |-> "action",
    losePlayer |-> A,
    loseThen |-> "endTurn",
    feeHeld |-> TRUE,
    refunded |-> FALSE,
    assassinClaimFailed |-> FALSE,
    contessaStood |-> FALSE,
    hitApplied |-> FALSE,
    scriptStep |-> 1 ]

SafetyInit ==
  \/ \E tInf \in {1, 2} :
       \E cInf \in {1, 2} :
         \E aHas \in BOOLEAN :
           \E tHas \in BOOLEAN :
             st = BaseState(tInf, cInf, aHas, tHas)

ScenarioInit ==
  CASE Scenario = "EC1"  -> st = BaseState(2, 2, TRUE,  FALSE)
    [] Scenario = "EC2"  -> st = BaseState(1, 2, TRUE,  FALSE)
    [] Scenario = "EC3"  -> st = BaseState(2, 2, TRUE,  TRUE)
    [] Scenario = "EC4A" -> st = BaseState(2, 2, TRUE,  FALSE)
    [] Scenario = "EC4B" -> st = BaseState(1, 2, TRUE,  FALSE)
    [] Scenario = "EC5A" -> st = BaseState(2, 2, TRUE,  TRUE)
    [] Scenario = "EC5B" -> st = BaseState(2, 2, TRUE,  TRUE)
    [] Scenario = "EC6"  -> st = BaseState(2, 2, FALSE, TRUE)
    [] OTHER             -> SafetyInit

Init == ScenarioInit

-----------------------------------------------------------------------------
(* Player commands.                                                        *)

CanPass(s, p) ==
  /\ s.phase \in {"awaitActionChallenge", "awaitBlock", "awaitBlockChallenge"}
  /\ p \in s.pending

DoPass(s, p) ==
  LET pending1 == s.pending \ {p}
  IN IF pending1 # {}
     THEN Stabilize([s EXCEPT !.pending = pending1])
     ELSE IF s.phase = "awaitActionChallenge"
          THEN Stabilize(OpenBlockOrResolve([s EXCEPT !.pending = {}]))
          ELSE IF s.phase = "awaitBlock"
               THEN Stabilize(ResolveHit([s EXCEPT !.pending = {}]))
               ELSE LET stood == [s EXCEPT !.pending = {},
                                           !.contessaStood = TRUE]
                    IN IF Mutant = "refundOnContessa"
                       THEN Stabilize(EndTurn(RefundFee(stood)))
                       ELSE Stabilize(EndTurn(stood))

CanChallenge(s, p) ==
  /\ s.phase \in {"awaitActionChallenge", "awaitBlockChallenge"}
  /\ p \in s.pending

DoChallenge(s, p) ==
  Stabilize([s EXCEPT !.phase = "awaitProve",
                      !.challenger = p,
                      !.claimant = IF s.phase = "awaitActionChallenge" THEN A ELSE T,
                      !.claimSource = IF s.phase = "awaitActionChallenge" THEN "action" ELSE "block",
                      !.pending = {}])

CanBlock(s, p) ==
  /\ s.phase = "awaitBlock"
  /\ p \in s.pending
  /\ p = T

DoBlock(s) ==
  LET others == {p \in Players : p # T /\ s.inf[p] > 0}
  IN IF others = {}
     THEN LET stood == [s EXCEPT !.contessaStood = TRUE, !.pending = {}]
          IN IF Mutant = "refundOnContessa"
             THEN Stabilize(EndTurn(RefundFee(stood)))
             ELSE Stabilize(EndTurn(stood))
     ELSE Stabilize([s EXCEPT !.phase = "awaitBlockChallenge",
                              !.pending = others,
                              !.claimant = T,
                              !.claimSource = "block"])

CanProve(s) ==
  /\ s.phase = "awaitProve"
  /\ \/ /\ s.claimSource = "action" /\ s.hasAssassin
     \/ /\ s.claimSource = "block"  /\ s.hasContessa

DoProve(s) ==
  LET then == IF s.claimSource = "action" THEN "openBlock" ELSE "blockOk"
      stood == IF s.claimSource = "block"
               THEN [s EXCEPT !.contessaStood = TRUE]
               ELSE s
  IN Stabilize(LoseInfluence(stood, s.challenger, then))

CanConcede(s) ==
  s.phase = "awaitProve"

DoConcede(s) ==
  IF s.claimSource = "action"
  THEN LET refunded == IF Mutant = "noRefundOnChallenge"
                       THEN s
                       ELSE RefundFee(s)
           failed == [refunded EXCEPT !.assassinClaimFailed = TRUE]
       IN Stabilize(LoseInfluence(failed, s.claimant, "endTurn"))
  ELSE Stabilize(LoseInfluence(s, s.claimant, "afterFailedBlock"))

CanReveal(s, p) ==
  /\ s.phase = "awaitLoseInfluence"
  /\ p = s.losePlayer
  /\ s.inf[p] = 2

DoReveal(s, p) ==
  Stabilize(ApplyThen(ApplyReveal(s, p), s.loseThen))

ApplyCmd(s, cmd) ==
  CASE cmd.kind = "pass"      -> DoPass(s, cmd.player)
    [] cmd.kind = "challenge" -> DoChallenge(s, cmd.player)
    [] cmd.kind = "block"     -> DoBlock(s)
    [] cmd.kind = "prove"     -> DoProve(s)
    [] cmd.kind = "concede"   -> DoConcede(s)
    [] cmd.kind = "reveal"    -> DoReveal(s, cmd.player)
    [] OTHER                  -> s

CmdEnabled(s, cmd) ==
  CASE cmd.kind = "pass"      -> CanPass(s, cmd.player)
    [] cmd.kind = "challenge" -> CanChallenge(s, cmd.player)
    [] cmd.kind = "block"     -> CanBlock(s, cmd.player)
    [] cmd.kind = "prove"     -> CanProve(s)
    [] cmd.kind = "concede"   -> CanConcede(s)
    [] cmd.kind = "reveal"    -> CanReveal(s, cmd.player)
    [] OTHER                  -> FALSE

-----------------------------------------------------------------------------
(* Scripts for the named edge cases. Auto-reveals are not script steps.    *)

Script ==
  CASE Scenario = "EC1" ->
         << [kind |-> "challenge", player |-> T],
            [kind |-> "prove", player |-> A],
            [kind |-> "reveal", player |-> T],
            [kind |-> "pass", player |-> T] >>
    [] Scenario = "EC2" ->
         << [kind |-> "challenge", player |-> T],
            [kind |-> "prove", player |-> A] >>
    [] Scenario = "EC3" ->
         << [kind |-> "challenge", player |-> C],
            [kind |-> "prove", player |-> A],
            [kind |-> "reveal", player |-> C],
            [kind |-> "block", player |-> T],
            [kind |-> "pass", player |-> A],
            [kind |-> "pass", player |-> C] >>
    [] Scenario = "EC4A" ->
         << [kind |-> "pass", player |-> T],
            [kind |-> "pass", player |-> C],
            [kind |-> "block", player |-> T],
            [kind |-> "challenge", player |-> A],
            [kind |-> "concede", player |-> T],
            [kind |-> "reveal", player |-> T] >>
    [] Scenario = "EC4B" ->
         << [kind |-> "pass", player |-> T],
            [kind |-> "pass", player |-> C],
            [kind |-> "block", player |-> T],
            [kind |-> "challenge", player |-> A],
            [kind |-> "concede", player |-> T] >>
    [] Scenario = "EC5A" ->
         << [kind |-> "pass", player |-> T],
            [kind |-> "pass", player |-> C],
            [kind |-> "block", player |-> T],
            [kind |-> "pass", player |-> A],
            [kind |-> "pass", player |-> C] >>
    [] Scenario = "EC5B" ->
         << [kind |-> "pass", player |-> T],
            [kind |-> "pass", player |-> C],
            [kind |-> "block", player |-> T],
            [kind |-> "challenge", player |-> A],
            [kind |-> "prove", player |-> T],
            [kind |-> "reveal", player |-> A] >>
    [] Scenario = "EC6" ->
         << [kind |-> "challenge", player |-> T],
            [kind |-> "concede", player |-> A],
            [kind |-> "reveal", player |-> A] >>
    [] OTHER -> << >>

ScriptedNext ==
  /\ Scenario # "SAFETY"
  /\ st.phase # "done"
  /\ st.scriptStep <= Len(Script)
  /\ LET cmd == Script[st.scriptStep]
     IN /\ CmdEnabled(st, cmd)
        /\ st' = [ApplyCmd(st, cmd) EXCEPT !.scriptStep = st.scriptStep + 1]

SafetyNext ==
  /\ Scenario = "SAFETY"
  /\ st.phase # "done"
  /\ \/ \E p \in Players :
          CanPass(st, p) /\ st' = DoPass(st, p)
     \/ \E p \in Players :
          CanChallenge(st, p) /\ st' = DoChallenge(st, p)
     \/ \E p \in Players :
          CanBlock(st, p) /\ st' = DoBlock(st)
     \/ CanProve(st) /\ st' = DoProve(st)
     \/ CanConcede(st) /\ st' = DoConcede(st)
     \/ \E p \in Players :
          CanReveal(st, p) /\ st' = DoReveal(st, p)

DoneStutter ==
  /\ st.phase = "done"
  /\ UNCHANGED vars

Next == SafetyNext \/ ScriptedNext \/ DoneStutter

Spec == Init /\ [][Next]_vars

-----------------------------------------------------------------------------
(* Invariants                                                              *)

TypeOK ==
  /\ st.inf \in [Players -> 0..2]
  /\ st.coins \in [Players -> 0..Bank]
  /\ st.treasury \in 0..Bank
  /\ st.hasAssassin \in BOOLEAN
  /\ st.hasContessa \in BOOLEAN
  /\ st.phase \in WaitingPhases \cup {"done"}
  /\ st.pending \subseteq Players
  /\ st.claimant \in Players
  /\ st.challenger \in Players
  /\ st.claimSource \in {"action", "block"}
  /\ st.losePlayer \in Players
  /\ st.loseThen \in {"endTurn", "openBlock", "resolveHit", "blockOk", "afterFailedBlock"}
  /\ st.feeHeld \in BOOLEAN
  /\ st.refunded \in BOOLEAN
  /\ st.assassinClaimFailed \in BOOLEAN
  /\ st.contessaStood \in BOOLEAN
  /\ st.hitApplied \in BOOLEAN
  /\ st.scriptStep \in 1..8

CoinConservation ==
  st.coins[A] + st.coins[T] + st.coins[C] + st.treasury = Bank

NoDeadLosePrompt ==
  st.phase = "awaitLoseInfluence" => st.inf[st.losePlayer] > 0

NoDeadPending ==
  \A p \in st.pending : st.inf[p] > 0

DeadHaveNoCoins ==
  \A p \in Players : st.inf[p] = 0 => st.coins[p] = 0

FeeAccounting ==
  /\ st.refunded => ~st.feeHeld
  /\ st.assassinClaimFailed => st.refunded
  /\ st.contessaStood => ~st.refunded
  /\ st.phase = "done" /\ st.assassinClaimFailed /\ st.inf[A] > 0 =>
       st.coins[A] = StartACoins
  /\ st.phase = "done" /\ ~st.assassinClaimFailed /\ st.inf[A] > 0 =>
       st.coins[A] = PaidACoins
  /\ st.phase = "done" /\ st.contessaStood =>
       st.coins[A] = PaidACoins

Safety ==
  /\ TypeOK
  /\ CoinConservation
  /\ NoDeadLosePrompt
  /\ NoDeadPending
  /\ DeadHaveNoCoins
  /\ FeeAccounting

(* At the end of a scripted scenario the required outcome holds.           *)
ScenarioOutcome ==
  \/ Scenario = "SAFETY"
  \/ st.phase # "done"
  \/ /\ Scenario = "EC1"
        /\ st.inf[T] = 0
        /\ st.coins[A] = PaidACoins
        /\ st.hitApplied
        /\ ~st.refunded
     \/ /\ Scenario = "EC2"
        /\ st.inf[T] = 0
        /\ st.coins[A] = PaidACoins
        /\ st.phase = "done"
        /\ ~st.refunded
     \/ /\ Scenario = "EC3"
        /\ st.inf[C] = 1
        /\ st.inf[T] = 2
        /\ st.contessaStood
        /\ st.coins[A] = PaidACoins
        /\ ~st.refunded
     \/ /\ Scenario = "EC4A"
        /\ st.inf[T] = 0
        /\ st.coins[A] = PaidACoins
        /\ st.hitApplied
        /\ ~st.refunded
     \/ /\ Scenario = "EC4B"
        /\ st.inf[T] = 0
        /\ st.coins[A] = PaidACoins
        /\ st.phase = "done"
        /\ ~st.refunded
     \/ /\ Scenario = "EC5A"
        /\ st.inf[T] = 2
        /\ st.contessaStood
        /\ st.coins[A] = PaidACoins
        /\ ~st.refunded
     \/ /\ Scenario = "EC5B"
        /\ st.inf[T] = 2
        /\ st.inf[A] = 1
        /\ st.contessaStood
        /\ st.coins[A] = PaidACoins
        /\ ~st.refunded
     \/ /\ Scenario = "EC6"
        /\ st.inf[A] = 1
        /\ st.inf[T] = 2
        /\ st.assassinClaimFailed
        /\ st.refunded
        /\ st.coins[A] = StartACoins

ScriptFinished ==
  \/ Scenario = "SAFETY"
  \/ st.phase # "done"
  \/ st.scriptStep = Len(Script) + 1

Inv == Safety /\ ScenarioOutcome /\ ScriptFinished

=============================================================================
