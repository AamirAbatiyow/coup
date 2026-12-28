/* Coup card frames: printed TCG proportions, original heraldic art. */

export const CARD_W = 250;
export const CARD_H = 350;

export const CHARACTERS = {
  Duke: {
    frame: "#4a3558",
    frameDeep: "#2c1f36",
    title: "#efe6d6",
    paper: "#efe4cc",
    accent: "#c4a15a",
    type: "Influence — Duke",
    rules: "Tax: take 3 coins.\nBlocks Foreign Aid.",
  },
  Assassin: {
    frame: "#3a2c2c",
    frameDeep: "#221818",
    title: "#efe6d6",
    paper: "#efe4cc",
    accent: "#a33a32",
    type: "Influence — Assassin",
    rules: "Pay 3. Target loses\nan influence.",
  },
  Captain: {
    frame: "#2a4660",
    frameDeep: "#182838",
    title: "#efe6d6",
    paper: "#efe4cc",
    accent: "#c4a15a",
    type: "Influence — Captain",
    rules: "Steal 2 coins.\nBlocks Steal.",
  },
  Ambassador: {
    frame: "#2c4a38",
    frameDeep: "#1a2e22",
    title: "#efe6d6",
    paper: "#efe4cc",
    accent: "#c4a15a",
    type: "Influence — Ambassador",
    rules: "Exchange with Court.\nBlocks Steal.",
  },
  Contessa: {
    frame: "#6a3044",
    frameDeep: "#3e1c28",
    title: "#efe6d6",
    paper: "#efe4cc",
    accent: "#c4a15a",
    type: "Influence — Contessa",
    rules: "Blocks Assassination.",
  },
};

function esc(text) {
  return String(text)
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;");
}

function rulesLines(text) {
  return text
    .split("\n")
    .map((line, i) => {
      const y = 270 + i * 16;
      return `<text x="28" y="${y}" class="card-rules">${esc(line)}</text>`;
    })
    .join("");
}

function portrait(character) {
  switch (character) {
    case "Duke":
      return `
        <rect x="36" y="78" width="178" height="132" fill="#342444"/>
        <rect x="36" y="168" width="178" height="42" fill="#24182e"/>
        <ellipse cx="125" cy="198" rx="46" ry="10" fill="#1a1220"/>
        <path d="M92 168 L104 128 L125 146 L146 128 L158 168 Z" fill="#2a2030"/>
        <circle cx="125" cy="122" r="16" fill="#cbb89a"/>
        <path d="M104 112 L112 96 L125 108 L138 96 L146 112 Z" fill="#c4a15a"/>
        <rect x="108" y="112" width="34" height="6" fill="#8a6a2e"/>
        <rect x="78" y="176" width="94" height="18" fill="#5a4324"/>
        <circle cx="125" cy="185" r="7" fill="#c4a15a"/>
      `;
    case "Assassin":
      return `
        <rect x="36" y="78" width="178" height="132" fill="#241c1c"/>
        <path d="M70 210 L86 128 Q125 96 164 128 L180 210 Z" fill="#161212"/>
        <ellipse cx="125" cy="124" rx="22" ry="26" fill="#161212"/>
        <path d="M108 122 Q125 114 142 122" fill="none" stroke="#7a3830" stroke-width="2.5"/>
        <path d="M176 86 L186 198 L168 200 L162 92 Z" fill="#d2cbc0"/>
        <path d="M176 86 L186 198" stroke="#8a8074" stroke-width="1"/>
        <rect x="158" y="196" width="32" height="8" rx="1" fill="#6a3030"/>
        <rect x="170" y="204" width="8" height="16" fill="#3a2a22"/>
      `;
    case "Captain":
      return `
        <rect x="36" y="78" width="178" height="132" fill="#1a3044"/>
        <path d="M36 176 Q125 158 214 176 L214 210 L36 210 Z" fill="#122838"/>
        <circle cx="125" cy="132" r="36" fill="none" stroke="#c4a15a" stroke-width="5"/>
        <circle cx="125" cy="132" r="7" fill="#c4a15a"/>
        <path d="M125 96 V168 M89 132 H161 M100 107 L150 157 M150 107 L100 157" stroke="#c4a15a" stroke-width="3"/>
        <path d="M58 188 Q125 170 192 188" fill="none" stroke="#8aa4b8" stroke-width="2"/>
        <path d="M70 198 H180" stroke="#6a8498" stroke-width="1.5"/>
      `;
    case "Ambassador":
      return `
        <rect x="36" y="78" width="178" height="132" fill="#1e3228"/>
        <rect x="70" y="96" width="110" height="78" rx="2" fill="#efe4cc"/>
        <path d="M70 96 L125 138 L180 96" fill="#e4d6b8"/>
        <path d="M70 96 L125 138 L180 96" fill="none" stroke="#2c4a38" stroke-width="2"/>
        <circle cx="125" cy="150" r="13" fill="#8a3030"/>
        <circle cx="125" cy="150" r="6" fill="#c4a15a"/>
        <rect x="62" y="184" width="126" height="10" fill="#3d5a46"/>
        <rect x="86" y="188" width="78" height="3" fill="#c4a15a"/>
      `;
    case "Contessa":
      return `
        <rect x="36" y="78" width="178" height="132" fill="#3e2030"/>
        <path d="M125 90 L172 112 L172 156 Q125 200 78 156 L78 112 Z" fill="#efe4cc" stroke="#c4a15a" stroke-width="3"/>
        <path d="M125 116 C116 132 106 136 106 150 C106 164 125 174 125 174 C125 174 144 164 144 150 C144 136 134 132 125 116 Z" fill="#8a3048"/>
        <circle cx="125" cy="148" r="4" fill="#c4a15a"/>
      `;
    default:
      return `<rect x="36" y="78" width="178" height="132" fill="#333"/>`;
  }
}

export function cardFaceSvg(character) {
  const spec = CHARACTERS[character];
  if (!spec) {
    return cardBackSvg();
  }
  return `
    <svg class="card-svg" viewBox="0 0 ${CARD_W} ${CARD_H}" role="img" aria-label="${esc(character)}">
      <rect width="${CARD_W}" height="${CARD_H}" rx="12" fill="#111"/>
      <rect x="8" y="8" width="234" height="334" rx="8" fill="${spec.frame}"/>
      <rect x="14" y="14" width="222" height="322" rx="5" fill="${spec.frameDeep}"/>
      <rect x="20" y="20" width="210" height="36" rx="2" fill="${spec.frame}"/>
      <text x="28" y="44" class="card-title" fill="${spec.title}">${esc(character)}</text>
      <rect x="20" y="62" width="210" height="148" fill="#0c0c0c"/>
      ${portrait(character)}
      <rect x="20" y="214" width="210" height="22" fill="${spec.frame}"/>
      <text x="28" y="229" class="card-type" fill="${spec.title}">${esc(spec.type)}</text>
      <rect x="20" y="240" width="210" height="78" fill="${spec.paper}"/>
      ${rulesLines(spec.rules)}
      <text x="28" y="332" class="card-foot" fill="${spec.accent}">COUP · INFLUENCE</text>
    </svg>
  `;
}

export function cardBackSvg() {
  return `
    <svg class="card-svg" viewBox="0 0 ${CARD_W} ${CARD_H}" role="img" aria-label="Face-down influence">
      <rect width="${CARD_W}" height="${CARD_H}" rx="12" fill="#111"/>
      <rect x="8" y="8" width="234" height="334" rx="8" fill="#1a2430"/>
      <rect x="16" y="16" width="218" height="318" rx="4" fill="#121820"/>
      <rect x="28" y="28" width="194" height="294" rx="2" fill="none" stroke="#3d4c5c" stroke-width="1.5"/>
      <rect x="40" y="40" width="170" height="270" rx="2" fill="none" stroke="#2a3848" stroke-width="1"/>
      <g fill="none" stroke="#314050" stroke-width="1">
        ${lattice()}
      </g>
      <rect x="52" y="122" width="146" height="106" rx="3" fill="#1a2430" stroke="#8a7340" stroke-width="2"/>
      <path d="M82 196 L98 150 L114 176 L125 138 L136 176 L152 150 L168 196 Z" fill="#8a7340"/>
      <text x="125" y="214" text-anchor="middle" class="card-back-word">COUP</text>
    </svg>
  `;
}

function lattice() {
  const bits = [];
  for (let y = 52; y < 310; y += 20) {
    for (let x = 52; x < 210; x += 20) {
      bits.push(`<path d="M${x} ${y - 5} L${x + 5} ${y} L${x} ${y + 5} L${x - 5} ${y} Z"/>`);
    }
  }
  return bits.join("");
}

export function coinSvg() {
  return `
    <svg class="coin-svg" viewBox="0 0 32 32" aria-hidden="true">
      <circle cx="16" cy="16" r="14" fill="#8a6a2e"/>
      <circle cx="16" cy="16" r="11.5" fill="#c4a15a"/>
      <circle cx="16" cy="16" r="8" fill="none" stroke="#8a6a2e" stroke-width="1.2"/>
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
      <rect width="64" height="64" rx="4" fill="#1a1612"/>
      <rect x="3" y="3" width="58" height="58" rx="3" fill="hsl(${h} 22% 22%)" stroke="#c4a15a" stroke-width="1.5"/>
      <rect x="8" y="8" width="48" height="48" rx="2" fill="none" stroke="hsl(${h} 18% 38%)" stroke-width="1"/>
      <text x="32" y="39" text-anchor="middle" class="avatar-initials">${esc(initials)}</text>
    </svg>
  `;
}

export function hueFor(id) {
  let n = 0;
  for (const ch of String(id)) n = (n * 33 + ch.charCodeAt(0)) >>> 0;
  return n % 360;
}
