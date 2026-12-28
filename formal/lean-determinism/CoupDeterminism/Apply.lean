import CoupDeterminism.Query
import CoupDeterminism.Rng

/-!
Pure reducer matching `packages/coup-engine/src/apply.ts`.
PRNG state is threaded explicitly. Rejections leave game and RNG unchanged.
-/

namespace Coup

def applyError (code : ErrorCode) : ApplyResult :=
  .err code

def applyOk (state : GameState) (rng : Rng) : ApplyResult :=
  .ok state rng

def takeTreasury (state : GameState) (amount : Nat) : GameState × Nat :=
  let taken := min amount state.treasury
  ({ state with treasury := state.treasury - taken }, taken)

def addCoins (state : GameState) (playerId : String) (amount : Nat) : GameState :=
  match getPlayer state playerId with
  | none => state
  | some player => replacePlayer state { player with coins := player.coins + amount }

def payToTreasury (state : GameState) (playerId : String) (amount : Nat) : GameState :=
  match getPlayer state playerId with
  | none => state
  | some player =>
    let paid := replacePlayer state { player with coins := player.coins - amount }
    { paid with treasury := paid.treasury + amount }

def livingWinner (state : GameState) : Option String :=
  match livingPlayers state with
  | [player] => some player.id
  | _ => none

def endTurn (state : GameState) : GameState :=
  match livingWinner state with
  | some winner => { state with phase := .gameOver winner }
  | none =>
    match state.phase with
    | .gameOver _ => state
    | _ =>
      match nextLivingActor state state.actor with
      | none => state
      | some actor =>
        { state with
          actor := actor
          turn := state.turn + 1
          phase := .awaitAction actor }

def eliminateIfDead (state : GameState) (playerId : String) : GameState :=
  match getPlayer state playerId with
  | none => state
  | some player =>
    if !player.influences.isEmpty then
      state
    else if player.coins = 0 then
      state
    else
      let cleared := replacePlayer state { player with coins := 0 }
      { cleared with treasury := cleared.treasury + player.coins }

def revealInfluence (state : GameState) (playerId : String) (influenceIndex : Nat) :
    Option GameState :=
  match getPlayer state playerId with
  | none => none
  | some player =>
    match player.influences[influenceIndex]? with
    | none => none
    | some card =>
      let influences := player.influences.eraseIdx influenceIndex
      let nextPlayer := { player with
        influences := influences
        revealed := player.revealed ++ [card] }
      some (eliminateIfDead (replacePlayer state nextPlayer) playerId)

def eligibleBlockers (state : GameState) (actor : String) (action : Action) : List String :=
  match action with
  | .foreignAid => otherLivingIds state actor
  | .steal target =>
    match getPlayer state target with
    | some targetPlayer => if isAlive targetPlayer then [target] else []
    | none => []
  | .assassinate target =>
    match getPlayer state target with
    | some targetPlayer => if isAlive targetPlayer then [target] else []
    | none => []
  | _ => []

def refundAssassinate (state : GameState) (actor : String) (action : Action) : GameState :=
  match action with
  | .assassinate _ =>
    { addCoins state actor assassinateCost with
      treasury := state.treasury - assassinateCost }
  | _ => state

/--
Fuel bounds the engine's continuation chain. A legal Coup transition never
approaches this limit: each recursive step either reveals influence or advances
a continuation, and a table has at most 12 live influence cards.
-/
def engineFuel : Nat := 256

def cancelAction (state : GameState) (actor : String) (action : Action) : GameState :=
  endTurn (refundAssassinate state actor action)

mutual
  def loseInfluenceF (fuel : Nat) (state : GameState) (playerId : String)
      (thenCont : Continuation) : GameState :=
    match fuel with
    | 0 => state
    | fuel + 1 =>
      match livingWinner state with
      | some winner => { state with phase := .gameOver winner }
      | none =>
        match getPlayer state playerId with
        | none => runContinuationF fuel state thenCont
        | some player =>
          if player.influences.isEmpty then
            runContinuationF fuel state thenCont
          else if player.influences.length = 1 then
            match revealInfluence state playerId 0 with
            | none => state
            | some next =>
              match livingWinner next with
              | some winner => { next with phase := .gameOver winner }
              | none => runContinuationF fuel next thenCont
          else
            { state with
              phase := .awaitLoseInfluence state.actor playerId thenCont }
    termination_by fuel

  def runContinuationF (fuel : Nat) (state : GameState) (thenCont : Continuation) :
      GameState :=
    match fuel with
    | 0 => state
    | fuel + 1 =>
      match livingWinner state with
      | some winner => { state with phase := .gameOver winner }
      | none =>
        match thenCont with
        | .endTurn => endTurn state
        | .openBlockOrResolve action actor => openBlockOrResolveF fuel state actor action
        | .resolveAction action actor => resolveActionF fuel state actor action
        | .cancelAction action actor => cancelAction state actor action
        | .blockSucceeded => endTurn state
        | .afterFailedBlockChallenge action actor => resolveActionF fuel state actor action
    termination_by fuel

  def resolveActionF (fuel : Nat) (state : GameState) (actor : String) (action : Action) :
      GameState :=
    match fuel with
    | 0 => state
    | fuel + 1 =>
      match livingWinner state with
      | some winner => { state with phase := .gameOver winner }
      | none =>
        match action with
        | .income =>
          let (st, taken) := takeTreasury state 1
          endTurn (addCoins st actor taken)
        | .foreignAid =>
          let (st, taken) := takeTreasury state 2
          endTurn (addCoins st actor taken)
        | .tax =>
          let (st, taken) := takeTreasury state 3
          endTurn (addCoins st actor taken)
        | .coup target =>
          match getPlayer state target with
          | some t =>
            if isAlive t then loseInfluenceF fuel state target .endTurn else endTurn state
          | none => endTurn state
        | .assassinate target =>
          match getPlayer state target with
          | some t =>
            if isAlive t then loseInfluenceF fuel state target .endTurn else endTurn state
          | none => endTurn state
        | .steal target =>
          match getPlayer state actor, getPlayer state target with
          | some thief, some tgt =>
            if !isAlive tgt then
              endTurn state
            else
              let amount := min 2 tgt.coins
              let afterTarget := replacePlayer state { tgt with coins := tgt.coins - amount }
              endTurn (replacePlayer afterTarget { thief with coins := thief.coins + amount })
          | _, _ => endTurn state
        | .exchange =>
          if state.deck.length < 2 then
            endTurn state
          else
            match drawCards state.deck 2 with
            | none => endTurn state
            | some (drawn, deck) =>
              { state with deck := deck, phase := .awaitExchange actor drawn }
    termination_by fuel

  def openBlockOrResolveF (fuel : Nat) (state : GameState) (actor : String)
      (action : Action) : GameState :=
    match fuel with
    | 0 => state
    | fuel + 1 =>
      match livingWinner state with
      | some winner => { state with phase := .gameOver winner }
      | none =>
        if !isBlockable action.kind then
          resolveActionF fuel state actor action
        else
          let pending := eligibleBlockers state actor action
          if pending.isEmpty then
            resolveActionF fuel state actor action
          else
            { state with phase := .awaitBlock actor action pending }
termination_by fuel
end

def loseInfluence (state : GameState) (playerId : String) (thenCont : Continuation) :
    GameState :=
  loseInfluenceF engineFuel state playerId thenCont

def runContinuation (state : GameState) (thenCont : Continuation) : GameState :=
  runContinuationF engineFuel state thenCont

def resolveAction (state : GameState) (actor : String) (action : Action) : GameState :=
  resolveActionF engineFuel state actor action

def openBlockOrResolve (state : GameState) (actor : String) (action : Action) : GameState :=
  openBlockOrResolveF engineFuel state actor action

def openChallengeOrContinue (state : GameState) (actor : String) (action : Action) :
    GameState :=
  match claimedRoleForAction action with
  | none => openBlockOrResolve state actor action
  | some claimedRole =>
    let pending := otherLivingIds state actor
    if pending.isEmpty then
      openBlockOrResolve state actor action
    else
      { state with
        phase := .awaitActionChallenge actor action claimedRole pending }

def proveClaim (state : GameState) (claimant : String) (influenceIndex : Nat) (rng : Rng) :
    Option (GameState × Rng) :=
  match getPlayer state claimant with
  | none => none
  | some player =>
    match player.influences[influenceIndex]? with
    | none => none
    | some card =>
      let influences := player.influences.eraseIdx influenceIndex
      let (returned, rng') := shuffleCards (state.deck ++ [card]) rng
      match drawCards returned 1 with
      | none => none
      | some (drawn, deck) =>
        some ({ replacePlayer state { player with influences := influences ++ drawn } with
                deck := deck }, rng')

def requireLivingActor (state : GameState) (playerId : String) : Option ErrorCode :=
  match getPlayer state playerId with
  | none => some .unknownPlayer
  | some player => if isAlive player then none else some .eliminated

def targetError (state : GameState) (actor target : String) : Option ErrorCode :=
  if target = actor then
    some .cannotTargetSelf
  else
    match getPlayer state target with
    | none => some .invalidTarget
    | some player => if isAlive player then none else some .invalidTarget

def applyAction (state : GameState) (playerId : String) (command : Action) (rng : Rng) :
    ApplyResult :=
  match state.phase with
  | .awaitAction actor =>
    if actor != playerId then
      applyError .notActor
    else
      match getPlayer state playerId with
      | none => applyError .unknownPlayer
      | some actorPlayer =>
        if actorPlayer.coins ≥ mustCoupCoins ∧ command.kind != "coup" then
          applyError .mustCoup
        else
          let targetCheck : Option ErrorCode :=
            match command with
            | .coup target => targetError state playerId target
            | .assassinate target => targetError state playerId target
            | .steal target => targetError state playerId target
            | _ => none
          match targetCheck with
          | some code => applyError code
          | none =>
            if command.kind = "coup" ∧ actorPlayer.coins < coupCost then
              applyError .insufficientCoins
            else if command.kind = "assassinate" ∧ actorPlayer.coins < assassinateCost then
              applyError .insufficientCoins
            else
              match command with
              | .coup _ =>
                let next := payToTreasury state playerId coupCost
                applyOk (resolveAction next playerId command) rng
              | .assassinate _ =>
                let next := payToTreasury state playerId assassinateCost
                applyOk (openChallengeOrContinue next playerId command) rng
              | .income =>
                applyOk (resolveAction state playerId command) rng
              | .foreignAid =>
                applyOk (openBlockOrResolve state playerId command) rng
              | _ =>
                applyOk (openChallengeOrContinue state playerId command) rng
  | _ => applyError .wrongPhase

def removePending (pending : List String) (playerId : String) : List String :=
  pending.filter (· != playerId)

def applyPass (state : GameState) (playerId : String) (rng : Rng) : ApplyResult :=
  match state.phase with
  | .awaitActionChallenge actor action claimedRole pending =>
    if actor = playerId then
      applyError .cannotChallengeSelf
    else if !(pending.contains playerId) then
      applyError .alreadyResponded
    else
      let pending' := removePending pending playerId
      if !pending'.isEmpty then
        applyOk { state with
          phase := .awaitActionChallenge actor action claimedRole pending' } rng
      else
        applyOk (openBlockOrResolve state actor action) rng
  | .awaitBlock actor action pending =>
    if !(pending.contains playerId) then
      applyError .alreadyResponded
    else
      let pending' := removePending pending playerId
      if !pending'.isEmpty then
        applyOk { state with phase := .awaitBlock actor action pending' } rng
      else
        applyOk (resolveAction state actor action) rng
  | .awaitBlockChallenge actor action blocker claimedRole pending =>
    if blocker = playerId then
      applyError .cannotChallengeSelf
    else if !(pending.contains playerId) then
      applyError .alreadyResponded
    else
      let pending' := removePending pending playerId
      if !pending'.isEmpty then
        applyOk { state with
          phase := .awaitBlockChallenge actor action blocker claimedRole pending' } rng
      else
        applyOk (endTurn state) rng
  | _ => applyError .wrongPhase

def applyChallenge (state : GameState) (playerId : String) (rng : Rng) : ApplyResult :=
  match state.phase with
  | .awaitActionChallenge actor action claimedRole pending =>
    if actor = playerId then
      applyError .cannotChallengeSelf
    else if !(pending.contains playerId) then
      applyError .alreadyResponded
    else
      applyOk { state with
        phase := .awaitProve actor playerId claimedRole .action action actor } rng
  | .awaitBlockChallenge actor action blocker claimedRole pending =>
    if blocker = playerId then
      applyError .cannotChallengeSelf
    else if !(pending.contains playerId) then
      applyError .alreadyResponded
    else
      applyOk { state with
        phase := .awaitProve blocker playerId claimedRole .block action actor } rng
  | _ => applyError .wrongPhase

def applyBlock (state : GameState) (playerId : String) (role : Role) (rng : Rng) :
    ApplyResult :=
  match state.phase with
  | .awaitBlock actor action pending =>
    if !(pending.contains playerId) then
      applyError .notEligibleToBlock
    else if !(legalBlockRoles action.kind).contains role then
      applyError .invalidBlockRole
    else
      let pending' := otherLivingIds state playerId
      if pending'.isEmpty then
        applyOk (endTurn state) rng
      else
        applyOk { state with
          phase := .awaitBlockChallenge actor action playerId role pending' } rng
  | _ => applyError .wrongPhase

def applyProve (state : GameState) (playerId : String) (influenceIndex : Nat) (rng : Rng) :
    ApplyResult :=
  match state.phase with
  | .awaitProve claimant challenger claimedRole source action actor =>
    if claimant != playerId then
      applyError .notActor
    else
      match getPlayer state playerId with
      | none => applyError .unknownPlayer
      | some player =>
        match player.influences[influenceIndex]? with
        | none => applyError .invalidInfluenceIndex
        | some card =>
          if card.role != claimedRole then
            applyError .cannotProve
          else
            match proveClaim state playerId influenceIndex rng with
            | none => applyError .invalidInfluenceIndex
            | some (proved, rng') =>
              let thenCont : Continuation :=
                match source with
                | .action => .openBlockOrResolve action actor
                | .block => .blockSucceeded
              applyOk (loseInfluence proved challenger thenCont) rng'
  | _ => applyError .wrongPhase

def applyConcede (state : GameState) (playerId : String) (rng : Rng) : ApplyResult :=
  match state.phase with
  | .awaitProve claimant _challenger _claimedRole source action actor =>
    if claimant != playerId then
      applyError .notActor
    else
      match source with
      | .action =>
        let refunded := refundAssassinate state actor action
        applyOk (loseInfluence refunded claimant .endTurn) rng
      | .block =>
        applyOk (loseInfluence state claimant
          (.afterFailedBlockChallenge action actor)) rng
  | _ => applyError .wrongPhase

def applyReveal (state : GameState) (playerId : String) (influenceIndex : Nat) (rng : Rng) :
    ApplyResult :=
  match state.phase with
  | .awaitLoseInfluence _ player thenCont =>
    if player != playerId then
      applyError .notActor
    else
      match getPlayer state playerId with
      | none => applyError .unknownPlayer
      | some p =>
        match p.influences[influenceIndex]? with
        | none => applyError .invalidInfluenceIndex
        | some _ =>
          match revealInfluence state playerId influenceIndex with
          | none => applyError .invalidInfluenceIndex
          | some next => applyOk (runContinuation next thenCont) rng
  | _ => applyError .wrongPhase

def applyReturnCards (state : GameState) (playerId : String)
    (cardId0 cardId1 : String) (rng : Rng) : ApplyResult :=
  match state.phase with
  | .awaitExchange actor drawn =>
    if actor != playerId then
      applyError .notActor
    else if cardId0 = cardId1 then
      applyError .invalidReturnCards
    else
      match getPlayer state playerId with
      | none => applyError .unknownPlayer
      | some player =>
        let pool := player.influences ++ drawn
        match pool.find? (·.id == cardId0), pool.find? (·.id == cardId1) with
        | some first, some second =>
          let keep := pool.filter fun card => card.id != cardId0 && card.id != cardId1
          if keep.length != player.influences.length then
            applyError .invalidReturnCards
          else
            let (deck, rng') := shuffleCards (state.deck ++ [first, second]) rng
            let next := replacePlayer
              { state with deck := deck, phase := .awaitAction playerId }
              { player with influences := keep }
            applyOk (endTurn next) rng'
        | _, _ => applyError .invalidReturnCards
  | _ => applyError .wrongPhase

def commandAsAction : Command → Option Action
  | .income => some .income
  | .foreignAid => some .foreignAid
  | .coup target => some (.coup target)
  | .tax => some .tax
  | .assassinate target => some (.assassinate target)
  | .steal target => some (.steal target)
  | .exchange => some .exchange
  | _ => none

/-- Engine entry point corresponding to TypeScript `apply`. -/
def apply (state : GameState) (playerId : String) (command : Command) (rng : Rng) :
    ApplyResult :=
  match state.phase with
  | .gameOver _ => applyError .gameOver
  | _ =>
    match requireLivingActor state playerId with
    | some code => applyError code
    | none =>
      match commandAsAction command with
      | some action => applyAction state playerId action rng
      | none =>
        match command with
        | .pass => applyPass state playerId rng
        | .challenge => applyChallenge state playerId rng
        | .block role => applyBlock state playerId role rng
        | .prove idx => applyProve state playerId idx rng
        | .concede => applyConcede state playerId rng
        | .reveal idx => applyReveal state playerId idx rng
        | .returnCards a b => applyReturnCards state playerId a b rng
        | _ => applyError .wrongPhase

end Coup
