import Lake
open Lake DSL

package «coup-determinism» where
  version := v!"0.1.0"

@[default_target]
lean_lib CoupDeterminism where
  roots := #[`CoupDeterminism]

lean_exe diffcheck where
  root := `DiffCheck
