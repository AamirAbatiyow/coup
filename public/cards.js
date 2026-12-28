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
    type: "Duke",
    rules: "Tax: take 3 coins.\nBlocks Foreign Aid.",
  },
  Assassin: {
    frame: "#3a2c2c",
    frameDeep: "#221818",
    title: "#efe6d6",
    paper: "#efe4cc",
    accent: "#a33a32",
    type: "Assassin",
    rules: "Pay 3. Target loses\nan influence.",
  },
  Captain: {
    frame: "#2a4660",
    frameDeep: "#182838",
    title: "#efe6d6",
    paper: "#efe4cc",
    accent: "#c4a15a",
    type: "Captain",
    rules: "Steal 2 coins.\nBlocks Steal.",
  },
  Ambassador: {
    frame: "#2c4a38",
    frameDeep: "#1a2e22",
    title: "#efe6d6",
    paper: "#efe4cc",
    accent: "#c4a15a",
    type: "Ambassador",
    rules: "Exchange with Court.\nBlocks Steal.",
  },
  Contessa: {
    frame: "#6a3044",
    frameDeep: "#3e1c28",
    title: "#efe6d6",
    paper: "#efe4cc",
    accent: "#c4a15a",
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
        <rect x="36" y="176" width="178" height="34" fill="#24182e"/>
        <ellipse cx="125" cy="198" rx="52" ry="9" fill="#1a1220"/>
        <path d="M78 210 L92 148 Q125 132 158 148 L172 210 Z" fill="#3a2a48"/>
        <path d="M92 156 L108 142 L125 154 L142 142 L158 156 L150 176 L100 176 Z" fill="#2a2034"/>
        <circle cx="125" cy="124" r="18" fill="#d2bea2"/>
        <path d="M108 112 Q125 104 142 112" fill="none" stroke="#8a6a4a" stroke-width="1.4"/>
        <path d="M102 108 L110 90 L125 104 L140 90 L148 108 Z" fill="#c4a15a"/>
        <rect x="108" y="108" width="34" height="5" fill="#8a6a2e"/>
        <rect x="86" y="178" width="78" height="16" rx="1" fill="#5a4324"/>
        <circle cx="125" cy="186" r="6" fill="#c4a15a"/>
      `;
    case "Assassin":
      return `
        <rect x="36" y="78" width="178" height="132" fill="#241c1c"/>
        <path d="M62 210 L80 132 Q125 92 170 132 L188 210 Z" fill="#141010"/>
        <ellipse cx="125" cy="122" rx="20" ry="24" fill="#1a1414"/>
        <path d="M110 120 Q125 112 140 120" fill="none" stroke="#8a4038" stroke-width="2.2"/>
        <path d="M168 88 L182 196 L164 200 L156 94 Z" fill="#d8d0c4"/>
        <path d="M174 92 L180 188" stroke="#8a8074" stroke-width="1"/>
        <rect x="154" y="194" width="34" height="8" rx="1" fill="#6a3030"/>
        <rect x="167" y="202" width="8" height="14" fill="#3a2a22"/>
        <path d="M78 168 Q96 150 112 168" fill="none" stroke="#3a2c2c" stroke-width="3"/>
      `;
    case "Captain":
      return `
        <rect x="36" y="78" width="178" height="132" fill="#1a3044"/>
        <path d="M36 168 Q125 148 214 168 L214 210 L36 210 Z" fill="#122838"/>
        <circle cx="125" cy="128" r="38" fill="#163044" stroke="#c4a15a" stroke-width="4"/>
        <circle cx="125" cy="128" r="8" fill="#c4a15a"/>
        <path d="M125 92 V164 M89 128 H161 M100 103 L150 153 M150 103 L100 153" stroke="#c4a15a" stroke-width="3"/>
        <path d="M54 186 Q125 166 196 186" fill="none" stroke="#8aa4b8" stroke-width="2"/>
        <path d="M68 198 H182" stroke="#6a8498" stroke-width="1.5"/>
        <rect x="112" y="176" width="26" height="8" fill="#8a7340"/>
      `;
    case "Ambassador":
      return `
        <rect x="36" y="78" width="178" height="132" fill="#1e3228"/>
        <rect x="68" y="94" width="114" height="82" rx="2" fill="#efe4cc"/>
        <path d="M68 94 L125 140 L182 94" fill="#e4d6b8"/>
        <path d="M68 94 L125 140 L182 94" fill="none" stroke="#2c4a38" stroke-width="2"/>
        <circle cx="125" cy="152" r="14" fill="#8a3030"/>
        <circle cx="125" cy="152" r="6" fill="#c4a15a"/>
        <rect x="58" y="186" width="134" height="12" fill="#3d5a46"/>
        <rect x="84" y="190" width="82" height="3" fill="#c4a15a"/>
      `;
    case "Contessa":
      return `
        <rect x="36" y="78" width="178" height="132" fill="#3e2030"/>
        <path d="M125 88 L176 112 L176 158 Q125 204 74 158 L74 112 Z" fill="#efe4cc" stroke="#c4a15a" stroke-width="3"/>
        <path d="M125 114 C114 132 104 136 104 152 C104 166 125 178 125 178 C125 178 146 166 146 152 C146 136 136 132 125 114 Z" fill="#8a3048"/>
        <circle cx="125" cy="150" r="4" fill="#c4a15a"/>
        <path d="M96 118 H154" stroke="#c4a15a" stroke-width="1.4" opacity="0.7"/>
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
      <text x="28" y="229" class="card-type" fill="${spec.title}">Influence · ${esc(spec.type)}</text>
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
