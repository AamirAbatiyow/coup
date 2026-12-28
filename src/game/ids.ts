export type PlayerId = string & { readonly __brand: "PlayerId" };
export type CardId = string & { readonly __brand: "CardId" };

export function isPlayerId(value: string): value is PlayerId {
  return value.length > 0 && value.length <= 64;
}

export function isCardId(value: string): value is CardId {
  return value.length > 0 && value.length <= 64;
}

export function parsePlayerId(value: string): PlayerId {
  if (!isPlayerId(value)) {
    throw new Error("Invalid player id");
  }
  return value;
}

export function parseCardId(value: string): CardId {
  if (!isCardId(value)) {
    throw new Error("Invalid card id");
  }
  return value;
}
