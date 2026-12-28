------------------------ MODULE NonInterference ------------------------
(***************************************************************************)
(* Two-world hidden-information non-interference for the online Coup table.*)
(*                                                                         *)
(* World W1 is the canonical deal. World W2 is W1 with hidden cards        *)
(* permuted: opponent unrevealed influences and/or Court Deck order.       *)
(* Both worlds take the same public command in lockstep. Private commands  *)
(* (prove / reveal / returnCards) are issued by card id so a permutation   *)
(* of a hand does not accidentally declassify a different card.            *)
(*                                                                         *)
(* Observable boundary = Projection!BuildSnapshot, matching                *)
(* src/server/index.ts broadcast() + src/shared/snapshot.ts.               *)
(***************************************************************************)
EXTENDS Projection

CONSTANTS MaxDepth, Leak

Perms == {"swapA", "swapB", "revDeck", "swapB_revDeck", "swapHands_revDeck"}

VARIABLES room, g1, g2, perm, depth

RECURSIVE EndTurn(_)
RECURSIVE LoseInfluence(_, _, _)
RECURSIVE RunContinuation(_, _)
RECURSIVE OpenChallengeOrContinue(_, _, _)
RECURSIVE OpenBlockOrResolve(_, _, _)
RECURSIVE ResolveAction(_, _, _)
RECURSIVE CancelAction(_, _, _)

vars == <<room, g1, g2, perm, depth>>

MetaRoom(game) ==
  [ code |-> "ABCD",
    hostId |-> "A",
    started |-> room.started,
    seats |-> room.seats,
    game |-> game,
    log |-> IF room.started THEN <<"table">> ELSE <<"Waiting in lobby.">> ]

PhaseTag(game) ==
  IF ~room.started THEN "lobby" ELSE game.phase.kind

PlayerIndexSeat(pid) ==
  CHOOSE i \in 1..Len(room.seats) : room.seats[i].id = pid

ApplyPerm(deal, p) ==
  CASE p = "swapA" ->
         [deal EXCEPT !.a = SwapFirstTwo(deal.a)]
    [] p = "swapB" ->
         [deal EXCEPT !.b = SwapFirstTwo(deal.b)]
    [] p = "revDeck" ->
         [deal EXCEPT !.deck = ReverseSeq(deal.deck)]
    [] p = "swapB_revDeck" ->
         [deal EXCEPT !.b = SwapFirstTwo(deal.b),
                     !.deck = ReverseSeq(deal.deck)]
    [] p = "swapHands_revDeck" ->
         [deal EXCEPT !.a = SwapFirstTwo(deal.a),
                     !.b = SwapFirstTwo(deal.b),
                     !.deck = ReverseSeq(deal.deck)]

DealGame(deal) ==
  [ players |-> <<
      [id |-> "A", coins |-> 1, influences |-> deal.a, revealed |-> <<>>],
      [id |-> "B", coins |-> 2, influences |-> deal.b, revealed |-> <<>>]>>,
    deck |-> deal.deck,
    treasury |-> 47,
    bank |-> 50,
    phase |-> [kind |-> "awaitAction", actor |-> "A"],
    actor |-> "A",
    turn |-> 1 ]

Init ==
  /\ perm \in Perms
  /\ depth = 0
  /\ g1 = Absent
  /\ g2 = Absent
  /\ room = [ started |-> FALSE,
              seats |-> <<
                [id |-> "A", name |-> "Ada", connected |-> TRUE, bot |-> FALSE],
                [id |-> "B", name |-> "Bea", connected |-> TRUE, bot |-> FALSE]>>,
              spec |-> TRUE,
              connS |-> TRUE,
              didReconnect |-> FALSE,
              didDisconnect |-> FALSE,
              didSpectate |-> FALSE ]

TakeTreasury(game, amount) ==
  LET taken == IF amount <= game.treasury THEN amount ELSE game.treasury
  IN [game |-> [game EXCEPT !.treasury = game.treasury - taken], taken |-> taken]

AddCoins(game, pid, amount) ==
  LET p == GetPlayer(game, pid)
  IN ReplacePlayer(game, [p EXCEPT !.coins = p.coins + amount])

Pay(game, pid, amount) ==
  LET p == GetPlayer(game, pid)
  IN [ReplacePlayer(game, [p EXCEPT !.coins = p.coins - amount])
        EXCEPT !.treasury = game.treasury + amount]

LivingWinner(game) ==
  LET live == LivingIds(game)
  IN IF Cardinality(live) = 1 THEN CHOOSE pid \in live : TRUE ELSE "none"

EndTurn(game) ==
  LET winner == LivingWinner(game)
  IN IF winner # "none" THEN [game EXCEPT !.phase = [kind |-> "gameOver", winner |-> winner]]
     ELSE
       LET actor == OtherPlayer(game.actor)
       IN [game EXCEPT !.actor = actor,
                      !.turn = game.turn + 1,
                      !.phase = [kind |-> "awaitAction", actor |-> actor]]

EliminateIfDead(game, pid) ==
  LET p == GetPlayer(game, pid)
  IN IF Len(p.influences) > 0 \/ p.coins = 0 THEN game
     ELSE [ReplacePlayer(game, [p EXCEPT !.coins = 0])
             EXCEPT !.treasury = game.treasury + p.coins]

RevealIndex(game, pid, idx) ==
  LET p == GetPlayer(game, pid)
      card == p.influences[idx]
      nextP == [p EXCEPT !.influences = RemoveIndex(p.influences, idx),
                        !.revealed = Append(p.revealed, card)]
  IN EliminateIfDead(ReplacePlayer(game, nextP), pid)

RunContinuation(game, then) ==
  IF LivingWinner(game) # "none" THEN
    [game EXCEPT !.phase = [kind |-> "gameOver", winner |-> LivingWinner(game)]]
  ELSE
    CASE then.kind = "endTurn" -> EndTurn(game)
      [] then.kind = "openBlockOrResolve" -> OpenBlockOrResolve(game, then.actor, then.action)
      [] then.kind = "resolveAction" -> ResolveAction(game, then.actor, then.action)
      [] then.kind = "cancelAction" -> CancelAction(game, then.actor, then.action)
      [] then.kind = "blockSucceeded" -> EndTurn(game)
      [] then.kind = "afterFailedBlockChallenge" ->
           ResolveAction(game, then.actor, then.action)

LoseInfluence(game, pid, then) ==
  IF LivingWinner(game) # "none" THEN
    [game EXCEPT !.phase = [kind |-> "gameOver", winner |-> LivingWinner(game)]]
  ELSE
    LET p == GetPlayer(game, pid)
    IN IF Len(p.influences) = 0 THEN RunContinuation(game, then)
       ELSE IF Len(p.influences) = 1 THEN
              LET next == RevealIndex(game, pid, 1)
              IN IF LivingWinner(next) # "none" THEN
                   [next EXCEPT !.phase = [kind |-> "gameOver",
                                           winner |-> LivingWinner(next)]]
                 ELSE RunContinuation(next, then)
            ELSE [game EXCEPT !.phase = [kind |-> "awaitLoseInfluence",
                                         actor |-> game.actor,
                                         player |-> pid,
                                         then |-> then]]

OpenChallengeOrContinue(game, actor, action) ==
  LET claimed == ClaimedRoleForAction(action)
      pending == OtherLiving(game, actor)
  IN IF claimed = "none" THEN OpenBlockOrResolve(game, actor, action)
     ELSE IF pending = {} THEN OpenBlockOrResolve(game, actor, action)
     ELSE [game EXCEPT !.phase = [kind |-> "awaitActionChallenge",
                                  actor |-> actor,
                                  action |-> action,
                                  claimedRole |-> claimed,
                                  pending |-> <<OtherPlayer(actor)>>]]

EligibleBlockers(game, actor, action) ==
  IF action.kind = "foreignAid" THEN OtherLiving(game, actor)
  ELSE IF action.kind \in {"steal", "assassinate"}
          /\ IsAlive(GetPlayer(game, action.target))
       THEN {action.target}
       ELSE {}

OpenBlockOrResolve(game, actor, action) ==
  IF LivingWinner(game) # "none" THEN
    [game EXCEPT !.phase = [kind |-> "gameOver", winner |-> LivingWinner(game)]]
  ELSE IF LegalBlockRoles(action.kind) = {} THEN ResolveAction(game, actor, action)
  ELSE IF EligibleBlockers(game, actor, action) = {} THEN ResolveAction(game, actor, action)
  ELSE [game EXCEPT !.phase = [kind |-> "awaitBlock",
                               actor |-> actor,
                               action |-> action,
                               pending |-> <<CHOOSE pid \in EligibleBlockers(game, actor, action) : TRUE>>]]

ResolveAction(game, actor, action) ==
  IF LivingWinner(game) # "none" THEN
    [game EXCEPT !.phase = [kind |-> "gameOver", winner |-> LivingWinner(game)]]
  ELSE
    CASE action.kind = "income" ->
           LET t == TakeTreasury(game, 1)
           IN EndTurn(AddCoins(t.game, actor, t.taken))
      [] action.kind = "foreignAid" ->
           LET t == TakeTreasury(game, 2)
           IN EndTurn(AddCoins(t.game, actor, t.taken))
      [] action.kind = "tax" ->
           LET t == TakeTreasury(game, 3)
           IN EndTurn(AddCoins(t.game, actor, t.taken))
      [] action.kind = "coup" ->
           LoseInfluence(game, action.target, [kind |-> "endTurn"])
      [] action.kind = "assassinate" ->
           LoseInfluence(game, action.target, [kind |-> "endTurn"])
      [] action.kind = "steal" ->
           LET thief == GetPlayer(game, actor)
               target == GetPlayer(game, action.target)
               amount == IF target.coins < 2 THEN target.coins ELSE 2
               afterT == ReplacePlayer(game, [target EXCEPT !.coins = target.coins - amount])
           IN EndTurn(ReplacePlayer(afterT, [thief EXCEPT !.coins = thief.coins + amount]))
      [] action.kind = "exchange" ->
           IF Len(game.deck) < 2 THEN EndTurn(game)
           ELSE [game EXCEPT !.deck = SubSeq(game.deck, 3, Len(game.deck)),
                            !.phase = [kind |-> "awaitExchange",
                                       actor |-> actor,
                                       drawn |-> <<game.deck[1], game.deck[2]>>]]

RefundAssassinate(game, actor, action) ==
  IF action.kind # "assassinate" THEN game
  ELSE [AddCoins(game, actor, 3) EXCEPT !.treasury = game.treasury - 3]

CancelAction(game, actor, action) ==
  EndTurn(RefundAssassinate(game, actor, action))

ProveClaim(game, claimant, cardId) ==
  LET p == GetPlayer(game, claimant)
      idx == IndexOfId(p.influences, cardId)
      card == p.influences[idx]
      rest == RemoveIndex(p.influences, idx)
      shuffled == RotateSeq(Append(game.deck, card))
      drawn == Head(shuffled)
      deck == Tail(shuffled)
  IN [ReplacePlayer(game, [p EXCEPT !.influences = Append(rest, drawn)])
        EXCEPT !.deck = deck]

RemovePending(pending, pid) ==
  IF Len(pending) = 0 THEN pending
  ELSE IF pending[1] = pid THEN Tail(pending)
  ELSE pending

ApplyOn(game, pid, cmd) ==
  IF game.phase.kind = "gameOver" \/ ~IsAlive(GetPlayer(game, pid)) THEN game
  ELSE
    CASE cmd.kind = "income" ->
           IF game.phase.kind = "awaitAction" /\ game.phase.actor = pid
              /\ GetPlayer(game, pid).coins < 10
           THEN ResolveAction(game, pid, [kind |-> "income"]) ELSE game
      [] cmd.kind = "foreignAid" ->
           IF game.phase.kind = "awaitAction" /\ game.phase.actor = pid
              /\ GetPlayer(game, pid).coins < 10
           THEN OpenBlockOrResolve(game, pid, [kind |-> "foreignAid"]) ELSE game
      [] cmd.kind = "tax" ->
           IF game.phase.kind = "awaitAction" /\ game.phase.actor = pid
              /\ GetPlayer(game, pid).coins < 10
           THEN OpenChallengeOrContinue(game, pid, [kind |-> "tax"]) ELSE game
      [] cmd.kind = "exchange" ->
           IF game.phase.kind = "awaitAction" /\ game.phase.actor = pid
              /\ GetPlayer(game, pid).coins < 10
           THEN OpenChallengeOrContinue(game, pid, [kind |-> "exchange"]) ELSE game
      [] cmd.kind = "steal" ->
           IF game.phase.kind = "awaitAction" /\ game.phase.actor = pid
              /\ GetPlayer(game, pid).coins < 10
           THEN OpenChallengeOrContinue(game, pid,
                  [kind |-> "steal", target |-> cmd.target]) ELSE game
      [] cmd.kind = "assassinate" ->
           IF game.phase.kind = "awaitAction" /\ game.phase.actor = pid
              /\ GetPlayer(game, pid).coins >= 3
              /\ GetPlayer(game, pid).coins < 10
           THEN OpenChallengeOrContinue(Pay(game, pid, 3), pid,
                  [kind |-> "assassinate", target |-> cmd.target]) ELSE game
      [] cmd.kind = "coup" ->
           IF game.phase.kind = "awaitAction" /\ game.phase.actor = pid
              /\ GetPlayer(game, pid).coins >= 7
           THEN ResolveAction(Pay(game, pid, 7), pid,
                  [kind |-> "coup", target |-> cmd.target]) ELSE game
      [] cmd.kind = "pass" ->
           LET phase == game.phase
           IN IF phase.kind = "awaitActionChallenge" /\ pid \in SeqToSet(phase.pending) THEN
                LET pending == RemovePending(phase.pending, pid)
                IN IF Len(pending) > 0 THEN [game EXCEPT !.phase.pending = pending]
                   ELSE OpenBlockOrResolve(game, phase.actor, phase.action)
              ELSE IF phase.kind = "awaitBlock" /\ pid \in SeqToSet(phase.pending) THEN
                LET pending == RemovePending(phase.pending, pid)
                IN IF Len(pending) > 0 THEN [game EXCEPT !.phase.pending = pending]
                   ELSE ResolveAction(game, phase.actor, phase.action)
              ELSE IF phase.kind = "awaitBlockChallenge" /\ pid \in SeqToSet(phase.pending) THEN
                LET pending == RemovePending(phase.pending, pid)
                IN IF Len(pending) > 0 THEN [game EXCEPT !.phase.pending = pending]
                   ELSE EndTurn(game)
              ELSE game
      [] cmd.kind = "challenge" ->
           LET phase == game.phase
           IN IF phase.kind = "awaitActionChallenge" /\ pid \in SeqToSet(phase.pending) THEN
                [game EXCEPT !.phase = [kind |-> "awaitProve",
                                        claimant |-> phase.actor,
                                        challenger |-> pid,
                                        claimedRole |-> phase.claimedRole,
                                        source |-> "action",
                                        action |-> phase.action,
                                        actor |-> phase.actor]]
              ELSE IF phase.kind = "awaitBlockChallenge" /\ pid \in SeqToSet(phase.pending) THEN
                [game EXCEPT !.phase = [kind |-> "awaitProve",
                                        claimant |-> phase.blocker,
                                        challenger |-> pid,
                                        claimedRole |-> phase.claimedRole,
                                        source |-> "block",
                                        action |-> phase.action,
                                        actor |-> phase.actor]]
              ELSE game
      [] cmd.kind = "block" ->
           LET phase == game.phase
           IN IF phase.kind = "awaitBlock"
                 /\ pid \in SeqToSet(phase.pending)
                 /\ cmd.role \in LegalBlockRoles(phase.action.kind)
              THEN [game EXCEPT !.phase = [kind |-> "awaitBlockChallenge",
                                           actor |-> phase.actor,
                                           action |-> phase.action,
                                           blocker |-> pid,
                                           claimedRole |-> cmd.role,
                                           pending |-> <<OtherPlayer(pid)>>]]
              ELSE game
      [] cmd.kind = "prove" ->
           LET phase == game.phase
               p == GetPlayer(game, pid)
           IN IF phase.kind = "awaitProve" /\ phase.claimant = pid
                 /\ ContainsId(p.influences, cmd.cardId)
                 /\ p.influences[IndexOfId(p.influences, cmd.cardId)].role = phase.claimedRole
              THEN
                LET proved == ProveClaim(game, pid, cmd.cardId)
                    then == IF phase.source = "action"
                            THEN [kind |-> "openBlockOrResolve",
                                  action |-> phase.action, actor |-> phase.actor]
                            ELSE [kind |-> "blockSucceeded"]
                IN LoseInfluence(proved, phase.challenger, then)
              ELSE game
      [] cmd.kind = "concede" ->
           LET phase == game.phase
           IN IF phase.kind = "awaitProve" /\ phase.claimant = pid THEN
                IF phase.source = "action" THEN
                  LoseInfluence(RefundAssassinate(game, phase.actor, phase.action),
                                phase.claimant, [kind |-> "endTurn"])
                ELSE
                  LoseInfluence(game, phase.claimant,
                    [kind |-> "afterFailedBlockChallenge",
                     action |-> phase.action, actor |-> phase.actor])
              ELSE game
      [] cmd.kind = "reveal" ->
           LET phase == game.phase
               p == GetPlayer(game, pid)
           IN IF phase.kind = "awaitLoseInfluence" /\ phase.player = pid
                 /\ ContainsId(p.influences, cmd.cardId)
              THEN
                LET next == RevealIndex(game, pid, IndexOfId(p.influences, cmd.cardId))
                IN RunContinuation(next, phase.then)
              ELSE game
      [] cmd.kind = "returnCards" ->
           \* Each world returns two cards from its own exchange pool. The
           \* choice is hidden from every non-actor, so lockstep does not
           \* require the same card ids when deck order differs.
           LET phase == game.phase
               p == GetPlayer(game, pid)
           IN IF phase.kind = "awaitExchange" /\ phase.actor = pid
              THEN
                LET pool == p.influences \o phase.drawn
                    id1 == pool[1].id
                    id2 == pool[2].id
                    keep == RemoveId(RemoveId(pool, id1), id2)
                    deck == RotateSeq(game.deck \o <<pool[1], pool[2]>>)
                    next == ReplacePlayer(
                              [game EXCEPT !.deck = deck,
                                          !.phase = [kind |-> "awaitAction",
                                                     actor |-> pid]],
                              [p EXCEPT !.influences = keep])
                IN IF Len(pool) >= 2 /\ Len(keep) = Len(p.influences)
                   THEN EndTurn(next) ELSE game
              ELSE game
      [] OTHER -> game

CommandEnabled(game, pid, cmd) ==
  ApplyOn(game, pid, cmd) # game

PublicActions ==
  { [kind |-> "income"],
    [kind |-> "foreignAid"],
    [kind |-> "tax"],
    [kind |-> "exchange"],
    [kind |-> "steal", target |-> "B"],
    [kind |-> "steal", target |-> "A"],
    [kind |-> "assassinate", target |-> "B"],
    [kind |-> "assassinate", target |-> "A"],
    [kind |-> "coup", target |-> "B"],
    [kind |-> "coup", target |-> "A"],
    [kind |-> "pass"],
    [kind |-> "challenge"],
    [kind |-> "concede"] }
  \cup { [kind |-> "block", role |-> r] : r \in Roles }

PrivateIds(game, pid) ==
  IF ~room.started THEN {}
  ELSE IdsInSeq(GetPlayer(game, pid).influences)
       \cup (IF game.phase.kind = "awaitExchange" /\ game.phase.actor = pid
             THEN IdsInSeq(game.phase.drawn) ELSE {})

Start ==
  /\ ~room.started
  /\ g1 = Absent
  /\ depth < MaxDepth
  /\ LET d1 == CanonicalDeal
         d2 == ApplyPerm(CanonicalDeal, perm)
     IN /\ g1' = DealGame(d1)
        /\ g2' = DealGame(d2)
  /\ room' = [room EXCEPT !.started = TRUE]
  /\ depth' = depth + 1
  /\ UNCHANGED perm

Step(pid, cmd, tag) ==
  /\ room.started
  /\ depth < MaxDepth
  /\ CommandEnabled(g1, pid, cmd)
  /\ CommandEnabled(g2, pid, cmd)
  /\ g1' = ApplyOn(g1, pid, cmd)
  /\ g2' = ApplyOn(g2, pid, cmd)
  /\ UNCHANGED room
  /\ depth' = depth + 1
  /\ UNCHANGED perm

DeclareOrRespond ==
  \E pid \in {"A", "B"} :
    \E cmd \in PublicActions :
      Step(pid, cmd, cmd.kind)

ProveRevealReturn ==
  \E pid \in {"A", "B"} :
    \/ \E id \in PrivateIds(g1, pid) :
         \/ Step(pid, [kind |-> "prove", cardId |-> id], "prove")
         \/ Step(pid, [kind |-> "reveal", cardId |-> id], "reveal")
    \/ Step(pid, [kind |-> "returnCards"], "returnCards")

Reconnect(pid) ==
  /\ depth < MaxDepth
  /\ pid \in {"A", "B", "S"}
  /\ \/ ~room.didReconnect
     \/ /\ pid # "S"
        /\ ~room.seats[PlayerIndexSeat(pid)].connected
     \/ /\ pid = "S" /\ ~room.connS
  /\ room' = IF pid = "S" THEN [room EXCEPT !.connS = TRUE, !.didReconnect = TRUE]
             ELSE [room EXCEPT !.seats =
                    [i \in 1..Len(room.seats) |->
                       IF room.seats[i].id = pid
                       THEN [room.seats[i] EXCEPT !.connected = TRUE]
                       ELSE room.seats[i]],
                    !.didReconnect = TRUE]
  /\ depth' = depth + 1
  /\ UNCHANGED <<g1, g2, perm>>

Disconnect(pid) ==
  /\ depth < MaxDepth
  /\ ~room.didDisconnect
  /\ pid \in {"A", "B"}
  /\ room.seats[PlayerIndexSeat(pid)].connected
  /\ room' = [room EXCEPT !.seats =
                [i \in 1..Len(room.seats) |->
                   IF room.seats[i].id = pid
                   THEN [room.seats[i] EXCEPT !.connected = FALSE]
                   ELSE room.seats[i]],
                !.didDisconnect = TRUE]
  /\ depth' = depth + 1
  /\ UNCHANGED <<g1, g2, perm>>

SpectatorObserve ==
  /\ depth < MaxDepth
  /\ ~room.didSpectate
  /\ room.spec
  /\ room' = [room EXCEPT !.didSpectate = TRUE]
  /\ depth' = depth + 1
  /\ UNCHANGED <<g1, g2, perm>>

StutterBound ==
  /\ depth >= MaxDepth
  /\ UNCHANGED vars

Next ==
  \/ Start
  \/ DeclareOrRespond
  \/ ProveRevealReturn
  \/ \E pid \in {"A", "B", "S"} : Reconnect(pid)
  \/ \E pid \in {"A", "B"} : Disconnect(pid)
  \/ SpectatorObserve
  \/ StutterBound

Spec == Init /\ [][Next]_vars

(***************************************************************************)
(* Invariants                                                              *)
(***************************************************************************)
Room1 == MetaRoom(g1)
Room2 == MetaRoom(g2)

NoSecretLeakToOpponentsInv ==
  /\ NoSecretLeakToOpponents(Room1, Leak)
  /\ NoSecretLeakToOpponents(Room2, Leak)

NoDeckOrderLeakInv ==
  /\ NoDeckOrderLeak(Room1, Leak)
  /\ NoDeckOrderLeak(Room2, Leak)

SpectatorIsolationInv ==
  /\ SpectatorIsolation(Room1, Leak)
  /\ SpectatorIsolation(Room2, Leak)

Snapshots(game, LeakFlag) ==
  LET r == MetaRoom(game)
  IN [ A |-> BuildSnapshot(r, "A", "player", LeakFlag),
       B |-> BuildSnapshot(r, "B", "player", LeakFlag),
       S |-> BuildSnapshot(r, "S", "spectator", LeakFlag) ]

\* Non-interference: if a viewer is allowed to see the same clear cards in
\* both worlds, that viewer's broadcast snapshot is bit-for-bit identical.
\* Permuting hidden cards therefore cannot change a non-owner's view.
NonInterferenceInv ==
  IF ~room.started THEN
    Snapshots(g1, Leak) = Snapshots(g2, Leak)
  ELSE
    \A v \in Viewers :
      AllowedClearObs(g1, v, TRUE) = AllowedClearObs(g2, v, TRUE)
        => Snapshots(g1, Leak)[v] = Snapshots(g2, Leak)[v]

Safety ==
  /\ NoSecretLeakToOpponentsInv
  /\ NoDeckOrderLeakInv
  /\ SpectatorIsolationInv
  /\ NonInterferenceInv

TypeOK ==
  /\ perm \in Perms
  /\ depth \in 0..MaxDepth
  /\ room.started \in BOOLEAN

=============================================================================
