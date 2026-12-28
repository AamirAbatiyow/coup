import { ROLES } from "./roles.js";

function patternNodes(pattern, ink) {
  const nodes = [];
  if (pattern === "bars") {
    for (const y of [18, 28, 38]) {
      nodes.push(`<rect x="14" y="${y}" width="36" height="4" fill="${ink}"/>`);
    }
  } else if (pattern === "hatch") {
    for (const x of [-8, 4, 16, 28, 40]) {
      nodes.push(
        `<path d="M${x} 56 L${x + 28} 8" stroke="${ink}" stroke-width="3" fill="none"/>`,
      );
    }
  } else if (pattern === "checker") {
    for (let row = 0; row < 4; row++) {
      for (let col = 0; col < 4; col++) {
        if ((row + col) % 2 === 0) {
          nodes.push(
            `<rect x="${16 + col * 8}" y="${16 + row * 8}" width="8" height="8" fill="${ink}"/>`,
          );
        }
      }
    }
  } else if (pattern === "dots") {
    for (const [cx, cy] of [
      [24, 24],
      [40, 24],
      [32, 32],
      [24, 40],
      [40, 40],
    ]) {
      nodes.push(`<circle cx="${cx}" cy="${cy}" r="3.2" fill="${ink}"/>`);
    }
  } else if (pattern === "stripes") {
    for (const x of [20, 28, 36, 44]) {
      nodes.push(`<rect x="${x}" y="14" width="4" height="36" fill="${ink}"/>`);
    }
  }
  return nodes.join("");
}

function shapeNode(shape, fill, ink) {
  const stroke = `stroke="${ink}" stroke-width="3" fill="${fill}"`;
  if (shape === "hexagon") {
    return `<polygon points="32,6 54,18 54,46 32,58 10,46 10,18" ${stroke}/>`;
  }
  if (shape === "diamond") {
    return `<polygon points="32,5 59,32 32,59 5,32" ${stroke}/>`;
  }
  if (shape === "square") {
    return `<rect x="10" y="10" width="44" height="44" ${stroke}/>`;
  }
  if (shape === "circle") {
    return `<circle cx="32" cy="32" r="24" ${stroke}/>`;
  }
  return `<path d="M32 6 L54 16 V34 C54 48 32 58 32 58 C32 58 10 48 10 34 V16 Z" ${stroke}/>`;
}

export function roleMarkSvg(character, size = 56) {
  const role = ROLES[character];
  if (!role) {
    return "";
  }
  return `<svg class="role-mark" width="${size}" height="${size}" viewBox="0 0 64 64" aria-hidden="true" focusable="false">
    ${shapeNode(role.shape, role.fill, role.ink)}
    ${patternNodes(role.pattern, role.ink)}
  </svg>`;
}

export function cardBackSvg(sizeW = 72, sizeH = 100) {
  return `<svg class="card-back-art" width="${sizeW}" height="${sizeH}" viewBox="0 0 72 100" aria-hidden="true" focusable="false">
    <rect x="1.5" y="1.5" width="69" height="97" fill="#143328" stroke="#F4EFE4" stroke-width="3"/>
    <rect x="8" y="8" width="56" height="84" fill="none" stroke="#E8C547" stroke-width="2"/>
    <polygon points="36,22 50,36 36,50 22,36" fill="#E8C547" stroke="#121212" stroke-width="2"/>
    <polygon points="36,50 50,64 36,78 22,64" fill="none" stroke="#E8C547" stroke-width="2"/>
    <text x="36" y="92" text-anchor="middle" fill="#F4EFE4" font-size="9" font-family="Liberation Sans, sans-serif">COURT</text>
  </svg>`;
}

export function coinSvg(count) {
  return `<span class="coin-stack" aria-label="${count} coins">
    <svg width="28" height="28" viewBox="0 0 28 28" aria-hidden="true" focusable="false">
      <circle cx="14" cy="14" r="12" fill="#E8C547" stroke="#121212" stroke-width="2"/>
      <circle cx="14" cy="14" r="7" fill="none" stroke="#121212" stroke-width="2"/>
    </svg>
    <strong>${count}</strong>
  </span>`;
}
