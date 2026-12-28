/-
Operational semantics of Coup resolution. `step` is a total function:
illegal commands return `Except.error`, legal commands return the next table.
-/

import CoupResolution.WellFormed

namespace CoupResolution

def Game.setPlayer (g : Game) (i : Nat) (p : Player) : Game :=
  { g with players := g.players.set i p }

def Game.addCoins (g : Game) (i : Nat) (amount : Nat) : Game :=
  match g.player? i with
  | some p => g.setPlayer i { p with coins := p.coins + amount }
  | none => g

def Game.payToTreasury (g : Game) (i : Nat) (amount : Nat) : Game :=
  match g.player? i with
  | some p =>
    let paid := min amount p.coins
    { (g.setPlayer i { p with coins := p.coins - paid }) with
      treasury := g.treasury + paid }
  | none => g

def Game.takeTreasury (g : Game) (amount : Nat) : Game × Nat :=
  let taken := min amount g.treasury
  ({ g with treasury := g.treasury - taken }, taken)

def Game.nextLivingActor (g : Game) (fromSeat : Nat) : Nat :=
  let n := g.players.length
  if n == 0 then fromSeat
  else
    let candidates := (List.range n).map (fun s => (fromSeat + 1 + s) % n)
    match candidates.find? (fun j =>
        match g.player? j with
        | some p => p.living
        | none => false) with
    | some j => j
    | none => fromSeat

def Game.endTurn (g : Game) : Game :=
  match g.livingWinner with
  | some w => { g with phase := .gameOver w }
  | none =>
    match g.phase with
    | .gameOver _ => g
    | _ =>
      let next := g.nextLivingActor g.actor
      { g with actor := next, turn := g.turn + 1, phase := .awaitAction next }

def Game.eliminateIfDead (g : Game) (i : Nat) : Game :=
  match g.player? i with
  | some p =>
    if p.influences.isEmpty && p.coins != 0 then
      { (g.setPlayer i { p with coins := 0 }) with treasury := g.treasury + p.coins }
    else g
  | none => g

def Game.revealInfluence (g : Game) (i : Nat) (idx : Nat) : Game :=
  match g.player? i with
  | some p =>
    match p.influences[idx]? with
    | some card =>
      let influences := p.influences.eraseIdx idx
      let nextPlayer : Player := { p with influences, revealed := p.revealed ++ [card] }
      (g.setPlayer i nextPlayer).eliminateIfDead i
    | none => g
  | none => g

/-- Return the proved card to the Court deck and draw a replacement. -/
def swapProvedCard (influences : List Role) (idx : Nat) (deck : List Role) :
    Option (List Role × List Role) :=
  match influences[idx]? with
  | none => none
  | some card =>
    let remaining := influences.eraseIdx idx
    match deck ++ [card] with
    | drawn :: rest => some (remaining ++ [drawn], rest)
    | [] => none

def Game.proveClaim (g : Game) (claimant : Nat) (idx : Nat) : Option Game :=
  match g.player? claimant with
  | some p =>
    match swapProvedCard p.influences idx g.deck with
    | some (influences, deck) =>
      some ({ g.setPlayer claimant { p with influences } with deck })
    | none => none
  | none => none

/--
Refund Assassinate's 3 coins. The live rules refund only when the Assassin
claim fails. Mutation checks flip `refundAssassinateOnFailedActionClaim`
or `refundAssassinateOnSuccessfulBlock` to show the accounting theorem break.
-/
def refundAssassinate (g : Game) (actor : Nat) (action : Action) : Game :=
  match action with
  | .assassinate _ =>
    if refundAssassinateOnFailedActionClaim then
      let refunded := g.addCoins actor assassinateCost
      { refunded with treasury := refunded.treasury - assassinateCost }
    else g
  | _ => g

def maybeRefundBlockedAssassinate (g : Game) (actor : Nat) (action : Action) : Game :=
  match action with
  | .assassinate _ =>
    if refundAssassinateOnSuccessfulBlock then
      let refunded := g.addCoins actor assassinateCost
      { refunded with treasury := refunded.treasury - assassinateCost }
    else g
  | _ => g

/-- Lose one influence and then end the turn. Used by Coup and Assassinate. -/
def loseInfluenceThenEnd (g : Game) (pid : Nat) : Game :=
  match g.livingWinner with
  | some w => { g with phase := .gameOver w }
  | none =>
    match g.player? pid with
    | none => g.endTurn
    | some p =>
      if p.influences.length == 0 then g.endTurn
      else if p.influences.length == 1 then
        let g1 := g.revealInfluence pid 0
        match g1.livingWinner with
        | some w => { g1 with phase := .gameOver w }
        | none => g1.endTurn
      else
        { g with phase := .awaitLoseInfluence g.actor pid .endTurn }

def resolveAction (g : Game) (actor : Nat) (action : Action) : Game :=
  match g.livingWinner with
  | some w => { g with phase := .gameOver w }
  | none =>
    match action with
    | .income | .foreignAid | .tax =>
      let (g1, taken) := g.takeTreasury (treasuryTake action)
      (g1.addCoins actor taken).endTurn
    | .coup t | .assassinate t =>
      match g.player? t with
      | some p =>
        if p.living then loseInfluenceThenEnd g t else g.endTurn
      | none => g.endTurn
    | .steal t =>
      match g.player? actor, g.player? t with
      | some _, some target =>
        if target.living then
          let amount := min 2 target.coins
          let g1 := g.setPlayer t { target with coins := target.coins - amount }
          match g1.player? actor with
          | some thief' => (g1.setPlayer actor { thief' with coins := thief'.coins + amount }).endTurn
          | none => g1.endTurn
        else g.endTurn
      | _, _ => g.endTurn
    | .exchange =>
      if g.deck.length < 2 then g.endTurn
      else
        let drawn := g.deck.take 2
        { g with deck := g.deck.drop 2, phase := .awaitExchange actor drawn }

def openBlockOrResolve (g : Game) (actor : Nat) (action : Action) : Game :=
  match g.livingWinner with
  | some w => { g with phase := .gameOver w }
  | none =>
    if !isBlockable action then resolveAction g actor action
    else
      let pending := g.eligibleBlockers actor action
      if pending.isEmpty then resolveAction g actor action
      else { g with phase := .awaitBlock actor action pending }

def openChallengeOrContinue (g : Game) (actor : Nat) (action : Action) : Game :=
  match claimedRoleForAction action with
  | none => openBlockOrResolve g actor action
  | some claimed =>
    let pending := g.otherLiving actor
    if pending.isEmpty then openBlockOrResolve g actor action
    else
      { g with phase := .awaitActionChallenge actor action claimed pending }

def cancelAction (g : Game) (actor : Nat) (action : Action) : Game :=
  (refundAssassinate g actor action).endTurn

def runContinuation (g : Game) (next : Continuation) : Game :=
  match g.livingWinner with
  | some w => { g with phase := .gameOver w }
  | none =>
    match next with
    | .endTurn => g.endTurn
    | .openBlockOrResolve action actor => openBlockOrResolve g actor action
    | .resolveAction action actor => resolveAction g actor action
    | .cancelAction action actor => cancelAction g actor action
    | .blockSucceeded => g.endTurn
    | .afterFailedBlockChallenge action actor => resolveAction g actor action

def loseInfluence (g : Game) (pid : Nat) (next : Continuation) : Game :=
  match g.livingWinner with
  | some w => { g with phase := .gameOver w }
  | none =>
    match g.player? pid with
    | none => runContinuation g next
    | some p =>
      if p.influences.length == 0 then runContinuation g next
      else if p.influences.length == 1 then
        let g1 := g.revealInfluence pid 0
        match g1.livingWinner with
        | some w => { g1 with phase := .gameOver w }
        | none => runContinuation g1 next
      else
        { g with phase := .awaitLoseInfluence g.actor pid next }

/-- End the turn after a standing block. Coins stay spent under the live rules. -/
def finishSuccessfulBlock (g : Game) (actor : Nat) (action : Action) : Game :=
  (maybeRefundBlockedAssassinate g actor action).endTurn

def targetError (g : Game) (actor target : Nat) : Option Err :=
  if target == actor then some .cannotTargetSelf
  else
    match g.player? target with
    | none => some .invalidTarget
    | some p => if p.living then none else some .invalidTarget

def isCoupAction : Action → Bool
  | .coup _ => true
  | _ => false

def applyActionPaid (g : Game) (pid : Nat) (p : Player) (action : Action) : Except Err Game :=
  if actionCost action > p.coins then .error .insufficientCoins
  else
    let gPaid := if actionCost action = 0 then g else g.payToTreasury pid (actionCost action)
    match action with
    | .coup _ => .ok (resolveAction gPaid pid action)
    | .income => .ok (resolveAction gPaid pid action)
    | .foreignAid => .ok (openBlockOrResolve gPaid pid action)
    | _ => .ok (openChallengeOrContinue gPaid pid action)

def applyAction (g : Game) (pid : Nat) (action : Action) : Except Err Game :=
  match g.phase with
  | .awaitAction actor =>
    if actor = pid then
      match g.player? pid with
      | none => .error .unknownPlayer
      | some p =>
        if mustCoupCoins ≤ p.coins ∧ isCoupAction action = false then .error .mustCoup
        else
          match actionTarget action with
          | some t =>
            match targetError g pid t with
            | some e => .error e
            | none => applyActionPaid g pid p action
          | none => applyActionPaid g pid p action
    else .error .notActor
  | .gameOver _ => .error .gameOver
  | _ => .error .wrongPhase

def applyPass (g : Game) (pid : Nat) : Except Err Game :=
  match g.phase with
  | .awaitActionChallenge actor action claimed pending =>
    if actor = pid then .error .cannotChallengeSelf
    else if pending.contains pid then
      let pending' := pending.filter (· != pid)
      if pending' = [] then .ok (openBlockOrResolve g actor action)
      else .ok { g with phase := .awaitActionChallenge actor action claimed pending' }
    else .error .alreadyResponded
  | .awaitBlock actor action pending =>
    if pending.contains pid then
      let pending' := pending.filter (· != pid)
      if pending' = [] then .ok (resolveAction g actor action)
      else .ok { g with phase := .awaitBlock actor action pending' }
    else .error .alreadyResponded
  | .awaitBlockChallenge actor action blocker claimed pending =>
    if blocker = pid then .error .cannotChallengeSelf
    else if pending.contains pid then
      let pending' := pending.filter (· != pid)
      if pending' = [] then .ok (finishSuccessfulBlock g actor action)
      else .ok { g with phase := .awaitBlockChallenge actor action blocker claimed pending' }
    else .error .alreadyResponded
  | .gameOver _ => .error .gameOver
  | _ => .error .wrongPhase

def applyChallenge (g : Game) (pid : Nat) : Except Err Game :=
  match g.phase with
  | .awaitActionChallenge actor action claimed pending =>
    if actor = pid then .error .cannotChallengeSelf
    else if pending.contains pid then
      .ok { g with
        phase := .awaitProve actor pid claimed .action action actor }
    else .error .alreadyResponded
  | .awaitBlockChallenge actor action blocker claimed pending =>
    if blocker = pid then .error .cannotChallengeSelf
    else if pending.contains pid then
      .ok { g with
        phase := .awaitProve blocker pid claimed .block action actor }
    else .error .alreadyResponded
  | .gameOver _ => .error .gameOver
  | _ => .error .wrongPhase

def applyBlock (g : Game) (pid : Nat) (role : Role) : Except Err Game :=
  match g.phase with
  | .awaitBlock actor action pending =>
    if pending.contains pid then
      if canBlockWith action role then
        let pending' := g.otherLiving pid
        if pending' = [] then .ok (finishSuccessfulBlock g actor action)
        else
          .ok { g with
            phase := .awaitBlockChallenge actor action pid role pending' }
      else .error .invalidBlockRole
    else .error .notEligibleToBlock
  | .gameOver _ => .error .gameOver
  | _ => .error .wrongPhase

def applyProve (g : Game) (pid : Nat) (idx : Nat) : Except Err Game :=
  match g.phase with
  | .awaitProve claimant challenger claimed source action actor =>
    if claimant = pid then
      match g.player? pid with
      | none => .error .unknownPlayer
      | some p =>
        match p.influences[idx]? with
        | none => .error .invalidInfluenceIndex
        | some card =>
          if card = claimed then
            match g.proveClaim pid idx with
            | none => .error .cannotProve
            | some proved =>
              let next : Continuation :=
                match source with
                | .action => .openBlockOrResolve action actor
                | .block => .blockSucceeded
              .ok (loseInfluence proved challenger next)
          else .error .cannotProve
    else .error .notActor
  | .gameOver _ => .error .gameOver
  | _ => .error .wrongPhase

def applyConcede (g : Game) (pid : Nat) : Except Err Game :=
  match g.phase with
  | .awaitProve claimant _ _ source action actor =>
    if claimant = pid then
      match source with
      | .action =>
        let refunded := refundAssassinate g actor action
        .ok (loseInfluence refunded claimant .endTurn)
      | .block =>
        .ok (loseInfluence g claimant (.afterFailedBlockChallenge action actor))
    else .error .notActor
  | .gameOver _ => .error .gameOver
  | _ => .error .wrongPhase

def applyReveal (g : Game) (pid : Nat) (idx : Nat) : Except Err Game :=
  match g.phase with
  | .awaitLoseInfluence _ loser next =>
    if loser = pid then
      match g.player? pid with
      | none => .error .unknownPlayer
      | some p =>
        match p.influences[idx]? with
        | none => .error .invalidInfluenceIndex
        | some _ =>
          .ok (runContinuation (g.revealInfluence pid idx) next)
    else .error .notActor
  | .gameOver _ => .error .gameOver
  | _ => .error .wrongPhase

def applyReturnCards (g : Game) (pid : Nat) (i j : Nat) : Except Err Game :=
  match g.phase with
  | .awaitExchange actor drawn =>
    if actor = pid then
      if i = j then .error .invalidReturnCards
      else
        match g.player? pid with
        | none => .error .unknownPlayer
        | some p =>
          let pool := p.influences ++ drawn
          match pool[i]?, pool[j]? with
          | some c1, some c2 =>
            let keep := (pool.zipIdx.filter (fun ik => ik.2 != i && ik.2 != j)).map (·.1)
            if keep.length = p.influences.length then
              let g1 := g.setPlayer pid { p with influences := keep }
              .ok ({ g1 with deck := g1.deck ++ [c1, c2], phase := .awaitAction pid }.endTurn)
            else .error .invalidReturnCards
          | _, _ => .error .invalidReturnCards
    else .error .notActor
  | .gameOver _ => .error .gameOver
  | _ => .error .wrongPhase

/-- One resolution step. -/
def step (g : Game) (pid : Nat) (cmd : Command) : Except Err Game :=
  match g.phase with
  | .gameOver _ => .error .gameOver
  | _ =>
    match g.player? pid with
    | none => .error .unknownPlayer
    | some p =>
      if p.living then
        match cmd.toAction with
        | some action => applyAction g pid action
        | none =>
          match cmd with
          | .challenge => applyChallenge g pid
          | .pass => applyPass g pid
          | .block role => applyBlock g pid role
          | .prove idx => applyProve g pid idx
          | .concede => applyConcede g pid
          | .reveal idx => applyReveal g pid idx
          | .returnCards i j => applyReturnCards g pid i j
          | _ => .error .wrongPhase
      else .error .eliminated

/-- `true` when `step` rejects the command. -/
def stepRejected (g : Game) (pid : Nat) (cmd : Command) : Bool :=
  match step g pid cmd with
  | .error _ => true
  | .ok _ => false

/-- Pass every pending responder in the current challenge or block window. -/
def passAllPending (g : Game) : Game :=
  match g.phase with
  | .awaitActionChallenge _ _ _ pending
  | .awaitBlock _ _ pending
  | .awaitBlockChallenge _ _ _ _ pending =>
    pending.foldl (fun acc pid =>
      match step acc pid .pass with
      | .ok g' => g'
      | .error _ => acc) g
  | _ => g

end CoupResolution
