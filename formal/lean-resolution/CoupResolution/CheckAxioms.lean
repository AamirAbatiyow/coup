/-
Print the axioms used by the named resolution theorems.
`run.sh` rejects `sorryAx`, `Lean.ofReduceBool`, and any axiom outside the
standard Lean kernel set.
-/

import CoupResolution.Theorems

#print axioms CoupResolution.unchallengeable_cannot_be_challenged
#print axioms CoupResolution.unblockable_cannot_be_blocked
#print axioms CoupResolution.challenge_soundness
#print axioms CoupResolution.assassinate_coin_accounting
#print axioms CoupResolution.phase_transition_soundness
#print axioms CoupResolution.must_coup_at_ten
