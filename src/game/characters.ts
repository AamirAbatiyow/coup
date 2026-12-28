import { CHARACTERS, type BlockClaim, type Character, type CharacterAction } from "./types.js";

export function isCharacter(value: string): value is Character {
  return (CHARACTERS as readonly string[]).includes(value);
}

export function isBlockClaim(value: string): value is BlockClaim {
  return (
    value === "duke" ||
    value === "captain" ||
    value === "ambassador" ||
    value === "contessa"
  );
}

export function claimForAction(action: CharacterAction): Character {
  switch (action.kind) {
    case "tax":
      return "duke";
    case "assassinate":
      return "assassin";
    case "steal":
      return "captain";
    case "exchange":
      return "ambassador";
    default: {
      const exhaustive: never = action;
      return exhaustive;
    }
  }
}

export function allowedBlockClaims(
  action: { kind: "foreignAid" | "assassinate" | "steal" },
): BlockClaim[] {
  switch (action.kind) {
    case "foreignAid":
      return ["duke"];
    case "assassinate":
      return ["contessa"];
    case "steal":
      return ["captain", "ambassador"];
    default: {
      const exhaustive: never = action.kind;
      return exhaustive;
    }
  }
}
