import Lake
open Lake DSL

package «lean-conservation» where
  leanOptions := #[
    ⟨`autoImplicit, false⟩
  ]

@[default_target]
lean_lib CoupConservation where
  roots := #[`CoupConservation]
