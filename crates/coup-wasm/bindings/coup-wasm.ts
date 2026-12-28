export type Role = "duke" | "assassin" | "captain" | "ambassador" | "contessa";

export type PlayerId = string;
export type CardId = string;

export type Command =
  | { kind: "income" }
  | { kind: "foreignAid" }
  | { kind: "coup"; target: PlayerId }
  | { kind: "tax" }
  | { kind: "assassinate"; target: PlayerId }
  | { kind: "steal"; target: PlayerId }
  | { kind: "exchange" }
  | { kind: "challenge" }
  | { kind: "pass" }
  | { kind: "block"; role: Role }
  | { kind: "prove"; influenceIndex: number }
  | { kind: "concede" }
  | { kind: "reveal"; influenceIndex: number }
  | { kind: "returnCards"; cardIds: [CardId, CardId] };

export type LegalMove = {
  playerId: PlayerId;
  command: Command;
};

export type ValidateResult =
  | { ok: true }
  | { ok: false; error: { code: string; message: string } };

export type CoupWasm = {
  create_game(requestJson: string): string;
  legal_actions(stateJson: string, playerId: string): string;
  validate_move(stateJson: string, playerId: string, commandJson: string): string;
  format_action_summary(commandJson: string): string;
  replay_step(stateJson: string, playerId: string, commandJson: string): string;
  replay_game(logJson: string): string;
  project_state(stateJson: string, playerId: string): string;
};

export async function loadCoupWasm(
  moduleUrl: string = new URL("../pkg/coup_wasm.js", import.meta.url).href,
): Promise<CoupWasm> {
  const module = (await import(moduleUrl)) as CoupWasm & {
    default: (path?: string) => Promise<void>;
  };
  await module.default();
  return module;
}

export function parseLegalActions(raw: string): Command[] | LegalMove[] {
  return JSON.parse(raw) as Command[] | LegalMove[];
}

export function parseValidateMove(raw: string): ValidateResult {
  return JSON.parse(raw) as ValidateResult;
}
