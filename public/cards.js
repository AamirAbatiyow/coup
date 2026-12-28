/* Coup card faces: finalized painted portraits in printed TCG frames. */

export const CARD_W = 3;
export const CARD_H = 4;

export const ART = {
  Duke: "/art/duke.jpg",
  Assassin: "/art/assassin.jpg",
  Ambassador: "/art/ambassador.jpg",
  Captain: "/art/captain.jpg",
  Contessa: "/art/contessa.jpg",
  back: "/art/treasury.jpg",
};

export const CHARACTERS = {
  Duke: {
    frame: "#3d2a55",
    accent: "#c4a15a",
    type: "Duke",
    rules: "Tax +3. Blocks Foreign Aid.",
  },
  Assassin: {
    frame: "#1c242c",
    accent: "#8eb4c8",
    type: "Assassin",
    rules: "Pay 3. Target loses influence.",
  },
  Captain: {
    frame: "#1c3348",
    accent: "#c4a15a",
    type: "Captain",
    rules: "Steal 2. Blocks Steal.",
  },
  Ambassador: {
    frame: "#3a4a28",
    accent: "#d4a04a",
    type: "Ambassador",
    rules: "Exchange 2. Blocks Steal.",
  },
  Contessa: {
    frame: "#5a2430",
    accent: "#d8b48a",
    type: "Contessa",
    rules: "Blocks Assassination.",
  },
};

function esc(text) {
  return String(text)
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;");
}

export function cardFaceHtml(character, options = {}) {
  const spec = CHARACTERS[character];
  const compact = Boolean(options.compact);
  if (!spec) return cardBackHtml();
  const src = ART[character];
  return `
    <div class="card-print${compact ? " compact" : ""}" style="--frame:${spec.frame};--accent:${spec.accent}">
      <img class="card-portrait" src="${src}" alt="${esc(character)}" draggable="false" />
      <div class="card-banner">
        <strong>${esc(character)}</strong>
        ${compact ? "" : `<span>${esc(spec.rules)}</span>`}
      </div>
    </div>
  `;
}

export function cardBackHtml() {
  return `
    <div class="card-print back">
      <img class="card-portrait" src="${ART.back}" alt="Face-down influence" draggable="false" />
    </div>
  `;
}

export function cardFaceSvg(character) {
  return cardFaceHtml(character);
}

export function cardBackSvg() {
  return cardBackHtml();
}

export function coinSvg() {
  return `
    <svg class="coin-svg" viewBox="0 0 32 32" aria-hidden="true">
      <circle cx="16" cy="16" r="14" fill="#7a5a24"/>
      <circle cx="16" cy="16" r="11.5" fill="#c4a15a"/>
      <circle cx="16" cy="16" r="8" fill="none" stroke="#7a5a24" stroke-width="1.2"/>
      <text x="16" y="20" text-anchor="middle" class="coin-mark">C</text>
    </svg>
  `;
}

export function avatarSvg(name, hue) {
  const initials = String(name || "?")
    .split(/\s+/)
    .map((part) => part[0])
    .join("")
    .slice(0, 2)
    .toUpperCase();
  const h = Number.isFinite(hue) ? hue : 30;
  return `
    <svg class="avatar-svg" viewBox="0 0 64 64" aria-hidden="true">
      <circle cx="32" cy="32" r="31" fill="#1a1612"/>
      <circle cx="32" cy="32" r="28" fill="hsl(${h} 22% 22%)" stroke="#c4a15a" stroke-width="1.8"/>
      <circle cx="32" cy="32" r="23" fill="none" stroke="hsl(${h} 18% 38%)" stroke-width="1"/>
      <text x="32" y="39" text-anchor="middle" class="avatar-initials">${esc(initials)}</text>
    </svg>
  `;
}

export function hueFor(id) {
  let n = 0;
  for (const ch of String(id)) n = (n * 33 + ch.charCodeAt(0)) >>> 0;
  return n % 360;
}

export function preloadArt() {
  for (const src of Object.values(ART)) {
    const img = new Image();
    img.src = src;
  }
}
