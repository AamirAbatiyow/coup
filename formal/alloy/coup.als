module coup

/*
 * FV11 — Alloy relational model of Coup roles, claims, blocks, challenges,
 * and room membership.
 *
 * Source of truth:
 *   packages/coup-engine     roles, 15 cards, influences, actions, claims
 *   src/server/index.ts      rooms: 2–6 seats, spectators, host, start
 *   docs/COUP_RULES_SPEC.md  published base-Coup contract
 *
 * Base Coup in this repository has no Reformation / team-alliance relation.
 * Affiliation is room membership: every Seat belongs to the Room, spectators
 * never occupy a seat, and only seated living players issue commands.
 *
 * Scope: up to 6 players, 15 cards, 10 ordered steps. Bitwidth 6 so that
 * cardinalities through 15 do not overflow.
 */

open util/ordering[State]

/* ---------- roles, cards, room ---------- */

abstract sig Role {}
one sig Duke, Assassin, Captain, Ambassador, Contessa extends Role {}

sig Card {
  role: one Role
}

sig Seat {}
sig Spectator {}

one sig Room {
  seats: set Seat,
  spectators: set Spectator,
  host: one Seat
}

/* ---------- play vocabulary, matching the engine ---------- */

abstract sig ActionKind {}
one sig Income, ForeignAid, Coup, Tax, Assassinate, Steal, Exchange
  extends ActionKind {}

abstract sig PhaseKind {}
one sig AwaitAction, AwaitActionChallenge, AwaitProve, AwaitBlock,
        AwaitBlockChallenge, AwaitLoseInfluence, AwaitExchange, GameOver
  extends PhaseKind {}

abstract sig EventKind {}
one sig EvInit, EvDeclare, EvChallenge, EvPass, EvBlock, EvProve, EvConcede,
        EvReveal, EvReturn, EvStutter
  extends EventKind {}

abstract sig ClaimSource {}
one sig ActionClaim, BlockClaim extends ClaimSource {}

sig State {
  faceDown: Seat -> Card,
  faceUp: Seat -> Card,
  deck: set Card,
  pendingCards: set Card,
  pendingOwner: lone Seat,

  phase: one PhaseKind,
  actor: lone Seat,
  action: lone ActionKind,
  target: lone Seat,
  pending: set Seat,

  claimedRole: lone Role,
  claimant: lone Seat,
  claimSource: lone ClaimSource,

  blocker: lone Seat,
  blockRole: lone Role,
  challenger: lone Seat,
  loser: lone Seat,

  event: one EventKind,
  eventSeat: lone Seat
}

/* ---------- derived relations ---------- */

fun living[st: State]: set Seat {
  { s: Seat | some s.(st.faceDown) }
}

fun eliminated[st: State]: set Seat {
  Seat - living[st]
}

fun heldBy[st: State, s: Seat]: set Card {
  s.(st.faceDown) + s.(st.faceUp)
}

fun allHeld[st: State]: set Card {
  Seat.(st.faceDown) + Seat.(st.faceUp)
}

fun targetedKinds: set ActionKind { Coup + Assassinate + Steal }
fun claimingKinds: set ActionKind { Tax + Assassinate + Steal + Exchange }
fun blockableKinds: set ActionKind { ForeignAid + Steal + Assassinate }

fun claimedRoleOf[a: ActionKind]: lone Role {
  { r: Role |
      (a = Tax and r = Duke) or
      (a = Assassinate and r = Assassin) or
      (a = Steal and r = Captain) or
      (a = Exchange and r = Ambassador) }
}

fun legalBlockRoles[a: ActionKind]: set Role {
  { r: Role |
      (a = ForeignAid and r = Duke) or
      (a = Steal and (r = Captain or r = Ambassador)) or
      (a = Assassinate and r = Contessa) }
}

pred eligibleBlocker[st: State, s: Seat] {
  s in living[st]
  (
    (st.action = ForeignAid and s != st.actor) or
    ((st.action = Steal or st.action = Assassinate) and s = st.target)
  )
}

/* ---------- universe ---------- */

fact CardUniverse {
  #Card = 15
  all r: Role | #{ c: Card | c.role = r } = 3
}

fact RoomMembership {
  Room.seats = Seat
  Room.spectators = Spectator
  #Seat >= 2
  #Seat <= 6
  Room.host in Room.seats
}

/* ---------- well-formed snapshots ---------- */

pred cardsPartitioned[st: State] {
  allHeld[st] + st.deck + st.pendingCards = Card
  no allHeld[st] & st.deck
  no allHeld[st] & st.pendingCards
  no st.deck & st.pendingCards
  all disj a, b: Seat | no heldBy[st, a] & heldBy[st, b]
  all s: Seat | no s.(st.faceDown) & s.(st.faceUp)
  all c: Card | lone (st.faceDown).c
  all c: Card | lone (st.faceUp).c
}

pred influenceShape[st: State] {
  all s: Seat | #heldBy[st, s] = 2
  all s: Seat | #s.(st.faceDown) <= 2
  st.phase = AwaitExchange implies {
    #st.pendingCards = 2
    st.pendingOwner = st.actor
    st.actor in living[st]
  } else {
    no st.pendingCards
    no st.pendingOwner
  }
}

pred targetingShape[st: State] {
  some st.action implies {
    st.action in targetedKinds implies {
      some st.target
      some st.actor
      st.target != st.actor
    } else {
      no st.target
    }
  } else {
    no st.target
  }
}

pred claimAndBlockShape[st: State] {
  some st.challenger implies {
    st.phase = AwaitProve
    some st.claimedRole
    some st.claimant
    some st.claimSource
    st.challenger != st.claimant
  }
  some st.blockRole implies {
    some st.action
    some st.blocker
    st.action in blockableKinds
    st.blockRole in legalBlockRoles[st.action]
  }
  some st.claimedRole <=> some st.claimant
  st.claimSource = ActionClaim implies {
    st.action in claimingKinds
    st.claimedRole = claimedRoleOf[st.action]
    st.claimant = st.actor
  }
  st.claimSource = BlockClaim implies {
    st.action in blockableKinds
    st.blocker = st.claimant
    st.blockRole = st.claimedRole
    st.claimedRole in legalBlockRoles[st.action]
  }
}

pred phaseShape[st: State] {
  st.phase = AwaitAction implies {
    no st.action and no st.pending and no st.claimedRole
    no st.claimant and no st.claimSource and no st.blocker
    no st.blockRole and no st.challenger and no st.loser
    some st.actor
    st.actor in living[st]
  }
  st.phase = AwaitActionChallenge implies {
    some st.actor
    st.actor in living[st]
    st.action in claimingKinds
    st.claimSource = ActionClaim
    st.pending in living[st] - st.actor
    some st.pending
    no st.blocker and no st.blockRole and no st.challenger and no st.loser
  }
  st.phase = AwaitBlock implies {
    some st.actor
    st.actor in living[st]
    st.action in blockableKinds
    no st.blocker and no st.blockRole and no st.challenger and no st.loser
    st.action = ForeignAid implies st.pending in living[st] - st.actor
    st.action != ForeignAid implies st.pending in st.target & living[st]
    some st.pending
  }
  st.phase = AwaitBlockChallenge implies {
    some st.actor
    st.action in blockableKinds
    st.claimSource = BlockClaim
    some st.blocker
    st.pending in living[st] - st.blocker
    some st.pending
    no st.challenger and no st.loser
  }
  st.phase = AwaitProve implies {
    some st.actor
    some st.challenger and some st.claimant
    no st.pending and no st.loser
  }
  st.phase = AwaitLoseInfluence implies {
    some st.actor
    some st.loser
    st.loser in living[st]
    no st.pending
  }
  st.phase = AwaitExchange implies {
    some st.actor
    no st.pending and no st.loser and no st.challenger
    st.action = Exchange
  }
  st.phase = GameOver implies {
    #living[st] = 1
    no st.pending and no st.challenger
  }
  st.phase != GameOver implies some st.actor
  st.phase != GameOver implies #living[st] >= 2
}

pred liveActors[st: State] {
  st.event in (EvDeclare + EvChallenge + EvPass + EvBlock + EvProve + EvConcede + EvReveal + EvReturn) implies
    some st.eventSeat
  st.event = EvInit or st.event = EvStutter implies no st.eventSeat
  // A reactor is living when the command is issued. Concede/Reveal may empty
  // that seat's last face-down card in the same snapshot.
  some st.eventSeat implies {
    st.eventSeat in living[st] or
    (st.event in (EvConcede + EvReveal) and st.eventSeat in eliminated[st])
  }
  some st.challenger implies st.challenger in living[st]
  some st.blocker and st.phase in (AwaitBlockChallenge + AwaitProve) implies
    st.blocker in living[st]
  some st.claimant and st.phase in (AwaitActionChallenge + AwaitBlockChallenge + AwaitProve) implies
    st.claimant in living[st]
  st.actor in Room.seats or no st.actor
  st.eventSeat in Room.seats or no st.eventSeat
  st.pending in Room.seats
}

pred WellFormed[st: State] {
  cardsPartitioned[st]
  influenceShape[st]
  targetingShape[st]
  claimAndBlockShape[st]
  phaseShape[st]
  liveActors[st]
}

/* ---------- frames ---------- */

pred sameCards[st, st2: State] {
  st2.faceDown = st.faceDown
  st2.faceUp = st.faceUp
  st2.deck = st.deck
  st2.pendingCards = st.pendingCards
  st2.pendingOwner = st.pendingOwner
}

pred clearPlay[st2: State] {
  no st2.action
  no st2.target
  no st2.pending
  no st2.claimedRole
  no st2.claimant
  no st2.claimSource
  no st2.blocker
  no st2.blockRole
  no st2.challenger
  no st2.loser
}

pred copyAction[st, st2: State] {
  st2.actor = st.actor
  st2.action = st.action
  st2.target = st.target
}

pred flipOne[st, st2: State, victim: Seat, c: Card] {
  c in victim.(st.faceDown)
  st2.faceDown = st.faceDown - (victim -> c)
  st2.faceUp = st.faceUp + (victim -> c)
  st2.deck = st.deck
  no st2.pendingCards
  no st2.pendingOwner
}

pred nextTurn[st, st2: State] {
  #living[st2] = 1 implies {
    st2.phase = GameOver
    st2.actor = living[st2]
    clearPlay[st2]
  } else {
    st2.phase = AwaitAction
    some s: living[st2] | st2.actor = s
    clearPlay[st2]
  }
}

pred loseInfluence[st, st2: State, victim: Seat] {
  victim in living[st]
  #victim.(st.faceDown) = 1 implies {
    some c: victim.(st.faceDown) | flipOne[st, st2, victim, c]
    nextTurn[st, st2]
  }
  #victim.(st.faceDown) = 2 implies {
    sameCards[st, st2]
    st2.phase = AwaitLoseInfluence
    st2.loser = victim
    st2.actor = st.actor
    st2.action = st.action
    st2.target = st.target
    no st2.pending
    no st2.challenger
    st2.claimedRole = st.claimedRole
    st2.claimant = st.claimant
    st2.claimSource = st.claimSource
    st2.blocker = st.blocker
    st2.blockRole = st.blockRole
  }
}

/* ---------- initial deal ---------- */

pred Init[st: State] {
  WellFormed[st]
  st.event = EvInit
  no st.eventSeat
  st.phase = AwaitAction
  some st.actor
  st.actor in living[st]
  no st.faceUp
  all s: Seat | #s.(st.faceDown) = 2
  #st.deck = minus[15, mul[2, #Seat]]
}

/* ---------- legal steps ---------- */

pred Declare[st, st2: State] {
  st.phase = AwaitAction
  st.actor in living[st]
  st2.event = EvDeclare
  st2.eventSeat = st.actor
  st2.actor = st.actor
  some a: ActionKind {
    st2.action = a
    a in targetedKinds implies some t: living[st] - st.actor | st2.target = t
    a not in targetedKinds implies no st2.target

    a = Income implies {
      sameCards[st, st2]
      nextTurn[st, st2]
    }
    a = Coup implies {
      loseInfluence[st, st2, st2.target]
    }
    a = ForeignAid implies {
      sameCards[st, st2]
      st2.phase = AwaitBlock
      st2.pending = living[st] - st.actor
      no st2.claimedRole and no st2.claimant and no st2.claimSource
      no st2.blocker and no st2.blockRole and no st2.challenger and no st2.loser
    }
    a in claimingKinds implies {
      sameCards[st, st2]
      st2.phase = AwaitActionChallenge
      st2.claimedRole = claimedRoleOf[a]
      st2.claimant = st.actor
      st2.claimSource = ActionClaim
      st2.pending = living[st] - st.actor
      no st2.blocker and no st2.blockRole and no st2.challenger and no st2.loser
    }
  }
}

pred Challenge[st, st2: State] {
  st.phase in (AwaitActionChallenge + AwaitBlockChallenge)
  some who: st.pending {
    who in living[st]
    who != st.claimant
    st2.event = EvChallenge
    st2.eventSeat = who
    st2.challenger = who
    st2.phase = AwaitProve
    no st2.pending
    sameCards[st, st2]
    copyAction[st, st2]
    st2.claimedRole = st.claimedRole
    st2.claimant = st.claimant
    st2.claimSource = st.claimSource
    st2.blocker = st.blocker
    st2.blockRole = st.blockRole
    no st2.loser
  }
}

pred resolveAfterWindow[st, st2: State] {
  st.action = ForeignAid or st.action = Tax or st.action = Steal or st.action = Income implies {
    sameCards[st, st2]
    nextTurn[st, st2]
  }
  st.action = Assassinate implies loseInfluence[st, st2, st.target]
  st.action = Exchange implies {
    st.actor in living[st]
    #st.deck >= 2
    some d1, d2: st.deck {
      d1 != d2
      st2.pendingCards = d1 + d2
      st2.pendingOwner = st.actor
      st2.deck = st.deck - d1 - d2
      st2.faceDown = st.faceDown
      st2.faceUp = st.faceUp
    }
    st2.phase = AwaitExchange
    copyAction[st, st2]
    st2.claimedRole = st.claimedRole
    st2.claimant = st.claimant
    st2.claimSource = st.claimSource
    no st2.pending and no st2.blocker and no st2.blockRole
    no st2.challenger and no st2.loser
  }
}

pred PassWindow[st, st2: State] {
  st.phase in (AwaitActionChallenge + AwaitBlock + AwaitBlockChallenge)
  some who: st.pending {
    who in living[st]
    st2.event = EvPass
    st2.eventSeat = who
    sameCards[st, st2]
    copyAction[st, st2]
    st2.claimedRole = st.claimedRole
    st2.claimant = st.claimant
    st2.claimSource = st.claimSource
    st2.blocker = st.blocker
    st2.blockRole = st.blockRole
    no st2.challenger and no st2.loser

    some (st.pending - who) implies {
      st2.phase = st.phase
      st2.pending = st.pending - who
    } else {
      no st2.pending
      st.phase = AwaitActionChallenge implies {
        st.action in blockableKinds implies {
          st2.phase = AwaitBlock
          st.action = ForeignAid implies st2.pending = living[st] - st.actor
          st.action != ForeignAid implies st2.pending = st.target & living[st]
        } else {
          resolveAfterWindow[st, st2]
        }
      }
      st.phase = AwaitBlock implies resolveAfterWindow[st, st2]
      st.phase = AwaitBlockChallenge implies nextTurn[st, st2]
    }
  }
}

pred Block[st, st2: State] {
  st.phase = AwaitBlock
  some who: st.pending, r: Role {
    eligibleBlocker[st, who]
    r in legalBlockRoles[st.action]
    st2.event = EvBlock
    st2.eventSeat = who
    st2.phase = AwaitBlockChallenge
    st2.blocker = who
    st2.blockRole = r
    st2.claimedRole = r
    st2.claimant = who
    st2.claimSource = BlockClaim
    st2.pending = living[st] - who
    no st2.challenger and no st2.loser
    copyAction[st, st2]
    sameCards[st, st2]
  }
}

pred Prove[st, st2: State] {
  st.phase = AwaitProve
  st.claimant in living[st]
  st.challenger in living[st]
  some c: st.claimant.(st.faceDown), drawn: st.deck {
    c.role = st.claimedRole
    // Intermediate layout after the proof swap, then the challenger loses influence.
    let swappedDown = st.faceDown - (st.claimant -> c) + (st.claimant -> drawn) {
      let swappedDeck = st.deck - drawn + c {
        #st.challenger.(st.faceDown) = 1 implies {
          some v: st.challenger.(st.faceDown) {
            st2.faceDown = swappedDown - (st.challenger -> v)
            st2.faceUp = st.faceUp + (st.challenger -> v)
            st2.deck = swappedDeck
            no st2.pendingCards and no st2.pendingOwner
          }
          nextTurn[st, st2]
        }
        #st.challenger.(st.faceDown) = 2 implies {
          st2.faceDown = swappedDown
          st2.faceUp = st.faceUp
          st2.deck = swappedDeck
          no st2.pendingCards and no st2.pendingOwner
          st2.phase = AwaitLoseInfluence
          st2.loser = st.challenger
          copyAction[st, st2]
          st2.claimedRole = st.claimedRole
          st2.claimant = st.claimant
          st2.claimSource = st.claimSource
          st2.blocker = st.blocker
          st2.blockRole = st.blockRole
          no st2.pending and no st2.challenger
        }
      }
    }
  }
  st2.event = EvProve
  st2.eventSeat = st.claimant
}

pred Concede[st, st2: State] {
  st.phase = AwaitProve
  st.claimant in living[st]
  st2.event = EvConcede
  st2.eventSeat = st.claimant
  loseInfluence[st, st2, st.claimant]
}

pred Reveal[st, st2: State] {
  st.phase = AwaitLoseInfluence
  some st.loser
  some c: st.loser.(st.faceDown) {
    flipOne[st, st2, st.loser, c]
  }
  st2.event = EvReveal
  st2.eventSeat = st.loser
  nextTurn[st, st2]
}

pred ReturnExchange[st, st2: State] {
  st.phase = AwaitExchange
  st.actor in living[st]
  let pool = st.actor.(st.faceDown) + st.pendingCards {
    some r1, r2: pool {
      r1 != r2
      let kept = pool - r1 - r2 {
        #kept = #st.actor.(st.faceDown)
        st2.faceDown = st.faceDown - (st.actor -> st.actor.(st.faceDown)) + (st.actor -> kept)
        st2.faceUp = st.faceUp
        st2.deck = st.deck + r1 + r2
        no st2.pendingCards and no st2.pendingOwner
      }
    }
  }
  st2.event = EvReturn
  st2.eventSeat = st.actor
  nextTurn[st, st2]
}

pred Stutter[st, st2: State] {
  st.phase = GameOver
  st2.phase = GameOver
  st2.event = EvStutter
  no st2.eventSeat
  sameCards[st, st2]
  st2.actor = st.actor
  clearPlay[st2]
}

pred Step[st, st2: State] {
  WellFormed[st]
  WellFormed[st2]
  Declare[st, st2] or
  Challenge[st, st2] or
  PassWindow[st, st2] or
  Block[st, st2] or
  Prove[st, st2] or
  Concede[st, st2] or
  Reveal[st, st2] or
  ReturnExchange[st, st2] or
  Stutter[st, st2]
}

fact Traces {
  Init[first]
  all st: State - last | Step[st, st.next]
  all st: State | WellFormed[st]
}

/* ---------- required assertions ---------- */

assert NoCardDuplication {
  all st: State, c: Card {
    lone { s: Seat | c in heldBy[st, s] }
    (some s: Seat | c in heldBy[st, s]) implies c not in st.deck
    (some s: Seat | c in s.(st.faceDown)) implies no s2: Seat | c in s2.(st.faceUp)
    c in st.pendingCards implies (c not in allHeld[st] and c not in st.deck)
  }
}

assert ExactRoleCardinality {
  #Card = 15
  all r: Role | #{ c: Card | c.role = r } = 3
  all st: State, r: Role |
    #{ c: Card | c.role = r and (c in allHeld[st] or c in st.deck or c in st.pendingCards) } = 3
}

assert ValidClaimAndBlockRelation {
  all st: State {
    some st.challenger implies {
      st.phase = AwaitProve
      some st.claimedRole
      some st.claimant
      some st.claimSource
      st.challenger != st.claimant
    }
    st.event = EvChallenge implies some st.challenger and some st.claimedRole and some st.claimant
    some st.blockRole implies {
      some st.action
      some st.blocker
      st.action in blockableKinds
      st.blockRole in legalBlockRoles[st.action]
    }
    st.event = EvBlock implies some st.blockRole and st.blockRole in legalBlockRoles[st.action]
    st.claimSource = ActionClaim implies st.claimedRole = claimedRoleOf[st.action]
  }
}

assert NoSelfTargeting {
  all st: State {
    some st.target implies some st.actor and st.target != st.actor
    some st.action and st.action in targetedKinds implies some st.target and st.target != st.actor
  }
}

assert NoDeadActor {
  all st: State {
    all s: eliminated[st] | no s.(st.faceDown)
    some st.eventSeat and st.eventSeat in living[st] implies some st.eventSeat.(st.faceDown)
    some st.eventSeat and st.eventSeat in eliminated[st] implies
      st.event in (EvConcede + EvReveal)
    st.phase = AwaitAction implies some st.actor and st.actor in living[st]
    st.pending in living[st]
    some st.challenger implies some st.challenger.(st.faceDown)
    st.event in (EvChallenge + EvBlock + EvPass + EvProve + EvDeclare + EvReturn) implies
      some st.eventSeat and st.eventSeat in living[st]
    st.event in (EvConcede + EvReveal) implies some st.eventSeat
  }
}

assert RoomMembershipInvariant {
  Room.seats = Seat
  #Room.seats >= 2
  #Room.seats <= 6
  Room.host in Room.seats
  Room.spectators = Spectator
  all st: State {
    st.actor in Room.seats or no st.actor
    st.eventSeat in Room.seats or no st.eventSeat
    st.pending in Room.seats
  }
}

/* ---------- commands ---------- */

run LegalDeal {
  Init[first]
  #Seat = 2
  #first.deck = 11
} for 1 State, exactly 2 Seat, exactly 15 Card, 0 Spectator, 6 Int expect 1

run SixPlayerDeal {
  Init[first]
  #Seat = 6
  #first.deck = 3
} for 1 State, exactly 6 Seat, exactly 15 Card, 2 Spectator, 6 Int expect 1

run TenStepTrace {
  #State = 10
  some st: State | st.event = EvDeclare
} for 10 State, 6 Seat, exactly 15 Card, 3 Spectator, 6 Int expect 1

check NoCardDuplication
  for 10 State, 6 Seat, exactly 15 Card, 3 Spectator, 6 Int expect 0

check ExactRoleCardinality
  for 10 State, 6 Seat, exactly 15 Card, 3 Spectator, 6 Int expect 0

check ValidClaimAndBlockRelation
  for 10 State, 6 Seat, exactly 15 Card, 3 Spectator, 6 Int expect 0

check NoSelfTargeting
  for 10 State, 6 Seat, exactly 15 Card, 3 Spectator, 6 Int expect 0

check NoDeadActor
  for 10 State, 6 Seat, exactly 15 Card, 3 Spectator, 6 Int expect 0

check RoomMembershipInvariant
  for 10 State, 6 Seat, exactly 15 Card, 3 Spectator, 6 Int expect 0
