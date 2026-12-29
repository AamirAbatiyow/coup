-------------------- MODULE NonInterferenceMutant --------------------
(***************************************************************************)
(* Scratch mutation of the clean non-interference model.                   *)
(*                                                                         *)
(* Injected leak: CONSTANT Leak <- TRUE.                                   *)
(* BuildSnapshot then copies every seat's unrevealed influences onto the   *)
(* public `players[i].revealed` list as visible {id, role} cards.          *)
(* That is exactly the broadcast bug NoSecretLeakToOpponents and           *)
(* SpectatorIsolation are meant to catch.                                  *)
(*                                                                         *)
(* TLC is run on this module's config; the clean model is restored by      *)
(* checking NonInterference with Leak <- FALSE.                            *)
(***************************************************************************)
EXTENDS NonInterference
=============================================================================
