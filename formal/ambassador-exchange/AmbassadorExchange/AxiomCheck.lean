/-
  Compile-time axiom audit. Each `#print axioms` must list only Lean's
  standard logical axioms (`propext`, `Quot.sound`, `Classical.choice`).
  Custom axioms, incomplete proofs, and compiler-trusted evaluation are
  forbidden.
-/

import AmbassadorExchange.Theorems

open AmbassadorExchange

#print axioms shuffle_is_permutation
#print axioms exchange_preserves_multiset
#print axioms exchange_preserves_hand_size
#print axioms exchange_preserves_deck_size
#print axioms exchange_invalid_return_rejected
#print axioms fisherYates_perm
#print axioms completeExchange_success_inv
