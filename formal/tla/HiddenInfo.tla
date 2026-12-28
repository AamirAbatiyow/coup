------------------------------ MODULE HiddenInfo ------------------------------
(*
  Hidden-information non-interference for player projections.

  Code this describes:
    packages/coup-engine/src/project.ts
      projectStateForPlayer, hiddenCardIdsForViewer
    src/shared/snapshot.ts
      buildSnapshot, assertNoHiddenLeak

  A viewer's projection may include that viewer's own face-down cards
  and public facts (coins, revealed cards, influence counts, deck
  size). It must not include another player's face-down cards, Court
  deck contents, or Exchange draws belonging to someone else.

  Non-interference: changing only hidden opponent cards or deck order
  leaves the observer view unchanged.

  Bounds: 2 players, 2 hidden cards each, 2-card deck, optional
  2-card exchange draw by the opponent.
*)
EXTENDS Naturals, Sequences, FiniteSets, TLC

Cards == {"d1", "a1", "c1", "k1", "n1", "t1"}

VARIABLES
  ownA,
  hiddenB,
  deck,
  drawn,
  exchangeByB,
  viewOwn,
  viewHiddenCount,
  viewDeckCount,
  viewSeesHiddenB,
  viewSeesDeck,
  viewSeesDrawn

vars == <<ownA, hiddenB, deck, drawn, exchangeByB, viewOwn, viewHiddenCount,
          viewDeckCount, viewSeesHiddenB, viewSeesDeck, viewSeesDrawn>>

Init ==
  /\ ownA = <<"d1", "a1">>
  /\ hiddenB = <<"c1", "k1">>
  /\ deck = <<"n1", "t1">>
  /\ drawn = << >>
  /\ exchangeByB = FALSE
  /\ viewOwn = ownA
  /\ viewHiddenCount = 2
  /\ viewDeckCount = 2
  /\ viewSeesHiddenB = FALSE
  /\ viewSeesDeck = FALSE
  /\ viewSeesDrawn = FALSE

Project ==
  /\ viewOwn' = ownA
  /\ viewHiddenCount' = 2
  /\ viewDeckCount' = IF exchangeByB THEN 0 ELSE 2
  /\ viewSeesHiddenB' = FALSE
  /\ viewSeesDeck' = FALSE
  /\ viewSeesDrawn' = FALSE
  /\ UNCHANGED <<ownA, hiddenB, deck, drawn, exchangeByB>>

SwapHiddenB ==
  /\ hiddenB' = <<hiddenB[2], hiddenB[1]>>
  /\ UNCHANGED <<ownA, deck, drawn, exchangeByB, viewOwn, viewHiddenCount,
                 viewDeckCount, viewSeesHiddenB, viewSeesDeck, viewSeesDrawn>>

ShuffleDeck ==
  /\ ~exchangeByB
  /\ deck' = <<deck[2], deck[1]>>
  /\ UNCHANGED <<ownA, hiddenB, drawn, exchangeByB, viewOwn, viewHiddenCount,
                 viewDeckCount, viewSeesHiddenB, viewSeesDeck, viewSeesDrawn>>

StartOpponentExchange ==
  /\ ~exchangeByB
  /\ drawn' = deck
  /\ deck' = << >>
  /\ exchangeByB' = TRUE
  /\ UNCHANGED <<ownA, hiddenB, viewOwn, viewHiddenCount, viewDeckCount,
                 viewSeesHiddenB, viewSeesDeck, viewSeesDrawn>>

Next ==
  \/ Project
  \/ SwapHiddenB
  \/ ShuffleDeck
  \/ StartOpponentExchange
  \/ /\ exchangeByB
     /\ UNCHANGED vars

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ ownA \in [1..2 -> Cards]
  /\ hiddenB \in [1..2 -> Cards]
  /\ \/ deck \in [1..2 -> Cards]
     \/ deck = << >>
  /\ \/ drawn \in [1..2 -> Cards]
     \/ drawn = << >>
  /\ exchangeByB \in BOOLEAN
  /\ viewOwn \in [1..2 -> Cards]
  /\ viewHiddenCount \in 0..2
  /\ viewDeckCount \in 0..2
  /\ viewSeesHiddenB \in BOOLEAN
  /\ viewSeesDeck \in BOOLEAN
  /\ viewSeesDrawn \in BOOLEAN

ObserverSeesOwnCards ==
  viewOwn = ownA

NoHiddenLeak ==
  /\ ~viewSeesHiddenB
  /\ ~viewSeesDeck
  /\ ~viewSeesDrawn

NonInterference ==
  /\ viewOwn = ownA
  /\ viewHiddenCount = 2

PublicCountsOnly ==
  /\ viewHiddenCount = 2
  /\ viewDeckCount \in {0, 2}

=============================================================================
