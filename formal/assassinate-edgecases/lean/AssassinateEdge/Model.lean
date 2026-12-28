/-
  Assassinate / Contessa resolution model transcribed from
  packages/coup-engine/src/apply.ts.

  Players: A assassin actor, T target, C third party.
  Influence counts are 0, 1, or 2. A 1-influence loss auto-reveals.
  A 0-influence player is never prompted.
-/

namespace AssassinateEdge

inductive Player where
  | A | T | C
  deriving DecidableEq, Repr, BEq

inductive Phase where
  | awaitActionChallenge
  | awaitProve
  | awaitBlock
  | awaitBlockChallenge
  | awaitLoseInfluence
  | done
  deriving DecidableEq, Repr, BEq

inductive ClaimSource where
  | action | block
  deriving DecidableEq, Repr, BEq

inductive Then where
  | endTurn
  | openBlock
  | resolveHit
  | blockOk
  | afterFailedBlock
  deriving DecidableEq, Repr, BEq

inductive Cmd where
  | pass (p : Player)
  | challenge (p : Player)
  | block
  | prove
  | concede
  | reveal (p : Player)
  deriving DecidableEq, Repr, BEq

structure Inf where
  a : Nat
  t : Nat
  c : Nat
  deriving DecidableEq, Repr, BEq

structure Coins where
  a : Nat
  t : Nat
  c : Nat
  deriving DecidableEq, Repr, BEq

structure State where
  inf : Inf
  coins : Coins
  treasury : Nat
  hasAssassin : Bool
  hasContessa : Bool
  phase : Phase
  pending : List Player
  claimant : Player
  challenger : Player
  claimSource : ClaimSource
  losePlayer : Player
  loseThen : Then
  feeHeld : Bool
  refunded : Bool
  assassinClaimFailed : Bool
  contessaStood : Bool
  hitApplied : Bool
  deriving DecidableEq, Repr, BEq

def bank : Nat := 50
def startACoins : Nat := 5
def paidACoins : Nat := 2
def fee : Nat := 3

def infOf (s : State) : Player → Nat
  | .A => s.inf.a
  | .T => s.inf.t
  | .C => s.inf.c

def coinsOf (s : State) : Player → Nat
  | .A => s.coins.a
  | .T => s.coins.t
  | .C => s.coins.c

def setInf (s : State) (p : Player) (n : Nat) : State :=
  match p with
  | .A => { s with inf := { s.inf with a := n } }
  | .T => { s with inf := { s.inf with t := n } }
  | .C => { s with inf := { s.inf with c := n } }

def setCoins (s : State) (p : Player) (n : Nat) : State :=
  match p with
  | .A => { s with coins := { s.coins with a := n } }
  | .T => { s with coins := { s.coins with t := n } }
  | .C => { s with coins := { s.coins with c := n } }

def living (s : State) (p : Player) : Bool :=
  infOf s p > 0

def returnDeadCoins (s : State) : State :=
  let s1 :=
    if s.inf.a = 0 && s.coins.a > 0 then
      { s with treasury := s.treasury + s.coins.a, coins := { s.coins with a := 0 } }
    else s
  let s2 :=
    if s1.inf.t = 0 && s1.coins.t > 0 then
      { s1 with treasury := s1.treasury + s1.coins.t, coins := { s1.coins with t := 0 } }
    else s1
  if s2.inf.c = 0 && s2.coins.c > 0 then
    { s2 with treasury := s2.treasury + s2.coins.c, coins := { s2.coins with c := 0 } }
  else s2

def applyReveal (s : State) (p : Player) : State :=
  let n := infOf s p
  let revealed := if n = 0 then s else setInf s p (n - 1)
  returnDeadCoins revealed

def refundFee (s : State) : State :=
  if s.feeHeld then
    { s with
      coins := { s.coins with a := s.coins.a + fee }
      treasury := s.treasury - fee
      feeHeld := false
      refunded := true }
  else s

def endTurn (s : State) : State :=
  { s with phase := .done, pending := [] }

def resolveHit (s : State) : State :=
  if s.inf.t = 0 then endTurn s
  else { s with
    phase := .awaitLoseInfluence
    losePlayer := .T
    loseThen := .endTurn
    pending := []
    hitApplied := true }

def openBlockOrResolve (s : State) : State :=
  if s.inf.t = 0 then endTurn s
  else { s with phase := .awaitBlock, pending := [.T] }

def applyThen (s : State) : Then → State
  | .endTurn => endTurn s
  | .openBlock => openBlockOrResolve s
  | .resolveHit => resolveHit s
  | .blockOk => endTurn { s with contessaStood := true }
  | .afterFailedBlock => resolveHit s

def loseInfluence (s : State) (p : Player) (k : Then) : State :=
  let n := infOf s p
  if n = 0 then applyThen s k
  else if n = 1 then applyThen (applyReveal s p) k
  else { s with phase := .awaitLoseInfluence, losePlayer := p, loseThen := k, pending := [] }

def stabilize (s : State) : Nat → State
  | 0 => s
  | fuel + 1 =>
    match s.phase with
    | .awaitLoseInfluence =>
      let n := infOf s s.losePlayer
      if n = 0 then stabilize (applyThen s s.loseThen) fuel
      else if n = 1 then stabilize (loseInfluence s s.losePlayer s.loseThen) fuel
      else s
    | .awaitBlock =>
      if s.inf.t = 0 then stabilize (endTurn s) fuel else s
    | _ => s

def stable (s : State) : State :=
  stabilize s 8

def othersLivingExceptT (s : State) : List Player :=
  (if living s .A then [.A] else []) ++ (if living s .C then [.C] else [])

def removePending (pending : List Player) (p : Player) : List Player :=
  pending.filter (fun q => q ≠ p)

def memPending (pending : List Player) (p : Player) : Bool :=
  pending.any (fun q => q = p)

def baseState (tInf cInf : Nat) (aHas tHas : Bool) : State :=
  { inf := { a := 2, t := tInf, c := cInf }
    coins := { a := paidACoins, t := 2, c := 2 }
    treasury := 44
    hasAssassin := aHas
    hasContessa := tHas
    phase := .awaitActionChallenge
    pending := [.T, .C]
    claimant := .A
    challenger := .T
    claimSource := .action
    losePlayer := .A
    loseThen := .endTurn
    feeHeld := true
    refunded := false
    assassinClaimFailed := false
    contessaStood := false
    hitApplied := false }

def doPass (s : State) (p : Player) : Option State :=
  if !(s.phase = .awaitActionChallenge || s.phase = .awaitBlock || s.phase = .awaitBlockChallenge) then
    none
  else if !memPending s.pending p then none
  else
    let pending1 := removePending s.pending p
    if pending1 ≠ [] then
      some (stable { s with pending := pending1 })
    else if s.phase = .awaitActionChallenge then
      some (stable (openBlockOrResolve { s with pending := [] }))
    else if s.phase = .awaitBlock then
      some (stable (resolveHit { s with pending := [] }))
    else
      some (stable (endTurn { s with pending := [], contessaStood := true }))

def doChallenge (s : State) (p : Player) : Option State :=
  if !(s.phase = .awaitActionChallenge || s.phase = .awaitBlockChallenge) then none
  else if !memPending s.pending p then none
  else
    let source := if s.phase = .awaitActionChallenge then ClaimSource.action else ClaimSource.block
    let claimant := if s.phase = .awaitActionChallenge then Player.A else Player.T
    some (stable { s with
      phase := .awaitProve
      challenger := p
      claimant := claimant
      claimSource := source
      pending := [] })

def doBlock (s : State) : Option State :=
  if s.phase ≠ .awaitBlock then none
  else if !memPending s.pending .T then none
  else
    let others := othersLivingExceptT s
    if others = [] then
      some (stable (endTurn { s with contessaStood := true, pending := [] }))
    else
      some (stable { s with
        phase := .awaitBlockChallenge
        pending := others
        claimant := .T
        claimSource := .block })

def doProve (s : State) : Option State :=
  if s.phase ≠ .awaitProve then none
  else
    let holds :=
      match s.claimSource with
      | .action => s.hasAssassin
      | .block => s.hasContessa
    if !holds then none
    else
      let k := match s.claimSource with | .action => Then.openBlock | .block => Then.blockOk
      let stood := match s.claimSource with
        | .block => { s with contessaStood := true }
        | .action => s
      some (stable (loseInfluence stood s.challenger k))

def doConcede (s : State) : Option State :=
  if s.phase ≠ .awaitProve then none
  else
    match s.claimSource with
    | .action =>
      let failed := { refundFee s with assassinClaimFailed := true }
      some (stable (loseInfluence failed failed.claimant .endTurn))
    | .block =>
      some (stable (loseInfluence s s.claimant .afterFailedBlock))

def doReveal (s : State) (p : Player) : Option State :=
  if s.phase ≠ .awaitLoseInfluence then none
  else if p ≠ s.losePlayer then none
  else if infOf s p ≠ 2 then none
  else some (stable (applyThen (applyReveal s p) s.loseThen))

def step (s : State) (cmd : Cmd) : Option State :=
  match cmd with
  | .pass p => doPass s p
  | .challenge p => doChallenge s p
  | .block => doBlock s
  | .prove => doProve s
  | .concede => doConcede s
  | .reveal p => doReveal s p

def run (s : State) : List Cmd → Option State
  | [] => some s
  | cmd :: rest =>
    match step s cmd with
    | none => none
    | some s' => run s' rest

def coinSum (s : State) : Nat :=
  s.coins.a + s.coins.t + s.coins.c + s.treasury

def typeOk (s : State) : Bool :=
  s.inf.a ≤ 2 && s.inf.t ≤ 2 && s.inf.c ≤ 2 &&
  s.coins.a ≤ bank && s.coins.t ≤ bank && s.coins.c ≤ bank &&
  s.treasury ≤ bank

def noDeadLosePrompt (s : State) : Bool :=
  match s.phase with
  | .awaitLoseInfluence => infOf s s.losePlayer > 0
  | _ => true

def noDeadPending (s : State) : Bool :=
  s.pending.all (fun p => living s p)

def deadHaveNoCoins (s : State) : Bool :=
  (s.inf.a > 0 || s.coins.a = 0) &&
  (s.inf.t > 0 || s.coins.t = 0) &&
  (s.inf.c > 0 || s.coins.c = 0)

def feeAccounting (s : State) : Bool :=
  (!s.refunded || !s.feeHeld) &&
  (!s.assassinClaimFailed || s.refunded) &&
  (!s.contessaStood || !s.refunded) &&
  (s.phase ≠ .done || !s.assassinClaimFailed || s.inf.a = 0 || s.coins.a = startACoins) &&
  (s.phase ≠ .done || s.assassinClaimFailed || s.inf.a = 0 || s.coins.a = paidACoins) &&
  (s.phase ≠ .done || !s.contessaStood || s.coins.a = paidACoins)

def safety (s : State) : Bool :=
  typeOk s &&
  coinSum s = bank &&
  noDeadLosePrompt s &&
  noDeadPending s &&
  deadHaveNoCoins s &&
  feeAccounting s

def safetyWalk (s : State) : List Cmd → Bool
  | [] => safety s
  | cmd :: rest =>
    safety s &&
      match step s cmd with
      | none => false
      | some s' => safetyWalk s' rest

end AssassinateEdge
