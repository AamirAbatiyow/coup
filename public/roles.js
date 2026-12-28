/** Colorblind-safe role identity: shape + pattern + label. Color is never the only cue. */
export const ROLE_ORDER = ["Duke", "Assassin", "Captain", "Ambassador", "Contessa"];

export const ROLES = {
  Duke: {
    name: "Duke",
    short: "DU",
    shape: "hexagon",
    pattern: "bars",
    fill: "#C9A227",
    ink: "#121212",
    power: "Tax +3. Blocks Foreign Aid.",
  },
  Assassin: {
    name: "Assassin",
    short: "AS",
    shape: "diamond",
    pattern: "hatch",
    fill: "#7A1C1C",
    ink: "#F4EFE4",
    power: "Pay 3. Assassinate one influence.",
  },
  Captain: {
    name: "Captain",
    short: "CA",
    shape: "square",
    pattern: "checker",
    fill: "#1E4D8C",
    ink: "#F4EFE4",
    power: "Steal 2. Blocks Steal.",
  },
  Ambassador: {
    name: "Ambassador",
    short: "AM",
    shape: "circle",
    pattern: "dots",
    fill: "#165A30",
    ink: "#F4EFE4",
    power: "Exchange with Court. Blocks Steal.",
  },
  Contessa: {
    name: "Contessa",
    short: "CO",
    shape: "shield",
    pattern: "stripes",
    fill: "#6B2D5B",
    ink: "#F4EFE4",
    power: "Blocks Assassination.",
  },
};

export const PALETTE = {
  void: "#0C0E0D",
  felt: "#1B4332",
  feltDeep: "#143328",
  rail: "#4A3424",
  railEdge: "#2C1E14",
  paper: "#F4EFE4",
  ink: "#121212",
  mute: "#D9D2C3",
  gold: "#E8C547",
  goldOnFelt: "#F0D56A",
  danger: "#7A1F1F",
};

export function roleOf(character) {
  return ROLES[character] ?? null;
}
