/-
  Coup card universe.

  Maps to:
  - packages/coup-engine/src/types.ts  (`ROLES`, `COPIES_PER_ROLE`, `CARD_COUNT`)
  - packages/coup-engine/src/cards.ts  (`standardDeck`, `roleCounts`)
-/

namespace Coup

inductive Role where
  | duke
  | assassin
  | captain
  | ambassador
  | contessa
  deriving DecidableEq, Repr, BEq, Inhabited

def Role.all : List Role :=
  [.duke, .assassin, .captain, .ambassador, .contessa]

structure Card where
  id : Nat
  role : Role
  deriving DecidableEq, Repr, BEq, Inhabited

def copiesPerRole : Nat := 3
def cardCount : Nat := 15
def startingInfluence : Nat := 2
def defaultBank : Int := 50
def coupCost : Int := 7
def assassinateCost : Int := 3
def mustCoupCoins : Int := 10

def isRole (r : Role) (c : Card) : Bool :=
  c.role == r

def roleCount (r : Role) (cards : List Card) : Nat :=
  cards.countP (isRole r)

/-- Canonical 15-card deck: three copies of each role, ids `0 .. 14`. -/
def standardDeck : List Card :=
  [ ⟨0, .duke⟩, ⟨1, .duke⟩, ⟨2, .duke⟩
  , ⟨3, .assassin⟩, ⟨4, .assassin⟩, ⟨5, .assassin⟩
  , ⟨6, .captain⟩, ⟨7, .captain⟩, ⟨8, .captain⟩
  , ⟨9, .ambassador⟩, ⟨10, .ambassador⟩, ⟨11, .ambassador⟩
  , ⟨12, .contessa⟩, ⟨13, .contessa⟩, ⟨14, .contessa⟩
  ]

theorem standardDeck_length : standardDeck.length = cardCount := by
  decide

theorem standardDeck_roleCount (r : Role) : roleCount r standardDeck = copiesPerRole := by
  cases r <;> decide

theorem roleCount_perm {r : Role} {xs ys : List Card} (h : xs.Perm ys) :
    roleCount r xs = roleCount r ys :=
  List.Perm.countP_eq (isRole r) h

theorem length_perm {xs ys : List Card} (h : xs.Perm ys) : xs.length = ys.length :=
  h.length_eq

end Coup
