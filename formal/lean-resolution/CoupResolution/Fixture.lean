/-
Concrete 3-player tables used by computational smoke checks and by
existential witnesses in the soundness theorems.
Player coins plus treasury always equal the bank.
-/

import CoupResolution.Step

namespace CoupResolution

def p (coins : Nat) (a b : Role) : Player :=
  { coins, influences := [a, b], revealed := [] }

def p1 (coins : Nat) (a : Role) : Player :=
  { coins, influences := [a], revealed := [.contessa] }

/-- Standard 3-player table. Treasury is chosen so coins plus treasury equal `bank`. -/
def threePlayer (a b c : Player) (actor : Nat := 0) (bank : Nat := 50) : Game :=
  let coins := a.coins + b.coins + c.coins
  { players := [a, b, c]
    deck := [.duke, .assassin, .captain, .ambassador, .contessa,
             .duke, .assassin, .captain, .ambassador]
    treasury := bank - coins
    bank
    phase := .awaitAction actor
    actor
    turn := 1 }

def startABC : Game :=
  threePlayer (p 2 .duke .assassin) (p 2 .captain .ambassador) (p 2 .contessa .duke)

def startRichA : Game :=
  threePlayer (p 10 .duke .assassin) (p 2 .captain .ambassador) (p 2 .contessa .duke)

def startCoupA : Game :=
  threePlayer (p 7 .duke .assassin) (p 2 .captain .captain) (p 2 .contessa .duke)

def startAssassinA : Game :=
  threePlayer (p 5 .assassin .duke) (p 2 .contessa .ambassador) (p 2 .captain .duke)

def startBluffAssassinA : Game :=
  threePlayer (p 5 .duke .captain) (p 2 .contessa .ambassador) (p 2 .captain .duke)

def startTaxA : Game :=
  threePlayer (p 2 .duke .captain) (p 2 .assassin .ambassador) (p 2 .contessa .duke)

/-- Apply a command and keep the previous state on rejection. -/
def mustStep (g : Game) (pid : Nat) (cmd : Command) : Game :=
  match step g pid cmd with
  | .ok g' => g'
  | .error _ => g

end CoupResolution
