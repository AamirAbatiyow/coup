use coup_verify::machine::{DifferentialTest, LegalDifferentialTest};
use proptest::prelude::*;
use proptest_state_machine::prop_state_machine;

prop_state_machine! {
    #![proptest_config(ProptestConfig {
        cases: 256,
        max_shrink_iters: 10_000,
        .. ProptestConfig::default()
    })]

    #[test]
    fn legal_state_machine_matches_spec(sequential 4..32 => LegalDifferentialTest);

    #[test]
    fn mixed_state_machine_matches_spec(sequential 4..40 => DifferentialTest);
}
