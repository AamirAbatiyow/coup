export const RULE_IDS = [
  "horizontal-overflow",
  "clipped-button",
  "unreadable-contrast",
  "emoji-ui-icon",
  "neon-gradient",
  "excessive-floating-pills",
  "missing-first-person-table-hierarchy",
] as const;

export type RuleId = (typeof RULE_IDS)[number];

export type ViewportName = "desktop" | "mobile";

export type CapturePhase =
  | "lobby"
  | "active-turn"
  | "challenge-or-block"
  | "influence-loss";

export type Finding = {
  rule: RuleId;
  severity: "fail";
  message: string;
  selector?: string;
  detail?: Record<string, string | number | boolean | null>;
};

export type AuditMetrics = {
  viewportWidth: number;
  viewportHeight: number;
  scrollWidth: number;
  buttonCount: number;
  pillCount: number;
  textSampleCount: number;
  hasTableSurface: boolean;
  opponentAboveSelf: boolean;
  selfInLowerHalf: boolean;
};

export type InPageAuditResult = {
  findings: Finding[];
  metrics: AuditMetrics;
};

export type CaptureRecord = {
  viewport: ViewportName;
  width: number;
  height: number;
  phase: CapturePhase;
  screenshot: string;
  findings: Finding[];
  metrics: AuditMetrics;
};

export type Scorecard = {
  tool: "visual-critic";
  version: 1;
  generatedAt: string;
  git: { branch: string; commit: string };
  baseUrl: string;
  captures: CaptureRecord[];
  findingsByRule: Record<RuleId, number>;
  findingCount: number;
  gate: "PASS" | "FAIL";
};
