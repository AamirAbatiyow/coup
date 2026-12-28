/-
  Legal state transitions matching `packages/coup-engine/src/apply.ts`.

  Engine `apply` may compose several atomic updates (for example Coup pays,
  then the target loses influence). Reachability is the reflexive-transitive
  closure of these atomic steps, so every intermediate engine state is covered
  across any number of turns.
-/

import CoupConservation.Setup

namespace Coup

def playerAt (s : GameState) (i : Nat) : Option Player :=
  s.players[i]?

def livingSeats (s : GameState) : List Nat :=
  (List.range s.players.length).filter fun i =>
    match s.players[i]? with
    | some p => isAlive p
    | none => false

def nextLivingActor (s : GameState) : Nat :=
  let n := s.players.length
  let rec search (fuel step : Nat) : Nat :=
    match fuel with
    | 0 => s.actor
    | fuel + 1 =>
      if n = 0 then s.actor
      else
        let i := (s.actor + step) % n
        match s.players[i]? with
        | some p => if isAlive p then i else search fuel (step + 1)
        | none => search fuel (step + 1)
  search n 1

/-- Advance the turn or end the game. Cards, coins, and the deck are unchanged.
    Callers must already have cleared any Exchange draws. -/
def endTurn (s : GameState) : GameState :=
  if (livingSeats s).length = 1 then
    match (livingSeats s).head? with
    | some w => { s with phase := .gameOver w }
    | none => s
  else
    { s with
      actor := nextLivingActor s
      turn := s.turn + 1
      phase := .awaitAction (nextLivingActor s) }

def applyTake (s : GameState) (actor : Nat) (p : Player) (want : Int) : GameState :=
  let taken := min want s.treasury
  { s with
    players := s.players.set actor { p with coins := p.coins + taken }
    treasury := s.treasury - taken }

def applyPay (s : GameState) (actor : Nat) (p : Player) (cost : Int) : GameState :=
  { s with
    players := s.players.set actor { p with coins := p.coins - cost }
    treasury := s.treasury + cost }

def applySteal (s : GameState) (thiefIdx targetIdx : Nat) (thief target : Player) : GameState :=
  let amount := min 2 target.coins
  let afterTarget :=
    { s with players := s.players.set targetIdx { target with coins := target.coins - amount } }
  { afterTarget with
    players := afterTarget.players.set thiefIdx { thief with coins := thief.coins + amount } }

def revealPlayer (p : Player) (idx : Nat) (card : Card) : Player :=
  if (p.influences.eraseIdx idx).length = 0 then
    { p with
      influences := p.influences.eraseIdx idx
      revealed := p.revealed ++ [card]
      coins := 0 }
  else
    { p with
      influences := p.influences.eraseIdx idx
      revealed := p.revealed ++ [card] }

def coinsReturnedOnReveal (p : Player) (idx : Nat) : Int :=
  if (p.influences.eraseIdx idx).length = 0 then p.coins else 0

def applyReveal (s : GameState) (pid idx : Nat) (p : Player) (card : Card) : GameState :=
  { s with
    players := s.players.set pid (revealPlayer p idx card)
    treasury := s.treasury + coinsReturnedOnReveal p idx }

def applyProveReplace
    (s : GameState) (claimant idx : Nat) (p : Player) (drawn : Card) (rest : List Card) :
    GameState :=
  { s with
    players := s.players.set claimant
      { p with influences := p.influences.eraseIdx idx ++ [drawn] }
    deck := rest }

def applyExchangeDraw (s : GameState) (actor : Nat) : GameState :=
  { s with
    deck := s.deck.drop 2
    phase := .awaitExchange actor (s.deck.take 2) }

def applyExchangeReturn
    (s : GameState) (actor : Nat) (p : Player) (keep : List Card) (shuffled : List Card) :
    GameState :=
  { s with
    players := s.players.set actor { p with influences := keep }
    deck := shuffled
    phase := .awaitAction actor }

def applyRefund (s : GameState) (actor : Nat) (p : Player) : GameState :=
  { s with
    players := s.players.set actor { p with coins := p.coins + assassinateCost }
    treasury := s.treasury - assassinateCost }

/-- Atomic legal steps of the Coup engine. -/
inductive Step : GameState → GameState → Prop where
  | phaseOnly {s t : GameState}
      (hplayers : t.players = s.players)
      (hdeck : t.deck = s.deck)
      (htreasury : t.treasury = s.treasury)
      (hpending : pendingCards t.phase = pendingCards s.phase) :
      Step s t
  | endTurnStep {s : GameState}
      (hpending : pendingCards s.phase = []) :
      Step s (endTurn s)
  | income {s : GameState} {actor : Nat} {p : Player}
      (hphase : s.phase = .awaitAction actor)
      (hp : s.players[actor]? = some p)
      (halive : 0 < p.influences.length)
      (hmust : p.coins < mustCoupCoins) :
      Step s (endTurn (applyTake s actor p 1))
  | foreignAidResolve {s : GameState} {actor : Nat} {p : Player}
      (hp : s.players[actor]? = some p)
      (halive : 0 < p.influences.length)
      (hpending : pendingCards s.phase = []) :
      Step s (endTurn (applyTake s actor p 2))
  | taxResolve {s : GameState} {actor : Nat} {p : Player}
      (hp : s.players[actor]? = some p)
      (halive : 0 < p.influences.length)
      (hpending : pendingCards s.phase = []) :
      Step s (endTurn (applyTake s actor p 3))
  | coupPay {s : GameState} {actor : Nat} {p : Player}
      (hphase : s.phase = .awaitAction actor)
      (hp : s.players[actor]? = some p)
      (halive : 0 < p.influences.length)
      (hcost : coupCost ≤ p.coins) :
      Step s (applyPay s actor p coupCost)
  | assassinatePay {s : GameState} {actor : Nat} {p : Player}
      (hphase : s.phase = .awaitAction actor)
      (hp : s.players[actor]? = some p)
      (halive : 0 < p.influences.length)
      (hmust : p.coins < mustCoupCoins)
      (hcost : assassinateCost ≤ p.coins) :
      Step s (applyPay s actor p assassinateCost)
  | stealResolve {s : GameState} {thiefIdx targetIdx : Nat} {thief target : Player}
      (hthief : s.players[thiefIdx]? = some thief)
      (htarget : s.players[targetIdx]? = some target)
      (hne : thiefIdx ≠ targetIdx)
      (hpending : pendingCards s.phase = []) :
      Step s (endTurn (applySteal s thiefIdx targetIdx thief target))
  | refund {s : GameState} {actor : Nat} {p : Player}
      (hp : s.players[actor]? = some p)
      (htreasury : assassinateCost ≤ s.treasury) :
      Step s (applyRefund s actor p)
  | reveal {s : GameState} {pid idx : Nat} {p : Player} {card : Card}
      (hp : s.players[pid]? = some p)
      (hcard : p.influences[idx]? = some card)
      (hpending : pendingCards s.phase = []) :
      Step s (applyReveal s pid idx p card)
  | proveReplace {s : GameState} {claimant idx : Nat} {p : Player} {card drawn : Card}
      {rest shuffled : List Card}
      (hp : s.players[claimant]? = some p)
      (hcard : p.influences[idx]? = some card)
      (hshuf : shuffled.Perm (s.deck ++ [card]))
      (hdrawn : shuffled = drawn :: rest)
      (hpending : pendingCards s.phase = []) :
      Step s (applyProveReplace s claimant idx p drawn rest)
  | exchangeDraw {s : GameState} {actor : Nat} {p : Player}
      (hp : s.players[actor]? = some p)
      (halive : 0 < p.influences.length)
      (hdeck : 2 ≤ s.deck.length)
      (hpending : pendingCards s.phase = []) :
      Step s (applyExchangeDraw s actor)
  | exchangeReturn {s : GameState} {actor : Nat} {p : Player} {drawn keep : List Card}
      {c1 c2 : Card} {shuffled : List Card}
      (hphase : s.phase = .awaitExchange actor drawn)
      (hp : s.players[actor]? = some p)
      (hpool : (keep ++ [c1, c2]).Perm (p.influences ++ drawn))
      (hkeep : keep.length = p.influences.length)
      (hshuf : shuffled.Perm (s.deck ++ [c1, c2])) :
      Step s (endTurn (applyExchangeReturn s actor p keep shuffled))

inductive Reachable : GameState → Prop where
  | init {s : GameState} : Initial s → Reachable s
  | step {s t : GameState} : Reachable s → Step s t → Reachable t

theorem endTurn_players (s : GameState) : (endTurn s).players = s.players := by
  unfold endTurn
  split
  · split <;> rfl
  · rfl

theorem endTurn_deck (s : GameState) : (endTurn s).deck = s.deck := by
  unfold endTurn
  split
  · split <;> rfl
  · rfl

theorem endTurn_treasury (s : GameState) : (endTurn s).treasury = s.treasury := by
  unfold endTurn
  split
  · split <;> rfl
  · rfl

theorem endTurn_pending (s : GameState) (h : pendingCards s.phase = []) :
    pendingCards (endTurn s).phase = [] := by
  unfold endTurn
  split
  · split
    · simp [pendingCards]
    · simpa using h
  · simp [pendingCards]

theorem endTurn_allCards (s : GameState) (h : pendingCards s.phase = []) :
    allCards (endTurn s) = allCards s := by
  simp [allCards, handCards, revealedCards, endTurn_players, endTurn_deck,
    endTurn_pending s h, h]

theorem endTurn_live (s : GameState) :
    liveInfluenceCount (endTurn s) = liveInfluenceCount s := by
  simp [liveInfluenceCount, endTurn_players]

theorem endTurn_coins (s : GameState) (h : coinsNonneg s) : coinsNonneg (endTurn s) := by
  simpa [coinsNonneg, playerCoinsNonneg, endTurn_players, endTurn_treasury] using h

theorem get_of_getElem? {s : GameState} {i : Nat} {p : Player}
    (h : s.players[i]? = some p) : ∃ hi : i < s.players.length, s.players[i] = p :=
  List.getElem?_eq_some_iff.mp h

end Coup
