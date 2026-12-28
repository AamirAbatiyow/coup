import AssassinateEdge.Model

namespace AssassinateEdge

/- Edge-case scripts matching the real engine traces. -/

def ec1 : List Cmd :=
  [.challenge .T, .prove, .reveal .T, .pass .T]

def ec2 : List Cmd :=
  [.challenge .T, .prove]

def ec3 : List Cmd :=
  [.challenge .C, .prove, .reveal .C, .block, .pass .A, .pass .C]

def ec4a : List Cmd :=
  [.pass .T, .pass .C, .block, .challenge .A, .concede, .reveal .T]

def ec4b : List Cmd :=
  [.pass .T, .pass .C, .block, .challenge .A, .concede]

def ec5a : List Cmd :=
  [.pass .T, .pass .C, .block, .pass .A, .pass .C]

def ec5b : List Cmd :=
  [.pass .T, .pass .C, .block, .challenge .A, .prove, .reveal .A]

def ec6 : List Cmd :=
  [.challenge .T, .concede, .reveal .A]

def startEC1 : State := baseState 2 2 true false
def startEC2 : State := baseState 1 2 true false
def startEC3 : State := baseState 2 2 true true
def startEC4A : State := baseState 2 2 true false
def startEC4B : State := baseState 1 2 true false
def startEC5A : State := baseState 2 2 true true
def startEC5B : State := baseState 2 2 true true
def startEC6 : State := baseState 2 2 false true

def outcome (s0 : State) (script : List Cmd) (p : State → Bool) : Bool :=
  match run s0 script with
  | none => false
  | some s => p s

/- Target with 2 influences challenges Assassinate and loses: first loss is
   prompted, then the assassination removes the second influence. -/
theorem ec1_double_loss :
    outcome startEC1 ec1 (fun s =>
      s.phase == .done && s.inf.t == 0 && s.hitApplied &&
      s.coins.a == paidACoins && !s.refunded) = true := by
  decide

theorem ec1_first_loss_is_prompted :
    outcome startEC1 [.challenge .T, .prove] (fun s =>
      s.phase == .awaitLoseInfluence && s.losePlayer == .T && s.inf.t == 2) = true := by
  decide

theorem ec1_never_stuck :
    outcome startEC1 ec1 (fun s => s.phase == .done && s.inf.t == 0) = true := by
  decide

/- Target with 1 influence challenges and loses: eliminated immediately.
   Assassinate does not ask a dead player to lose a second influence. -/
theorem ec2_eliminated_immediately :
    outcome startEC2 ec2 (fun s =>
      s.phase == .done && s.inf.t == 0 && s.coins.t == 0 &&
      s.coins.a == paidACoins && !s.refunded) = true := by
  decide

theorem ec2_no_second_prompt :
    outcome startEC2 ec2 (fun s =>
      s.phase != .awaitLoseInfluence && s.inf.t == 0) = true := by
  decide

/- Third-party challenges Assassinate and loses: third party loses 1
   influence, target still gets the Contessa block window. -/
def afterEC3ChallengeLoss : Option State :=
  run startEC3 [.challenge .C, .prove, .reveal .C]

theorem ec3_third_party_loses_one :
    (afterEC3ChallengeLoss.map (fun s => s.inf.c == 1 && s.inf.t == 2)) = some true := by
  decide

theorem ec3_target_still_gets_contessa_window :
    (afterEC3ChallengeLoss.map
      (fun s => s.phase == .awaitBlock && s.pending == [.T])) = some true := by
  decide

theorem ec3_contessa_block_still_legal :
    ((afterEC3ChallengeLoss.bind (fun s => step s .block)).map
      (fun s => s.phase == .awaitBlockChallenge)) = some true := by
  decide

theorem ec3_uncontested_block_saves_target :
    outcome startEC3 ec3 (fun s =>
      s.phase == .done && s.inf.c == 1 && s.inf.t == 2 &&
      s.contessaStood && s.coins.a == paidACoins && !s.refunded) = true := by
  decide

/- Target blocks with Contessa; Assassin challenges and wins. -/
theorem ec4a_bluff_double_loss :
    outcome startEC4A ec4a (fun s =>
      s.phase == .done && s.inf.t == 0 && s.hitApplied &&
      s.coins.a == paidACoins && !s.refunded) = true := by
  decide

theorem ec4b_bluff_eliminated_immediately :
    outcome startEC4B ec4b (fun s =>
      s.phase == .done && s.inf.t == 0 && s.coins.t == 0 &&
      s.coins.a == paidACoins && !s.refunded) = true := by
  decide

theorem ec4b_no_second_prompt :
    outcome startEC4B ec4b (fun s =>
      s.phase != .awaitLoseInfluence && s.inf.t == 0) = true := by
  decide

/- Contessa stands: uncontested or proven. The 3 coins are not refunded. -/
theorem ec5a_uncontested_contessa_no_refund :
    outcome startEC5A ec5a (fun s =>
      s.phase == .done && s.inf.t == 2 && s.contessaStood &&
      s.coins.a == paidACoins && !s.refunded) = true := by
  decide

theorem ec5b_proven_contessa_no_refund :
    outcome startEC5B ec5b (fun s =>
      s.phase == .done && s.inf.t == 2 && s.inf.a == 1 &&
      s.contessaStood && s.coins.a == paidACoins && !s.refunded) = true := by
  decide

/- Assassinate itself successfully challenged: the 3 coins are refunded. -/
theorem ec6_successful_challenge_refunds :
    outcome startEC6 ec6 (fun s =>
      s.phase == .done && s.inf.a == 1 && s.inf.t == 2 &&
      s.assassinClaimFailed && s.refunded && s.coins.a == startACoins) = true := by
  decide

theorem ec6_refund_happens_on_concede :
    outcome startEC6 [.challenge .T, .concede] (fun s =>
      s.coins.a == startACoins && s.refunded && s.phase == .awaitLoseInfluence) = true := by
  decide

/- Safety holds along every named edge-case trace. -/
theorem ec1_safety : safetyWalk startEC1 ec1 = true := by decide
theorem ec2_safety : safetyWalk startEC2 ec2 = true := by decide
theorem ec3_safety : safetyWalk startEC3 ec3 = true := by decide
theorem ec4a_safety : safetyWalk startEC4A ec4a = true := by decide
theorem ec4b_safety : safetyWalk startEC4B ec4b = true := by decide
theorem ec5a_safety : safetyWalk startEC5A ec5a = true := by decide
theorem ec5b_safety : safetyWalk startEC5B ec5b = true := by decide
theorem ec6_safety : safetyWalk startEC6 ec6 = true := by decide

/- General lose-influence lemmas, independent of a single script. -/

theorem lose_zero_skips_prompt (s : State) (p : Player) (k : Then)
    (h : infOf s p = 0) :
    loseInfluence s p k = applyThen s k := by
  simp [loseInfluence, h]

theorem lose_one_auto_reveals_then_continues (s : State) (p : Player) (k : Then)
    (h : infOf s p = 1) :
    loseInfluence s p k = applyThen (applyReveal s p) k := by
  simp [loseInfluence, h]

theorem lose_two_prompts (s : State) (p : Player) (k : Then)
    (h : infOf s p = 2) :
    (loseInfluence s p k).phase = .awaitLoseInfluence ∧
    (loseInfluence s p k).losePlayer = p := by
  simp [loseInfluence, h]

theorem dead_target_skips_hit (s : State) (h : s.inf.t = 0) :
    resolveHit s = endTurn s := by
  simp [resolveHit, h]

theorem dead_target_skips_block_window (s : State) (h : s.inf.t = 0) :
    openBlockOrResolve s = endTurn s := by
  simp [openBlockOrResolve, h]

end AssassinateEdge
