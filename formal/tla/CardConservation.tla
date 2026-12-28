--------------------------- MODULE CardConservation ---------------------------
(*
  Card conservation for base Coup.

  Code this describes:
    packages/coup-engine/src/invariants.ts   checkInvariants
    packages/coup-engine/src/query.ts        collectAllCards
    packages/coup-engine/src/apply.ts        revealInfluence, proveClaim,
                                             resolveAction(exchange),
                                             applyReturnCards
    packages/coup-engine/src/createGame.ts   createGame deal

  The 15 character cards are a partition of live influences, face-up
  cards, the Court deck, and pending Exchange draws. Prove returns a
  card to the deck and draws one replacement. Exchange draws 2 and
  returns 2. Influence loss moves a live card to revealed.

  This model tracks counts, not identities. The TypeScript checker
  re-checks unique card ids and the role multiset on the real engine.
*)
EXTENDS Naturals, TLC

CONSTANTS CardCount, Players

ASSUME CardCount = 15
ASSUME Players = 3

VARIABLES live, revealed, deck, pending, step

vars == <<live, revealed, deck, pending, step>>

Sum(f) == f[1] + f[2] + f[3]

Init ==
  /\ live = [i \in 1..Players |-> 2]
  /\ revealed = [i \in 1..Players |-> 0]
  /\ deck = CardCount - (Players * 2)
  /\ pending = 0
  /\ step = 0

Reveal(p) ==
  /\ step < 8
  /\ pending = 0
  /\ live[p] > 0
  /\ live' = [live EXCEPT ![p] = live[p] - 1]
  /\ revealed' = [revealed EXCEPT ![p] = revealed[p] + 1]
  /\ UNCHANGED <<deck, pending>>
  /\ step' = step + 1

Prove(p) ==
  /\ step < 8
  /\ pending = 0
  /\ live[p] > 0
  /\ deck >= 0
  /\ UNCHANGED <<live, revealed, deck, pending>>
  /\ step' = step + 1

ExchangeDraw(p) ==
  /\ step < 8
  /\ pending = 0
  /\ deck >= 2
  /\ live[p] \in {1, 2}
  /\ deck' = deck - 2
  /\ pending' = 2
  /\ UNCHANGED <<live, revealed>>
  /\ step' = step + 1

ExchangeReturn(p) ==
  /\ step < 8
  /\ pending = 2
  /\ live[p] \in {1, 2}
  /\ pending' = 0
  /\ deck' = deck + 2
  /\ UNCHANGED <<live, revealed>>
  /\ step' = step + 1

Done ==
  /\ step = 8
  /\ pending = 0
  /\ UNCHANGED vars

Next ==
  \/ \E p \in 1..Players: Reveal(p)
  \/ \E p \in 1..Players: Prove(p)
  \/ \E p \in 1..Players: ExchangeDraw(p)
  \/ \E p \in 1..Players: ExchangeReturn(p)
  \/ Done

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ live \in [1..Players -> 0..2]
  /\ revealed \in [1..Players -> 0..2]
  /\ deck \in 0..CardCount
  /\ pending \in {0, 2}
  /\ step \in 0..8

FifteenCards ==
  Sum(live) + Sum(revealed) + deck + pending = CardCount

InfluenceAccounting ==
  \A p \in 1..Players: live[p] + revealed[p] = 2

ExchangePendingIsTwo ==
  pending \in {0, 2}

=============================================================================
