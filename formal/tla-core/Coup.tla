------------------------------ MODULE Coup ------------------------------
(***************************************************************************
  TLA+ model of the Coup engine state machine in this repository.

  Source of truth (1-to-1 mapping; see REPORT.md):
    packages/coup-engine/src/types.ts          GameState, Phase, Command, Action
    packages/coup-engine/src/createGame.ts     createGame / startingCoins
    packages/coup-engine/src/apply.ts          apply and every command handler
    packages/coup-engine/src/legalMoves.ts     legalMoves / actionCommands
    packages/coup-engine/src/query.ts          claimedRoleForAction, legalBlockRoles,
                                               nextLivingActor, collectAllCards
    packages/coup-engine/src/invariants.ts     checkInvariants
    packages/coup-engine/src/cards.ts          COPIES_PER_ROLE, CARD_COUNT
    packages/coup-engine/src/rng.ts            shuffle / drawCards

  Abstractions required for TLC termination, documented in REPORT.md:
    * Card ids are abstracted. After that abstraction, two cards of the same
      role are indistinguishable, so hands, revealed piles, the court deck,
      and Exchange draws are role bags. prove/reveal choose a held role,
      which is equivalent to the engine choosing an influenceIndex whose
      card has that role.
    * shuffle()+draw is a nondeterministic draw from the court bag.
    * GameState.turn is omitted: no guard in apply.ts / legalMoves.ts reads it.
    * GameState.bank is the CONSTANT Bank.
    * The opening deal is fixed; later prove/Exchange draws still remix roles.

  Bounds are supplied by the TLC configuration (NumPlayers, Bank).
 ***************************************************************************)

EXTENDS Naturals, Sequences, FiniteSets, TLC

CONSTANTS Bank, NumPlayers

ASSUME Bank \in Nat /\ Bank >= 3
ASSUME NumPlayers \in 2..6

PlayerOrder == SubSeq(<<"p1", "p2", "p3", "p4", "p5", "p6">>, 1, NumPlayers)

Roles == {"duke", "assassin", "captain", "ambassador", "contessa"}
COPIES_PER_ROLE == 3
CARD_COUNT == 15
COUP_COST == 7
ASSASSINATE_COST == 3
MUST_COUP_COINS == 10

Players == {PlayerOrder[i] : i \in 1..Len(PlayerOrder)}
NoPlayer == "none"
NoRole == "none"
NoAction == "none"

Min(a, b) == IF a < b THEN a ELSE b

EmptyBag == [r \in Roles |-> 0]
FullDeck == [r \in Roles |-> COPIES_PER_ROLE]
BagCount(b) == b["duke"] + b["assassin"] + b["captain"]
               + b["ambassador"] + b["contessa"]
BagAdd(b, r) == [b EXCEPT ![r] = @ + 1]
BagSub(b, r) == [b EXCEPT ![r] = @ - 1]
BagNonNeg(b) == \A r \in Roles: b[r] >= 0
BagOf2(r1, r2) == BagAdd(BagAdd(EmptyBag, r1), r2)

OnlyRole(b) == CHOOSE r \in Roles: b[r] > 0

IndexOf(p) == CHOOSE i \in 1..Len(PlayerOrder): PlayerOrder[i] = p

StartCoins(p) ==
  IF NumPlayers = 2 /\ p = PlayerOrder[1] THEN 1 ELSE 2

PaidStart == IF NumPlayers = 2 THEN 3 ELSE 2 * NumPlayers

VARIABLES
  coins,            \* PlayerState.coins
  influences,       \* PlayerState.influences as role bags
  revealed,         \* PlayerState.revealed as role bags
  deck,             \* GameState.deck as a role bag
  treasury,         \* GameState.treasury
  phase,            \* Phase.kind
  actor,            \* GameState.actor
  pendingAction,    \* Phase.action.kind
  pendingTarget,    \* Phase.action.target
  claimedRole,      \* Phase.claimedRole
  pending,          \* Phase.pending
  claimant,         \* awaitProve.claimant
  challenger,       \* awaitProve.challenger
  challengeSource,  \* awaitProve.source
  blocker,          \* awaitBlockChallenge.blocker
  losePlayer,       \* awaitLoseInfluence.player
  continuation,     \* awaitLoseInfluence.then
  drawn,            \* awaitExchange.drawn as a role bag
  winner,           \* gameOver.winner
  lastDeclared,     \* history for MandatoryCoupAtTen
  coinsAtDeclare    \* history for MandatoryCoupAtTen

vars == <<coins, influences, revealed, deck, treasury, phase, actor,
          pendingAction, pendingTarget, claimedRole, pending, claimant,
          challenger, challengeSource, blocker, losePlayer, continuation,
          drawn, winner, lastDeclared, coinsAtDeclare>>

Alive(p) == BagCount(influences[p]) > 0
Living == {p \in Players: Alive(p)}
LivingCount == Cardinality(Living)
OtherLiving(p) == {q \in Living: q # p}

RECURSIVE NextLivingIdx(_, _)
NextLivingIdx(fromIdx, steps) ==
  IF steps > Len(PlayerOrder) THEN fromIdx
  ELSE LET n == Len(PlayerOrder)
           i == ((fromIdx + steps - 1) % n) + 1
           q == PlayerOrder[i]
       IN IF Alive(q) THEN i ELSE NextLivingIdx(fromIdx, steps + 1)

NextLiving(from) == PlayerOrder[NextLivingIdx(IndexOf(from), 1)]

ClaimedRoleForAction(kind) ==
  CASE kind = "tax" -> "duke"
    [] kind = "assassinate" -> "assassin"
    [] kind = "steal" -> "captain"
    [] kind = "exchange" -> "ambassador"
    [] OTHER -> NoRole

LegalBlockRoles(kind) ==
  CASE kind = "foreignAid" -> {"duke"}
    [] kind = "steal" -> {"captain", "ambassador"}
    [] kind = "assassinate" -> {"contessa"}
    [] OTHER -> {}

IsBlockable(kind) == LegalBlockRoles(kind) # {}

NullContinuation ==
  [kind |-> "none", action |-> NoAction, target |-> NoPlayer, actor |-> NoPlayer]

RECURSIVE NextLivingFromIdx(_, _, _)
NextLivingFromIdx(inf, fromIdx, steps) ==
  IF steps > Len(PlayerOrder) THEN fromIdx
  ELSE LET n == Len(PlayerOrder)
           i == ((fromIdx + steps - 1) % n) + 1
           q == PlayerOrder[i]
       IN IF BagCount(inf[q]) > 0 THEN i
          ELSE NextLivingFromIdx(inf, fromIdx, steps + 1)

NextLivingFrom(inf, from) ==
  PlayerOrder[NextLivingFromIdx(inf, IndexOf(from), 1)]

LiveSet(inf) == {p \in Players: BagCount(inf[p]) > 0}

ClearWindows(st) ==
  [st EXCEPT !.claimedRole = NoRole,
             !.pending = {},
             !.claimant = NoPlayer,
             !.challenger = NoPlayer,
             !.challengeSource = "none",
             !.blocker = NoPlayer,
             !.losePlayer = NoPlayer,
             !.continuation = NullContinuation,
             !.drawn = EmptyBag,
             !.winner = NoPlayer]

AfterEndTurn(st, fromActor) ==
  LET live == LiveSet(st.influences)
      cleared == [ClearWindows(st) EXCEPT !.pendingAction = NoAction,
                                          !.pendingTarget = NoPlayer]
  IN IF Cardinality(live) = 1 THEN
       [cleared EXCEPT !.phase = "gameOver",
                       !.winner = CHOOSE p \in live: TRUE,
                       !.actor = fromActor]
     ELSE
       [cleared EXCEPT !.phase = "awaitAction",
                       !.actor = NextLivingFrom(st.influences, fromActor)]

RefundAssassinateOn(st, act, kind) ==
  IF kind # "assassinate" THEN st
  ELSE [st EXCEPT !.coins[act] = @ + ASSASSINATE_COST,
                  !.treasury = @ - ASSASSINATE_COST]

EligibleBlockersOf(inf, act, kind, tgt) ==
  LET live == LiveSet(inf)
  IN IF kind = "foreignAid" THEN {p \in live: p # act}
     ELSE IF kind \in {"steal", "assassinate"} /\ tgt \in live THEN {tgt}
     ELSE {}

CanDraw2(d, r1, r2) ==
  /\ r1 \in Roles /\ r2 \in Roles
  /\ d[r1] > 0
  /\ IF r1 = r2 THEN d[r2] > 1 ELSE d[r2] > 0

NeedsExchangeDraw(st) ==
  /\ st.phase = "awaitExchange"
  /\ BagCount(st.drawn) = 0

FinishExchangeDraw(st, r1, r2) ==
  [st EXCEPT !.deck = BagSub(BagSub(st.deck, r1), r2),
             !.drawn = BagOf2(r1, r2),
             !.phase = "awaitExchange"]

RECURSIVE ResolveOn(_, _, _, _)
RECURSIVE LoseOn(_, _, _)
RECURSIVE RunContinuationOn(_, _)
RECURSIVE OpenBlockOrResolveOn(_, _, _, _)
RECURSIVE OpenChallengeOrContinueOn(_, _, _, _)

ResolveOn(st, act, kind, tgt) ==
  LET live == LiveSet(st.influences)
  IN IF Cardinality(live) = 1 THEN AfterEndTurn(st, act)
     ELSE IF kind = "income" THEN
       LET taken == Min(1, st.treasury)
           st2 == [st EXCEPT !.coins[act] = @ + taken,
                             !.treasury = @ - taken]
       IN AfterEndTurn(st2, act)
     ELSE IF kind = "foreignAid" THEN
       LET taken == Min(2, st.treasury)
           st2 == [st EXCEPT !.coins[act] = @ + taken,
                             !.treasury = @ - taken]
       IN AfterEndTurn(st2, act)
     ELSE IF kind = "tax" THEN
       LET taken == Min(3, st.treasury)
           st2 == [st EXCEPT !.coins[act] = @ + taken,
                             !.treasury = @ - taken]
       IN AfterEndTurn(st2, act)
     ELSE IF kind = "steal" THEN
       IF tgt \notin live THEN AfterEndTurn(st, act)
       ELSE
         LET amount == Min(2, st.coins[tgt])
             st2 == [st EXCEPT !.coins[tgt] = @ - amount,
                               !.coins[act] = @ + amount]
         IN AfterEndTurn(st2, act)
     ELSE IF kind = "exchange" THEN
       IF BagCount(st.deck) < 2 THEN AfterEndTurn(st, act)
       ELSE [ClearWindows(st) EXCEPT !.phase = "awaitExchange",
                                     !.actor = act,
                                     !.pendingAction = "exchange",
                                     !.pendingTarget = NoPlayer,
                                     !.drawn = EmptyBag]
     ELSE IF kind \in {"coup", "assassinate"} THEN
       IF tgt \notin live THEN AfterEndTurn(st, act)
       ELSE LoseOn(st, tgt,
                   [kind |-> "endTurn", action |-> NoAction,
                    target |-> NoPlayer, actor |-> act])
     ELSE st

CancelOn(st, act, kind) ==
  AfterEndTurn(RefundAssassinateOn(st, act, kind), act)

OpenBlockOrResolveOn(st, act, kind, tgt) ==
  LET live == LiveSet(st.influences)
  IN IF Cardinality(live) = 1 THEN AfterEndTurn(st, act)
     ELSE IF ~IsBlockable(kind) THEN ResolveOn(st, act, kind, tgt)
     ELSE
       LET elig == EligibleBlockersOf(st.influences, act, kind, tgt)
       IN IF elig = {} THEN ResolveOn(st, act, kind, tgt)
          ELSE [ClearWindows(st) EXCEPT !.phase = "awaitBlock",
                                        !.actor = act,
                                        !.pendingAction = kind,
                                        !.pendingTarget = tgt,
                                        !.pending = elig]

OpenChallengeOrContinueOn(st, act, kind, tgt) ==
  LET role == ClaimedRoleForAction(kind)
      others == {p \in LiveSet(st.influences): p # act}
      st2 == [st EXCEPT !.pendingAction = kind,
                        !.pendingTarget = tgt,
                        !.actor = act]
  IN IF role = NoRole \/ others = {} THEN
       OpenBlockOrResolveOn(st2, act, kind, tgt)
     ELSE
       [ClearWindows(st2) EXCEPT !.phase = "awaitActionChallenge",
                                 !.claimedRole = role,
                                 !.pending = others,
                                 !.pendingAction = kind,
                                 !.pendingTarget = tgt,
                                 !.actor = act]

RunContinuationOn(st, cont) ==
  IF Cardinality(LiveSet(st.influences)) = 1 THEN AfterEndTurn(st, st.actor)
  ELSE IF cont.kind = "endTurn" THEN AfterEndTurn(st, cont.actor)
  ELSE IF cont.kind = "openBlockOrResolve" THEN
    OpenBlockOrResolveOn(st, cont.actor, cont.action, cont.target)
  ELSE IF cont.kind = "resolveAction" THEN
    ResolveOn(st, cont.actor, cont.action, cont.target)
  ELSE IF cont.kind = "cancelAction" THEN
    CancelOn(st, cont.actor, cont.action)
  ELSE IF cont.kind = "blockSucceeded" THEN AfterEndTurn(st, st.actor)
  ELSE IF cont.kind = "afterFailedBlockChallenge" THEN
    ResolveOn(st, cont.actor, cont.action, cont.target)
  ELSE st

\* apply.ts loseInfluence, including auto-reveal of a last remaining card
LoseOn(st, p, cont) ==
  IF Cardinality(LiveSet(st.influences)) = 1 THEN AfterEndTurn(st, st.actor)
  ELSE IF p \notin Players \/ BagCount(st.influences[p]) = 0 THEN
    RunContinuationOn(st, cont)
  ELSE IF BagCount(st.influences[p]) = 1 THEN
    LET card == OnlyRole(st.influences[p])
        inf == [st.influences EXCEPT ![p] = EmptyBag]
        rev == [st.revealed EXCEPT ![p] = BagAdd(st.revealed[p], card)]
        cns == IF st.coins[p] > 0 THEN [st.coins EXCEPT ![p] = 0] ELSE st.coins
        treas == IF st.coins[p] > 0 THEN st.treasury + st.coins[p] ELSE st.treasury
        st2 == [st EXCEPT !.influences = inf, !.revealed = rev,
                          !.coins = cns, !.treasury = treas]
    IN IF Cardinality(LiveSet(st2.influences)) = 1 THEN AfterEndTurn(st2, st2.actor)
       ELSE RunContinuationOn(st2, cont)
  ELSE
    [ClearWindows(st) EXCEPT !.phase = "awaitLoseInfluence",
                             !.losePlayer = p,
                             !.continuation = cont,
                             !.actor = st.actor,
                             !.pendingAction = st.pendingAction,
                             !.pendingTarget = st.pendingTarget]

CurrentState ==
  [coins |-> coins,
   influences |-> influences,
   revealed |-> revealed,
   deck |-> deck,
   treasury |-> treasury,
   phase |-> phase,
   actor |-> actor,
   pendingAction |-> pendingAction,
   pendingTarget |-> pendingTarget,
   claimedRole |-> claimedRole,
   pending |-> pending,
   claimant |-> claimant,
   challenger |-> challenger,
   challengeSource |-> challengeSource,
   blocker |-> blocker,
   losePlayer |-> losePlayer,
   continuation |-> continuation,
   drawn |-> drawn,
   winner |-> winner]

Assign(st) ==
  /\ coins' = st.coins
  /\ influences' = st.influences
  /\ revealed' = st.revealed
  /\ deck' = st.deck
  /\ treasury' = st.treasury
  /\ phase' = st.phase
  /\ actor' = st.actor
  /\ pendingAction' = st.pendingAction
  /\ pendingTarget' = st.pendingTarget
  /\ claimedRole' = st.claimedRole
  /\ pending' = st.pending
  /\ claimant' = st.claimant
  /\ challenger' = st.challenger
  /\ challengeSource' = st.challengeSource
  /\ blocker' = st.blocker
  /\ losePlayer' = st.losePlayer
  /\ continuation' = st.continuation
  /\ drawn' = st.drawn
  /\ winner' = st.winner

Commit(st) ==
  \/ /\ ~NeedsExchangeDraw(st)
     /\ Assign(st)
  \/ /\ NeedsExchangeDraw(st)
     /\ \E r1 \in Roles:
          \E r2 \in Roles:
            /\ CanDraw2(st.deck, r1, r2)
            /\ Assign(FinishExchangeDraw(st, r1, r2))

KeepHistory == UNCHANGED <<lastDeclared, coinsAtDeclare>>

RecordDeclare(kind) ==
  /\ lastDeclared' = kind
  /\ coinsAtDeclare' = coins[actor]

FixedHands ==
  IF NumPlayers = 2 THEN
    [p1 |-> BagOf2("duke", "assassin"),
     p2 |-> BagOf2("captain", "contessa")]
  ELSE IF NumPlayers = 3 THEN
    [p1 |-> BagOf2("duke", "assassin"),
     p2 |-> BagOf2("captain", "contessa"),
     p3 |-> BagOf2("ambassador", "duke")]
  ELSE
    [p \in Players |-> BagOf2("duke", "assassin")]

DealtBag ==
  LET addHands[i \in 0..NumPlayers] ==
        IF i = 0 THEN EmptyBag
        ELSE LET prev == addHands[i - 1]
                 h == FixedHands[PlayerOrder[i]]
             IN [r \in Roles |-> prev[r] + h[r]]
  IN addHands[NumPlayers]

Init ==
  /\ influences = FixedHands
  /\ deck = [r \in Roles |-> FullDeck[r] - DealtBag[r]]
  /\ BagNonNeg(deck)
  /\ revealed = [p \in Players |-> EmptyBag]
  /\ coins = [p \in Players |-> StartCoins(p)]
  /\ treasury = Bank - PaidStart
  /\ treasury >= 0
  /\ phase = "awaitAction"
  /\ actor = PlayerOrder[1]
  /\ pendingAction = NoAction
  /\ pendingTarget = NoPlayer
  /\ claimedRole = NoRole
  /\ pending = {}
  /\ claimant = NoPlayer
  /\ challenger = NoPlayer
  /\ challengeSource = "none"
  /\ blocker = NoPlayer
  /\ losePlayer = NoPlayer
  /\ continuation = NullContinuation
  /\ drawn = EmptyBag
  /\ winner = NoPlayer
  /\ lastDeclared = "none"
  /\ coinsAtDeclare = 0

MustCoup == coins[actor] >= MUST_COUP_COINS
TargetOK(t) == t \in OtherLiving(actor)

Income ==
  /\ phase = "awaitAction"
  /\ ~MustCoup
  /\ RecordDeclare("income")
  /\ Commit(ResolveOn(CurrentState, actor, "income", NoPlayer))

ForeignAid ==
  /\ phase = "awaitAction"
  /\ ~MustCoup
  /\ RecordDeclare("foreignAid")
  /\ Commit(OpenBlockOrResolveOn(
              [CurrentState EXCEPT !.pendingAction = "foreignAid",
                                   !.pendingTarget = NoPlayer],
              actor, "foreignAid", NoPlayer))

Coup(t) ==
  /\ phase = "awaitAction"
  /\ coins[actor] >= COUP_COST
  /\ TargetOK(t)
  /\ RecordDeclare("coup")
  /\ LET st == [CurrentState EXCEPT !.coins[actor] = @ - COUP_COST,
                                    !.treasury = @ + COUP_COST,
                                    !.pendingAction = "coup",
                                    !.pendingTarget = t]
     IN Commit(ResolveOn(st, actor, "coup", t))

Tax ==
  /\ phase = "awaitAction"
  /\ ~MustCoup
  /\ RecordDeclare("tax")
  /\ Commit(OpenChallengeOrContinueOn(CurrentState, actor, "tax", NoPlayer))

Steal(t) ==
  /\ phase = "awaitAction"
  /\ ~MustCoup
  /\ TargetOK(t)
  /\ RecordDeclare("steal")
  /\ Commit(OpenChallengeOrContinueOn(CurrentState, actor, "steal", t))

Exchange ==
  /\ phase = "awaitAction"
  /\ ~MustCoup
  /\ RecordDeclare("exchange")
  /\ Commit(OpenChallengeOrContinueOn(CurrentState, actor, "exchange", NoPlayer))

Assassinate(t) ==
  /\ phase = "awaitAction"
  /\ ~MustCoup
  /\ coins[actor] >= ASSASSINATE_COST
  /\ TargetOK(t)
  /\ RecordDeclare("assassinate")
  /\ LET st == [CurrentState EXCEPT !.coins[actor] = @ - ASSASSINATE_COST,
                                    !.treasury = @ + ASSASSINATE_COST]
     IN Commit(OpenChallengeOrContinueOn(st, actor, "assassinate", t))

Pass(p) ==
  /\ p \in Players
  /\ Alive(p)
  /\ KeepHistory
  /\ \/ /\ phase = "awaitActionChallenge"
        /\ p # actor
        /\ p \in pending
        /\ LET rest == pending \ {p}
           IN IF rest # {} THEN
                Commit([CurrentState EXCEPT !.pending = rest])
              ELSE
                Commit(OpenBlockOrResolveOn(CurrentState, actor,
                                            pendingAction, pendingTarget))
     \/ /\ phase = "awaitBlock"
        /\ p \in pending
        /\ LET rest == pending \ {p}
           IN IF rest # {} THEN
                Commit([CurrentState EXCEPT !.pending = rest])
              ELSE
                Commit(ResolveOn(CurrentState, actor,
                                 pendingAction, pendingTarget))
     \/ /\ phase = "awaitBlockChallenge"
        /\ p # blocker
        /\ p \in pending
        /\ LET rest == pending \ {p}
           IN IF rest # {} THEN
                Commit([CurrentState EXCEPT !.pending = rest])
              ELSE
                Commit(AfterEndTurn(CurrentState, actor))

Challenge(p) ==
  /\ p \in Players
  /\ Alive(p)
  /\ KeepHistory
  /\ \/ /\ phase = "awaitActionChallenge"
        /\ p # actor
        /\ p \in pending
        /\ Commit([CurrentState EXCEPT !.phase = "awaitProve",
                                       !.claimant = actor,
                                       !.challenger = p,
                                       !.challengeSource = "action",
                                       !.pending = {}])
     \/ /\ phase = "awaitBlockChallenge"
        /\ p # blocker
        /\ p \in pending
        /\ Commit([CurrentState EXCEPT !.phase = "awaitProve",
                                       !.claimant = blocker,
                                       !.challenger = p,
                                       !.challengeSource = "block",
                                       !.pending = {}])

Block(p, role) ==
  /\ phase = "awaitBlock"
  /\ p \in pending
  /\ Alive(p)
  /\ role \in LegalBlockRoles(pendingAction)
  /\ KeepHistory
  /\ LET others == OtherLiving(p)
     IN IF others = {} THEN Commit(AfterEndTurn(CurrentState, actor))
        ELSE Commit([CurrentState EXCEPT !.phase = "awaitBlockChallenge",
                                         !.blocker = p,
                                         !.claimedRole = role,
                                         !.pending = others])

\* apply.ts proveClaim + applyProve. Index is abstracted to the claimed role.
Prove(drawnRole) ==
  /\ phase = "awaitProve"
  /\ influences[claimant][claimedRole] > 0
  /\ KeepHistory
  /\ LET inf1 == [influences EXCEPT ![claimant] =
                    BagSub(influences[claimant], claimedRole)]
         deck1 == BagAdd(deck, claimedRole)
     IN /\ drawnRole \in Roles
        /\ deck1[drawnRole] > 0
        /\ LET inf2 == [inf1 EXCEPT ![claimant] =
                          BagAdd(inf1[claimant], drawnRole)]
               deck2 == BagSub(deck1, drawnRole)
               st == [CurrentState EXCEPT !.influences = inf2, !.deck = deck2]
               then == IF challengeSource = "action" THEN
                         [kind |-> "openBlockOrResolve",
                          action |-> pendingAction,
                          target |-> pendingTarget,
                          actor |-> actor]
                       ELSE
                         [kind |-> "blockSucceeded",
                          action |-> NoAction,
                          target |-> NoPlayer,
                          actor |-> actor]
           IN Commit(LoseOn(st, challenger, then))

Concede ==
  /\ phase = "awaitProve"
  /\ KeepHistory
  /\ IF challengeSource = "action" THEN
       LET st == RefundAssassinateOn(CurrentState, actor, pendingAction)
       IN Commit(LoseOn(st, claimant,
                        [kind |-> "endTurn", action |-> NoAction,
                         target |-> NoPlayer, actor |-> actor]))
     ELSE
       Commit(LoseOn(CurrentState, claimant,
                     [kind |-> "afterFailedBlockChallenge",
                      action |-> pendingAction,
                      target |-> pendingTarget,
                      actor |-> actor]))

\* apply.ts applyReveal. Index is abstracted to the revealed role.
Reveal(role) ==
  /\ phase = "awaitLoseInfluence"
  /\ role \in Roles
  /\ influences[losePlayer][role] > 0
  /\ KeepHistory
  /\ LET inf == [influences EXCEPT ![losePlayer] =
                   BagSub(influences[losePlayer], role)]
         rev == [revealed EXCEPT ![losePlayer] =
                   BagAdd(revealed[losePlayer], role)]
         died == BagCount(inf[losePlayer]) = 0
         cns == IF died /\ coins[losePlayer] > 0
                  THEN [coins EXCEPT ![losePlayer] = 0] ELSE coins
         treas == IF died /\ coins[losePlayer] > 0
                    THEN treasury + coins[losePlayer] ELSE treasury
         st == [CurrentState EXCEPT !.influences = inf, !.revealed = rev,
                                    !.coins = cns, !.treasury = treas]
     IN Commit(RunContinuationOn(st, continuation))

Pool == [r \in Roles |-> influences[actor][r] + drawn[r]]

CanReturn(r1, r2) ==
  /\ r1 \in Roles /\ r2 \in Roles
  /\ Pool[r1] > 0
  /\ IF r1 = r2 THEN Pool[r2] > 1 ELSE Pool[r2] > 0

ReturnCards(r1, r2) ==
  /\ phase = "awaitExchange"
  /\ BagCount(drawn) = 2
  /\ KeepHistory
  /\ CanReturn(r1, r2)
  /\ LET keep == BagSub(BagSub(Pool, r1), r2)
         d == BagAdd(BagAdd(deck, r1), r2)
         st == [CurrentState EXCEPT !.influences =
                                      [influences EXCEPT ![actor] = keep],
                                    !.deck = d,
                                    !.drawn = EmptyBag]
     IN /\ BagCount(keep) = BagCount(influences[actor])
        /\ Commit(AfterEndTurn(st, actor))

Terminating ==
  /\ phase = "gameOver"
  /\ UNCHANGED vars

Next ==
  \/ Income
  \/ ForeignAid
  \/ \E t \in Players: Coup(t)
  \/ Tax
  \/ \E t \in Players: Steal(t)
  \/ Exchange
  \/ \E t \in Players: Assassinate(t)
  \/ \E p \in Players: Pass(p)
  \/ \E p \in Players: Challenge(p)
  \/ \E p \in Players: \E role \in Roles: Block(p, role)
  \/ \E r \in Roles: Prove(r)
  \/ Concede
  \/ \E r \in Roles: Reveal(r)
  \/ \E r1 \in Roles: \E r2 \in Roles: ReturnCards(r1, r2)
  \/ Terminating

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ coins \in [Players -> 0..Bank]
  /\ treasury \in 0..Bank
  /\ influences \in [Players -> [Roles -> 0..3]]
  /\ revealed \in [Players -> [Roles -> 0..3]]
  /\ deck \in [Roles -> 0..COPIES_PER_ROLE]
  /\ drawn \in [Roles -> 0..3]
  /\ phase \in {"awaitAction", "awaitActionChallenge", "awaitProve",
                "awaitBlock", "awaitBlockChallenge", "awaitLoseInfluence",
                "awaitExchange", "gameOver"}
  /\ actor \in Players
  /\ pendingAction \in {"income", "foreignAid", "coup", "tax",
                        "assassinate", "steal", "exchange", NoAction}
  /\ pendingTarget \in Players \cup {NoPlayer}
  /\ claimedRole \in Roles \cup {NoRole}
  /\ pending \subseteq Players
  /\ claimant \in Players \cup {NoPlayer}
  /\ challenger \in Players \cup {NoPlayer}
  /\ challengeSource \in {"action", "block", "none"}
  /\ blocker \in Players \cup {NoPlayer}
  /\ losePlayer \in Players \cup {NoPlayer}
  /\ winner \in Players \cup {NoPlayer}
  /\ lastDeclared \in {"income", "foreignAid", "coup", "tax", "assassinate",
                       "steal", "exchange", "none"}
  /\ coinsAtDeclare \in 0..Bank
  /\ \A p \in Players:
       BagCount(influences[p]) + BagCount(revealed[p]) = 2
  /\ \A p \in Players: BagCount(influences[p]) <= 2
  /\ phase = "awaitExchange" => BagCount(drawn) = 2
  /\ phase # "awaitExchange" => drawn = EmptyBag

RECURSIVE SumInf(_)
SumInf(ps) ==
  IF ps = {} THEN 0
  ELSE LET p == CHOOSE q \in ps: TRUE
       IN BagCount(influences[p]) + SumInf(ps \ {p})

RECURSIVE SumRev(_)
SumRev(ps) ==
  IF ps = {} THEN 0
  ELSE LET p == CHOOSE q \in ps: TRUE
       IN BagCount(revealed[p]) + SumRev(ps \ {p})

DrawnCount == IF phase = "awaitExchange" THEN BagCount(drawn) ELSE 0

RECURSIVE RoleTotalInf(_, _)
RoleTotalInf(ps, r) ==
  IF ps = {} THEN 0
  ELSE LET p == CHOOSE q \in ps: TRUE
       IN influences[p][r] + RoleTotalInf(ps \ {p}, r)

RECURSIVE RoleTotalRev(_, _)
RoleTotalRev(ps, r) ==
  IF ps = {} THEN 0
  ELSE LET p == CHOOSE q \in ps: TRUE
       IN revealed[p][r] + RoleTotalRev(ps \ {p}, r)

CardConservation ==
  /\ SumInf(Players) + SumRev(Players) + BagCount(deck) + DrawnCount
       = CARD_COUNT
  /\ \A r \in Roles:
       RoleTotalInf(Players, r) + RoleTotalRev(Players, r) + deck[r]
         + (IF phase = "awaitExchange" THEN drawn[r] ELSE 0)
         = COPIES_PER_ROLE

CoinsNonNegative ==
  /\ \A p \in Players: coins[p] >= 0
  /\ treasury >= 0

RECURSIVE SumCoins(_)
SumCoins(ps) ==
  IF ps = {} THEN 0
  ELSE LET p == CHOOSE q \in ps: TRUE
       IN coins[p] + SumCoins(ps \ {p})

CoinAccounting == SumCoins(Players) + treasury = Bank

MandatoryCoupAtTen ==
  lastDeclared \in {"income", "foreignAid", "tax", "assassinate",
                    "steal", "exchange"}
    => coinsAtDeclare < MUST_COUP_COINS

SingleWinnerOrActive ==
  /\ (phase = "gameOver") <=> (LivingCount = 1)
  /\ (phase = "gameOver" => (winner \in Living /\ Alive(winner)))
  /\ (phase # "gameOver" => LivingCount >= 2)
  /\ (phase # "gameOver" => winner = NoPlayer)

EliminatedCoinsReturned ==
  \A p \in Players: (~Alive(p)) => coins[p] = 0

Safety ==
  /\ TypeOK
  /\ CardConservation
  /\ CoinsNonNegative
  /\ CoinAccounting
  /\ MandatoryCoupAtTen
  /\ SingleWinnerOrActive
  /\ EliminatedCoinsReturned

=============================================================================
