import Lake
open Lake DSL

package «ambassador-exchange» where
  leanOptions := #[
    ⟨`autoImplicit, false⟩
  ]

@[default_target]
lean_lib AmbassadorExchange where
  roots := #[`AmbassadorExchange]
