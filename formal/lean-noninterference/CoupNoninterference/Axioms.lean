import CoupNoninterference.Theorems
import CoupNoninterference.Mutation

/-!
Axiom audit for the required theorems. `#print axioms` is the gate used by
`scripts/check-axioms.sh`.
-/

#print axioms Coup.projection_noninterference
#print axioms Coup.spectator_zero_secrets
#print axioms Coup.deck_permutation_invariance
#print axioms Coup.deck_permutation_invariance_all_phases
#print axioms Coup.mutation_breaks_noninterference
#print axioms Coup.honest_projection_hides_mutation
#print axioms Coup.leak_projection_distinguishes_mutation
