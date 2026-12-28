--------------------------- MODULE Projection ---------------------------
(***************************************************************************)
(* 1-to-1 model of the Coup hidden-information projection boundary.        *)
(*                                                                         *)
(* Real code this module mirrors:                                          *)
(*   packages/coup-engine/src/project.ts                                   *)
(*     projectStateForPlayer / hiddenCardIdsForViewer                      *)
(*   src/shared/snapshot.ts                                                *)
(*     buildSnapshot / hiddenIdsForViewer / findLeakedCardIds              *)
(*   src/server/index.ts                                                   *)
(*     broadcast(): per-seat player snapshot, per-spectator snapshot       *)
(*                                                                         *)
(* Hidden cards: opponents' unrevealed influences, Court Deck order and    *)
(* contents, and Ambassador Exchange draws for every viewer except the     *)
(* exchanging actor. Revealed cards, coin counts, influence COUNTS, deck   *)
(* COUNT, claims, and public phase tags are observable.                    *)
(***************************************************************************)
EXTENDS Naturals, Sequences, FiniteSets, TLC

Players == <<"A", "B">>
Spectator == "S"
Viewers == {"A", "B", "S"}
Roles == {"duke", "assassin", "captain", "ambassador", "contessa"}

\* Bounded unique cards. Ids match the engine's `card-N` scheme so a leak of
\* an id is comparable to findLeakedCardIds on the real JSON frame.
Cards == {
  [id |-> "card-0", role |-> "duke"],
  [id |-> "card-1", role |-> "assassin"],
  [id |-> "card-2", role |-> "captain"],
  [id |-> "card-3", role |-> "ambassador"],
  [id |-> "card-4", role |-> "contessa"],
  [id |-> "card-5", role |-> "duke"]
}

CardIds == {c.id : c \in Cards}

CanonicalDeal ==
  [ a |-> <<[id |-> "card-0", role |-> "duke"],
           [id |-> "card-1", role |-> "assassin"]>>,
    b |-> <<[id |-> "card-2", role |-> "captain"],
           [id |-> "card-3", role |-> "ambassador"]>>,
    deck |-> <<[id |-> "card-4", role |-> "contessa"],
              [id |-> "card-5", role |-> "duke"]>> ]

RECURSIVE SeqToSet(_)
SeqToSet(s) ==
  IF s = <<>> THEN {} ELSE {Head(s)} \cup SeqToSet(Tail(s))

RECURSIVE SeqLen(_)
SeqLen(s) == IF s = <<>> THEN 0 ELSE 1 + SeqLen(Tail(s))

ContainsId(seq, id) ==
  \E i \in 1..Len(seq) : seq[i].id = id

IndexOfId(seq, id) ==
  CHOOSE i \in 1..Len(seq) : seq[i].id = id

RemoveIndex(seq, i) ==
  [j \in 1..(Len(seq) - 1) |-> IF j < i THEN seq[j] ELSE seq[j + 1]]

RemoveId(seq, id) ==
  IF ContainsId(seq, id) THEN RemoveIndex(seq, IndexOfId(seq, id)) ELSE seq

AppendSeq(seq, x) == seq \o <<x>>

ReverseSeq(seq) ==
  [i \in 1..Len(seq) |-> seq[Len(seq) - i + 1]]

RotateSeq(seq) ==
  IF Len(seq) <= 1 THEN seq ELSE Tail(seq) \o <<Head(seq)>>

SwapFirstTwo(seq) ==
  IF Len(seq) < 2 THEN seq
  ELSE [i \in 1..Len(seq) |->
          IF i = 1 THEN seq[2] ELSE IF i = 2 THEN seq[1] ELSE seq[i]]

PlayerIndex(game, pid) ==
  CHOOSE i \in 1..Len(game.players) : game.players[i].id = pid

GetPlayer(game, pid) == game.players[PlayerIndex(game, pid)]

ReplacePlayer(game, next) ==
  [game EXCEPT !.players =
     [i \in 1..Len(game.players) |->
        IF game.players[i].id = next.id THEN next ELSE game.players[i]]]

IsAlive(player) == Len(player.influences) > 0

LivingIds(game) ==
  {game.players[i].id : i \in {j \in 1..Len(game.players) : IsAlive(game.players[j])}}

OtherLiving(game, pid) == LivingIds(game) \ {pid}

NextLiving(game, from) ==
  LET ids == game.players
      start == PlayerIndex(game, from)
  IN CHOOSE pid \in LivingIds(game) :
       /\ pid # from
       /\ \A k \in 1..Len(ids) :
            \/ ids[((start + k - 1) % Len(ids)) + 1].id = pid
            \/ ~IsAlive(ids[((start + k - 1) % Len(ids)) + 1])
            \/ (\E m \in 1..(k - 1) :
                  ids[((start + m - 1) % Len(ids)) + 1].id = pid)

\* The real nextLivingActor walks clockwise. With two seats this is the other
\* living player when one exists.
OtherPlayer(pid) == IF pid = "A" THEN "B" ELSE "A"

VisibleCard(card) == [visibility |-> "visible", id |-> card.id, role |-> card.role]
HiddenCard == [visibility |-> "hidden"]

(***************************************************************************)
(* Engine projection: packages/coup-engine/src/project.ts                  *)
(***************************************************************************)
ProjectPlayer(game, viewer, pid) ==
  LET player == GetPlayer(game, pid)
      own == pid = viewer
  IN [ id |-> player.id,
       coins |-> player.coins,
       influenceCount |-> Len(player.influences),
       influences |-> [i \in 1..Len(player.influences) |->
                         IF own THEN VisibleCard(player.influences[i])
                         ELSE HiddenCard],
       revealed |-> player.revealed,
       eliminated |-> ~IsAlive(player) ]

ProjectPhase(game, viewer) ==
  LET phase == game.phase
  IN IF phase.kind # "awaitExchange" THEN phase
     ELSE IF phase.actor = viewer THEN
            [ kind |-> "awaitExchange",
              actor |-> phase.actor,
              drawn |-> [i \in 1..Len(phase.drawn) |-> VisibleCard(phase.drawn[i])],
              drawnCount |-> Len(phase.drawn) ]
          ELSE
            [ kind |-> "awaitExchange",
              actor |-> phase.actor,
              drawn |-> [i \in 1..Len(phase.drawn) |-> HiddenCard],
              drawnCount |-> Len(phase.drawn) ]

ProjectStateForPlayer(game, pid) ==
  [ players |-> [i \in 1..Len(game.players) |->
                   ProjectPlayer(game, pid, game.players[i].id)],
    deckCount |-> Len(game.deck),
    treasury |-> game.treasury,
    bank |-> game.bank,
    phase |-> ProjectPhase(game, pid),
    actor |-> game.actor,
    turn |-> game.turn ]

HiddenCardIdsForViewer(game, viewer) ==
  LET deckIds == {game.deck[i].id : i \in 1..Len(game.deck)}
      oppIds == UNION { {GetPlayer(game, pid).influences[j].id :
                           j \in 1..Len(GetPlayer(game, pid).influences)} :
                         pid \in {Players[k] : k \in 1..Len(Players)} \ {viewer} }
      drawnIds ==
        IF game.phase.kind = "awaitExchange" /\ game.phase.actor # viewer
        THEN {game.phase.drawn[i].id : i \in 1..Len(game.phase.drawn)}
        ELSE {}
  IN deckIds \cup oppIds \cup drawnIds

HiddenIdsForSpectator(game) ==
  LET deckIds == {game.deck[i].id : i \in 1..Len(game.deck)}
      infIds == UNION { {game.players[p].influences[j].id :
                           j \in 1..Len(game.players[p].influences)} :
                         p \in 1..Len(game.players) }
      drawnIds ==
        IF game.phase.kind = "awaitExchange"
        THEN {game.phase.drawn[i].id : i \in 1..Len(game.phase.drawn)}
        ELSE {}
  IN deckIds \cup infIds \cup drawnIds

(***************************************************************************)
(* Wire snapshot: src/shared/snapshot.ts buildSnapshot                     *)
(* Leak is a CONSTANT so the mutant config can inject a broadcast bug.     *)
(***************************************************************************)
VisibleCardsFromProjected(cards) ==
  LET vis == {i \in 1..Len(cards) : cards[i].visibility = "visible"}
  IN [k \in 1..Cardinality(vis) |->
        LET idx == CHOOSE i \in vis :
                     Cardinality({j \in vis : j < i}) = k - 1
        IN [id |-> cards[idx].id, role |-> cards[idx].role]]

WaitingOn(game) ==
  CASE game.phase.kind = "awaitAction" -> {game.phase.actor}
    [] game.phase.kind = "awaitActionChallenge" -> SeqToSet(game.phase.pending)
    [] game.phase.kind = "awaitBlock" -> SeqToSet(game.phase.pending)
    [] game.phase.kind = "awaitBlockChallenge" -> SeqToSet(game.phase.pending)
    [] game.phase.kind = "awaitProve" -> {game.phase.claimant}
    [] game.phase.kind = "awaitLoseInfluence" -> {game.phase.player}
    [] game.phase.kind = "awaitExchange" -> {game.phase.actor}
    [] OTHER -> {}

ClaimedRoleForAction(action) ==
  CASE action.kind = "tax" -> "duke"
    [] action.kind = "assassinate" -> "assassin"
    [] action.kind = "steal" -> "captain"
    [] action.kind = "exchange" -> "ambassador"
    [] OTHER -> "none"

LegalBlockRoles(kind) ==
  CASE kind = "foreignAid" -> {"duke"}
    [] kind = "steal" -> {"captain", "ambassador"}
    [] kind = "assassinate" -> {"contessa"}
    [] OTHER -> {}

MatchingIndexes(player, role) ==
  {i \in 1..Len(player.influences) : player.influences[i].role = role}

\* Mirrors legalMovesForPlayer. Indexes in TLA+ are 1-based; the real engine
\* is 0-based. The conformance test translates by subtracting 1.
LegalMovesForPlayer(game, pid) ==
  LET phase == game.phase
      player == GetPlayer(game, pid)
  IN IF ~IsAlive(player) \/ phase.kind = "gameOver" THEN {}
     ELSE IF phase.kind = "awaitAction" /\ phase.actor = pid THEN
            LET coups == IF player.coins >= 7
                         THEN {[kind |-> "coup", target |-> OtherPlayer(pid)]}
                         ELSE {}
                assass == IF player.coins >= 3 /\ player.coins < 10
                          THEN {[kind |-> "assassinate", target |-> OtherPlayer(pid)]}
                          ELSE {}
            IN IF player.coins >= 10 THEN coups
               ELSE {[kind |-> "income"],
                     [kind |-> "foreignAid"],
                     [kind |-> "tax"],
                     [kind |-> "exchange"],
                     [kind |-> "steal", target |-> OtherPlayer(pid)]}
                    \cup coups \cup assass
     ELSE IF phase.kind \in {"awaitActionChallenge", "awaitBlockChallenge"}
            /\ pid \in SeqToSet(phase.pending)
          THEN {[kind |-> "challenge"], [kind |-> "pass"]}
     ELSE IF phase.kind = "awaitBlock" /\ pid \in SeqToSet(phase.pending) THEN
            {[kind |-> "pass"]} \cup
              {[kind |-> "block", role |-> r] : r \in LegalBlockRoles(phase.action.kind)}
     ELSE IF phase.kind = "awaitProve" /\ phase.claimant = pid THEN
            {[kind |-> "concede"]} \cup
              {[kind |-> "prove", influenceIndex |-> i] :
                 i \in MatchingIndexes(player, phase.claimedRole)}
     ELSE IF phase.kind = "awaitLoseInfluence" /\ phase.player = pid THEN
            {[kind |-> "reveal", influenceIndex |-> i] :
               i \in 1..Len(player.influences)}
     ELSE IF phase.kind = "awaitExchange" /\ phase.actor = pid THEN
            LET pool == player.influences \o phase.drawn
                pairs == {ij \in (1..Len(pool)) \X (1..Len(pool)) : ij[1] < ij[2]}
            IN {[kind |-> "returnCards",
                 cardIds |-> <<pool[ij[1]].id, pool[ij[2]].id>>] : ij \in pairs}
     ELSE {}

\* TLC cannot compare a record with the string "none", so optional records
\* carry a `present` flag instead of a mixed-type sentinel.
Absent == [present |-> FALSE]

SeatRecord(room, game, pid) ==
  LET seat == CHOOSE s \in 1..Len(room.seats) : room.seats[s].id = pid
      live == room.started
  IN [ id |-> pid,
       name |-> room.seats[seat].name,
       coins |-> IF live THEN GetPlayer(game, pid).coins ELSE 0,
       influenceCount |-> IF live THEN Len(GetPlayer(game, pid).influences) ELSE 0,
       revealed |-> IF live THEN GetPlayer(game, pid).revealed ELSE <<>>,
       alive |-> IF live THEN IsAlive(GetPlayer(game, pid)) ELSE TRUE,
       connected |-> room.seats[seat].connected,
       host |-> pid = room.hostId,
       bot |-> room.seats[seat].bot ]

\* Injected leak used only when CONSTANT Leak is TRUE: every seat's
\* unrevealed influences are copied onto the public players list.
LeakedInfluences(game, pid) ==
  [i \in 1..Len(GetPlayer(game, pid).influences) |->
     VisibleCard(GetPlayer(game, pid).influences[i])]

BuildSnapshot(room, viewerId, role, Leak) ==
  LET game == room.game
      live == room.started
      projected ==
        IF live /\ role = "player" /\ viewerId \in {"A", "B"}
        THEN [present |-> TRUE, state |-> ProjectStateForPlayer(game, viewerId)]
        ELSE Absent
      players ==
        [i \in 1..Len(room.seats) |->
           LET base == SeatRecord(room, game, room.seats[i].id)
           IN IF Leak /\ live
              THEN [base EXCEPT !.revealed =
                      base.revealed \o LeakedInfluences(game, room.seats[i].id)]
              ELSE base]
      ownProjected ==
        IF projected.present = FALSE THEN Absent
        ELSE [present |-> TRUE,
              player |-> projected.state.players[PlayerIndex(game, viewerId)]]
      exchangeDrawn ==
        IF projected.present
           /\ projected.state.phase.kind = "awaitExchange"
           /\ projected.state.phase.actor = viewerId
        THEN VisibleCardsFromProjected(projected.state.phase.drawn)
        ELSE <<>>
      you ==
        IF role = "spectator" THEN
          [present |-> viewerId # "none",
           id |-> viewerId, role |-> "spectator",
           cards |-> <<>>, exchangeDrawn |-> <<>>]
        ELSE IF viewerId \in {"A", "B"} THEN
          [ present |-> TRUE,
            id |-> viewerId,
            role |-> "player",
            cards |-> IF ownProjected.present
                      THEN VisibleCardsFromProjected(ownProjected.player.influences)
                      ELSE <<>>,
            exchangeDrawn |-> exchangeDrawn ]
        ELSE [present |-> FALSE, id |-> "none", role |-> "none",
              cards |-> <<>>, exchangeDrawn |-> <<>>]
  IN [ roomCode |-> room.code,
       hostId |-> room.hostId,
       started |-> room.started,
       phaseKind |-> IF live THEN game.phase.kind ELSE "lobby",
       you |-> you,
       players |-> players,
       actorId |-> IF live /\ game.phase.kind # "gameOver"
                   THEN game.actor ELSE "none",
       waitingOn |-> IF live THEN WaitingOn(game) ELSE {},
       influenceLossPlayerId |->
         IF live /\ game.phase.kind = "awaitLoseInfluence"
         THEN game.phase.player ELSE "none",
       exchangePlayerId |->
         IF live /\ game.phase.kind = "awaitExchange"
         THEN game.phase.actor ELSE "none",
       proveClaimantId |->
         IF live /\ game.phase.kind = "awaitProve"
         THEN game.phase.claimant ELSE "none",
       winnerId |->
         IF live /\ game.phase.kind = "gameOver"
         THEN game.phase.winner ELSE "none",
       treasury |-> IF live THEN game.treasury ELSE 0,
       turn |-> IF live THEN game.turn ELSE 0,
       log |-> IF room.started THEN <<"table">> ELSE <<"Waiting in lobby.">>,
       legal |-> IF role = "player" /\ live /\ viewerId \in {"A", "B"}
                 THEN LegalMovesForPlayer(game, viewerId) ELSE {} ]

BroadcastFrames(room, Leak) ==
  [ A |-> [type |-> "snapshot", snapshot |-> BuildSnapshot(room, "A", "player", Leak)],
    B |-> [type |-> "snapshot", snapshot |-> BuildSnapshot(room, "B", "player", Leak)],
    S |-> [type |-> "snapshot", snapshot |-> BuildSnapshot(room, "S", "spectator", Leak)] ]

(***************************************************************************)
(* Structural leak predicates. Card ids are unique, so appearance of a     *)
(* hidden id in a viewer frame is a leak. Roles of hidden cards are also    *)
(* checked on the projected influence / exchange-draw slots, matching      *)
(* project.ts (hidden cards carry neither id nor role).                    *)
(***************************************************************************)
IdsInSeq(seq) ==
  IF Len(seq) = 0 THEN {}
  ELSE {seq[i].id : i \in 1..Len(seq)}

IdsInLegal(legal) ==
  UNION { IF cmd.kind = "returnCards" THEN {cmd.cardIds[1], cmd.cardIds[2]}
          ELSE {} : cmd \in legal }

IdsInSnapshot(snap) ==
  LET playerRevealed ==
        UNION {IdsInSeq(snap.players[i].revealed) : i \in 1..Len(snap.players)}
      youCards ==
        IF snap.you.present THEN IdsInSeq(snap.you.cards) ELSE {}
      youDrawn ==
        IF snap.you.present THEN IdsInSeq(snap.you.exchangeDrawn) ELSE {}
  IN playerRevealed \cup youCards \cup youDrawn \cup IdsInLegal(snap.legal)

IdsInProjected(proj) ==
  LET inf ==
        UNION { LET cards == proj.players[i].influences
                IN {cards[j].id : j \in {k \in 1..Len(cards) :
                                          cards[k].visibility = "visible"}}
              : i \in 1..Len(proj.players) }
      rev == UNION {IdsInSeq(proj.players[i].revealed) : i \in 1..Len(proj.players)}
      drawn ==
        IF proj.phase.kind # "awaitExchange" THEN {}
        ELSE LET cards == proj.phase.drawn
             IN {cards[j].id : j \in {k \in 1..Len(cards) :
                                       cards[k].visibility = "visible"}}
  IN inf \cup rev \cup drawn

HiddenProjectedSlotsClean(proj, viewer) ==
  /\ \A i \in 1..Len(proj.players) :
       LET p == proj.players[i]
       IN IF p.id = viewer THEN
            \A j \in 1..Len(p.influences) : p.influences[j].visibility = "visible"
          ELSE
            \A j \in 1..Len(p.influences) : p.influences[j] = HiddenCard
  /\ IF proj.phase.kind # "awaitExchange" THEN TRUE
     ELSE IF proj.phase.actor = viewer THEN
            \A j \in 1..Len(proj.phase.drawn) :
              proj.phase.drawn[j].visibility = "visible"
          ELSE
            \A j \in 1..Len(proj.phase.drawn) :
              proj.phase.drawn[j] = HiddenCard

NoSecretLeakToOpponents(room, Leak) ==
  IF ~room.started THEN TRUE
  ELSE
    \A pid \in {"A", "B"} :
      LET snap == BuildSnapshot(room, pid, "player", Leak)
          proj == ProjectStateForPlayer(room.game, pid)
          hidden == HiddenCardIdsForViewer(room.game, pid)
      IN /\ IdsInSnapshot(snap) \cap hidden = {}
         /\ IdsInProjected(proj) \cap hidden = {}
         /\ HiddenProjectedSlotsClean(proj, pid)

NoDeckOrderLeak(room, Leak) ==
  IF ~room.started THEN TRUE
  ELSE
    LET deckIds == {room.game.deck[i].id : i \in 1..Len(room.game.deck)}
        drawnIds ==
          IF room.game.phase.kind = "awaitExchange"
          THEN {room.game.phase.drawn[i].id : i \in 1..Len(room.game.phase.drawn)}
          ELSE {}
    IN /\ \A pid \in {"A", "B"} :
            LET snap == BuildSnapshot(room, pid, "player", Leak)
                allowedDrawn ==
                  IF room.game.phase.kind = "awaitExchange"
                     /\ room.game.phase.actor = pid
                  THEN drawnIds ELSE {}
            IN /\ IdsInSnapshot(snap) \cap deckIds = {}
               /\ IdsInSnapshot(snap) \cap (drawnIds \ allowedDrawn) = {}
       /\ LET spec == BuildSnapshot(room, "S", "spectator", Leak)
          IN IdsInSnapshot(spec) \cap (deckIds \cup drawnIds) = {}

SpectatorIsolation(room, Leak) ==
  LET snap == BuildSnapshot(room, "S", "spectator", Leak)
  IN /\ snap.you.present
     /\ snap.you.role = "spectator"
     /\ snap.you.cards = <<>>
     /\ snap.you.exchangeDrawn = <<>>
     /\ snap.legal = {}
     /\ IF ~room.started THEN TRUE
        ELSE IdsInSnapshot(snap) \cap HiddenIdsForSpectator(room.game) = {}

\* Ordered secrets a viewer is allowed to observe. Order matters: a player
\* sees their own hand as a sequence, so swapping that hand changes the
\* owner's view and must not be treated as a non-interference failure.
AllowedClearObs(game, viewer, started) ==
  IF ~started THEN <<>>
  ELSE IF viewer = "S" THEN
         <<[i \in 1..Len(game.players) |-> game.players[i].revealed]>>
       ELSE
         << GetPlayer(game, viewer).influences,
            [i \in 1..Len(game.players) |-> game.players[i].revealed],
            IF game.phase.kind = "awaitExchange" /\ game.phase.actor = viewer
            THEN game.phase.drawn ELSE <<>> >>

=============================================================================
