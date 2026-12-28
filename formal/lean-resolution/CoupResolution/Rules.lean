/-
Coup resolution rules: challengeability, blockability, claimed roles,
blocking roles, and coin costs. These tables are the single source of
truth for the transition system and the machine-checked theorems.
-/

namespace CoupResolution

/-- The five Coup character roles. Each appears three times in the Court deck. -/
inductive Role where
  | duke
  | assassin
  | captain
  | ambassador
  | contessa
  deriving DecidableEq, Repr, BEq, ReflBEq, LawfulBEq, Inhabited

/-- A declared Coup action. Targeted actions carry the target seat index. -/
inductive Action where
  | income
  | foreignAid
  | coup (target : Nat)
  | tax
  | assassinate (target : Nat)
  | steal (target : Nat)
  | exchange
  deriving DecidableEq, Repr, BEq, ReflBEq, LawfulBEq, Inhabited

/-- Coins paid to declare Coup. -/
def coupCost : Nat := 7

/-- Coins paid to declare Assassinate. Refunded only when the Assassin claim fails. -/
def assassinateCost : Nat := 3

/-- A player with this many coins or more must Coup. -/
def mustCoupCoins : Nat := 10

/-- Character claimed by an action, if any. Income, Foreign Aid, and Coup claim none. -/
def claimedRoleForAction : Action → Option Role
  | .income => none
  | .foreignAid => none
  | .coup _ => none
  | .tax => some .duke
  | .assassinate _ => some .assassin
  | .steal _ => some .captain
  | .exchange => some .ambassador

/-- Roles that may legally block an action. Empty means the action is unblockable. -/
def legalBlockRoles : Action → List Role
  | .foreignAid => [.duke]
  | .steal _ => [.captain, .ambassador]
  | .assassinate _ => [.contessa]
  | .income => []
  | .coup _ => []
  | .tax => []
  | .exchange => []

/-- An action is challengeable exactly when it claims a character. -/
def isChallengeable (a : Action) : Bool :=
  (claimedRoleForAction a).isSome

/-- An action is blockable exactly when some role may block it. -/
def isBlockable (a : Action) : Bool :=
  !(legalBlockRoles a).isEmpty

/-- Income, Foreign Aid, and Coup cannot be challenged. -/
def isUnchallengeable (a : Action) : Bool :=
  !isChallengeable a

/-- Income, Coup, Tax, and Exchange cannot be blocked. -/
def isUnblockable (a : Action) : Bool :=
  !isBlockable a

/-- Coins paid up front when the action is declared. -/
def actionCost : Action → Nat
  | .coup _ => coupCost
  | .assassinate _ => assassinateCost
  | _ => 0

/-- Coins requested from the treasury when the action resolves. -/
def treasuryTake : Action → Nat
  | .income => 1
  | .foreignAid => 2
  | .tax => 3
  | _ => 0

/-- Targeted actions name a living opponent. -/
def actionTarget : Action → Option Nat
  | .coup t => some t
  | .assassinate t => some t
  | .steal t => some t
  | _ => none

/-- True when `role` is a legal block claim against `a`. -/
def canBlockWith (a : Action) (role : Role) : Bool :=
  (legalBlockRoles a).contains role

/--
Refund policy: Assassinate's 3 coins return only when the Assassin claim
itself is successfully challenged. A standing Contessa block does not refund.
-/
def refundAssassinateOnFailedActionClaim : Bool := true

/-- A successful block never refunds Assassinate. -/
def refundAssassinateOnSuccessfulBlock : Bool := false

/-- Income, Foreign Aid, and Coup are the unchallengeable actions. -/
theorem unchallengeable_actions_are_income_foreignAid_coup (a : Action) :
    isUnchallengeable a = true ↔
      a = .income ∨ a = .foreignAid ∨ (∃ t, a = .coup t) := by
  cases a <;> simp [isUnchallengeable, isChallengeable, claimedRoleForAction]

/-- Income, Coup, Tax, and Exchange are the unblockable actions. -/
theorem unblockable_actions_are_income_coup_tax_exchange (a : Action) :
    isUnblockable a = true ↔
      a = .income ∨ a = .tax ∨ a = .exchange ∨ (∃ t, a = .coup t) := by
  cases a <;> simp [isUnblockable, isBlockable, legalBlockRoles]

theorem tax_claims_duke : claimedRoleForAction .tax = some .duke := rfl

theorem assassinate_claims_assassin (t : Nat) :
    claimedRoleForAction (.assassinate t) = some .assassin := rfl

theorem steal_claims_captain (t : Nat) :
    claimedRoleForAction (.steal t) = some .captain := rfl

theorem exchange_claims_ambassador :
    claimedRoleForAction .exchange = some .ambassador := rfl

theorem foreignAid_blocked_by_duke :
    legalBlockRoles .foreignAid = [.duke] := rfl

theorem assassinate_blocked_by_contessa (t : Nat) :
    legalBlockRoles (.assassinate t) = [.contessa] := rfl

theorem steal_blocked_by_captain_or_ambassador (t : Nat) :
    legalBlockRoles (.steal t) = [.captain, .ambassador] := rfl

theorem income_unchallengeable : isChallengeable .income = false := rfl
theorem foreignAid_unchallengeable : isChallengeable .foreignAid = false := rfl
theorem coup_unchallengeable (t : Nat) : isChallengeable (.coup t) = false := rfl

theorem income_unblockable : isBlockable .income = false := rfl
theorem coup_unblockable (t : Nat) : isBlockable (.coup t) = false := rfl
theorem tax_unblockable : isBlockable .tax = false := rfl
theorem exchange_unblockable : isBlockable .exchange = false := rfl

theorem assassinate_costs_three (t : Nat) :
    actionCost (.assassinate t) = 3 := rfl

theorem coup_costs_seven (t : Nat) :
    actionCost (.coup t) = 7 := rfl

end CoupResolution
