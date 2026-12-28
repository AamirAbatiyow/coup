import type { CapturePhase, ViewportName } from "./types.js";

export const VIEWPORTS: Record<
  ViewportName,
  { width: number; height: number; isMobile: boolean }
> = {
  desktop: { width: 1280, height: 800, isMobile: false },
  mobile: { width: 390, height: 844, isMobile: true },
};

export const CAPTURE_PHASES: CapturePhase[] = [
  "lobby",
  "active-turn",
  "challenge-or-block",
  "influence-loss",
];

export const PILL_FAIL_THRESHOLD = 8;

export const WCAG_AA_NORMAL = 4.5;
export const WCAG_AA_LARGE = 3;

export const DEFAULT_ARTIFACT_DIR = "tools/visual-critic/artifacts";
