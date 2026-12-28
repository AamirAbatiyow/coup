import Lake
open Lake DSL

package «assassinate-edgecases» where
  leanOptions := #[⟨`autoImplicit, false⟩]

@[default_target]
lean_lib AssassinateEdge where
  roots := #[`AssassinateEdge]
