/**
 * Self-contained DOM/CSS auditor. Playwright serializes this function into the
 * page, so every helper must live inside this closure and must not import.
 */
function runInPageAudit(input) {
  const findings = [];
  const seen = new Set();

  const add = (
    rule,
    message,
    selector,
    detail,
  ) => {
    const key = `${rule}|${selector ?? ""}|${message}`;
    if (seen.has(key)) return;
    seen.add(key);
    const finding = { rule, severity: "fail", message };
    if (selector) finding.selector = selector;
    if (detail) finding.detail = detail;
    findings.push(finding);
  };

  const cssPath = (el) => {
    if (el.id) return `#${el.id}`;
    const parts = [];
    let node = el;
    while (node && parts.length < 4) {
      const tag = node.tagName.toLowerCase();
      const cls = Array.from(node.classList).slice(0, 2).join(".");
      parts.unshift(cls ? `${tag}.${cls}` : tag);
      node = node.parentElement;
    }
    return parts.join(" > ");
  };

  const isVisible = (el) => {
    const style = getComputedStyle(el);
    if (style.display === "none" || style.visibility === "hidden") return false;
    if (Number(style.opacity) === 0) return false;
    const rect = el.getBoundingClientRect();
    return rect.width > 0 && rect.height > 0;
  };

  const parseRgb = (
    value,
  ) => {
    const raw = value.trim().toLowerCase();
    if (!raw || raw === "transparent") return { r: 0, g: 0, b: 0, a: 0 };
    const rgb = raw.match(
      /^rgba?\(\s*([\d.]+)\s*,\s*([\d.]+)\s*,\s*([\d.]+)(?:\s*,\s*([\d.]+))?\s*\)$/,
    );
    if (rgb) {
      return {
        r: Number(rgb[1]),
        g: Number(rgb[2]),
        b: Number(rgb[3]),
        a: rgb[4] === undefined ? 1 : Number(rgb[4]),
      };
    }
    const hex = raw.match(/^#([0-9a-f]{3,8})$/);
    if (hex) {
      const h = hex[1];
      if (h.length === 3) {
        return {
          r: parseInt(h[0] + h[0], 16),
          g: parseInt(h[1] + h[1], 16),
          b: parseInt(h[2] + h[2], 16),
          a: 1,
        };
      }
      if (h.length === 6 || h.length === 8) {
        return {
          r: parseInt(h.slice(0, 2), 16),
          g: parseInt(h.slice(2, 4), 16),
          b: parseInt(h.slice(4, 6), 16),
          a: h.length === 8 ? parseInt(h.slice(6, 8), 16) / 255 : 1,
        };
      }
    }
    return null;
  };

  const channel = (c) => {
    const s = c / 255;
    return s <= 0.04045 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  };

  const luminance = (r, g, b) =>
    0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b);

  const contrastRatio = (
    a,
    b,
  ) => {
    const l1 = luminance(a.r, a.g, a.b);
    const l2 = luminance(b.r, b.g, b.b);
    const lighter = Math.max(l1, l2);
    const darker = Math.min(l1, l2);
    return (lighter + 0.05) / (darker + 0.05);
  };

  const composite = (
    fg,
    bg,
  ) => ({
    r: fg.r * fg.a + bg.r * (1 - fg.a),
    g: fg.g * fg.a + bg.g * (1 - fg.a),
    b: fg.b * fg.a + bg.b * (1 - fg.a),
  });

  const rgbToHsl = (
    r,
    g,
    b,
  ) => {
    const rn = r / 255;
    const gn = g / 255;
    const bn = b / 255;
    const max = Math.max(rn, gn, bn);
    const min = Math.min(rn, gn, bn);
    const l = (max + min) / 2;
    const d = max - min;
    if (d === 0) return { h: 0, s: 0, l };
    const s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
    let h = 0;
    if (max === rn) h = ((gn - bn) / d + (gn < bn ? 6 : 0)) / 6;
    else if (max === gn) h = ((bn - rn) / d + 2) / 6;
    else h = ((rn - gn) / d + 4) / 6;
    return { h: h * 360, s, l };
  };

  const extractColors = (value) => {
    const colors = [];
    const rgbRe =
      /rgba?\(\s*([\d.]+)\s*,\s*([\d.]+)\s*,\s*([\d.]+)(?:\s*,\s*[\d.]+)?\s*\)/gi;
    let match;
    while ((match = rgbRe.exec(value))) {
      colors.push({
        r: Number(match[1]),
        g: Number(match[2]),
        b: Number(match[3]),
      });
    }
    const hexRe = /#([0-9a-f]{3,8})\b/gi;
    while ((match = hexRe.exec(value))) {
      const parsed = parseRgb(`#${match[1]}`);
      if (parsed) colors.push(parsed);
    }
    return colors;
  };

  const isNeonHue = (h, s, l) => {
    if (s < 0.55 || l < 0.38 || l > 0.78) return false;
    const purple = h >= 255 && h <= 310;
    const cyan = h >= 165 && h <= 200;
    const magenta = h >= 300 && h <= 335;
    return purple || cyan || magenta;
  };

  const isAiSlopGradient = (image) => {
    if (!/gradient/i.test(image) || image === "none") return false;
    const colors = extractColors(image);
    const neon = colors.filter((c) => {
      const hsl = rgbToHsl(c.r, c.g, c.b);
      return isNeonHue(hsl.h, hsl.s, hsl.l);
    });
    if (neon.length >= 2) return true;
    const hues = neon.map((c) => rgbToHsl(c.r, c.g, c.b).h);
    const hasPurple = hues.some((h) => h >= 255 && h <= 310);
    const hasCyan = hues.some((h) => h >= 165 && h <= 200);
    return hasPurple && hasCyan;
  };

  const effectiveBackground = (
    el,
  ) => {
    let node = el;
    let stacked = { r: 255, g: 255, b: 255 };
    const layers = [];
    while (node) {
      const bg = parseRgb(getComputedStyle(node).backgroundColor);
      if (bg && bg.a > 0) layers.push(bg);
      node = node.parentElement;
    }
    for (let i = layers.length - 1; i >= 0; i--) {
      stacked = composite(layers[i], stacked);
    }
    return stacked;
  };

  const emojiRe = /\p{Extended_Pictographic}/u;

  const viewportWidth = window.innerWidth;
  const viewportHeight = window.innerHeight;
  const scrollWidth = Math.max(
    document.documentElement.scrollWidth,
    document.body?.scrollWidth ?? 0,
  );

  if (scrollWidth > viewportWidth + 1) {
    add(
      "horizontal-overflow",
      `Document scrollWidth ${scrollWidth}px exceeds viewport ${viewportWidth}px`,
      "html",
      { scrollWidth, viewportWidth },
    );
  }

  const all = Array.from(document.querySelectorAll("body *"));
  for (const el of all) {
    if (!isVisible(el)) continue;
    const rect = el.getBoundingClientRect();
    if (rect.right > viewportWidth + 2 && rect.left < viewportWidth) {
      const overflowX = getComputedStyle(el).overflowX;
      if (overflowX !== "auto" && overflowX !== "scroll") {
        add(
          "horizontal-overflow",
          `Element extends past the right edge of the viewport`,
          cssPath(el),
          { right: Math.round(rect.right), viewportWidth },
        );
      }
    }
  }

  const buttons = Array.from(
    document.querySelectorAll("button, [role='button'], input[type='submit']"),
  );
  for (const el of buttons) {
    if (!isVisible(el)) continue;
    const htmlEl = el;
    const rect = htmlEl.getBoundingClientRect();
    const style = getComputedStyle(htmlEl);
    const clippedText =
      htmlEl.scrollWidth > htmlEl.clientWidth + 1 ||
      htmlEl.scrollHeight > htmlEl.clientHeight + 1;
    const overflowHidden =
      style.overflow === "hidden" ||
      style.overflowX === "hidden" ||
      style.overflowY === "hidden" ||
      style.textOverflow === "ellipsis";
    if (clippedText && (overflowHidden || htmlEl.clientWidth < 8)) {
      add(
        "clipped-button",
        `Button content is clipped (${htmlEl.scrollWidth}x${htmlEl.scrollHeight} inside ${htmlEl.clientWidth}x${htmlEl.clientHeight})`,
        cssPath(el),
        {
          scrollWidth: htmlEl.scrollWidth,
          clientWidth: htmlEl.clientWidth,
        },
      );
    }
    const offscreen =
      rect.right < 0 ||
      rect.bottom < 0 ||
      rect.left > viewportWidth ||
      rect.top > viewportHeight;
    const partial =
      rect.left < -1 ||
      rect.top < -1 ||
      rect.right > viewportWidth + 1 ||
      rect.bottom > viewportHeight + 1;
    if (!offscreen && partial && rect.width > 0 && rect.height > 0) {
      add(
        "clipped-button",
        "Button is partially outside the viewport",
        cssPath(el),
        {
          left: Math.round(rect.left),
          right: Math.round(rect.right),
          top: Math.round(rect.top),
          bottom: Math.round(rect.bottom),
        },
      );
    }
  }

  let textSampleCount = 0;
  const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  let textNode = walker.nextNode();
  while (textNode) {
    const text = textNode.textContent?.replace(/\s+/g, " ").trim() ?? "";
    const parent = textNode.parentElement;
    if (text && parent && isVisible(parent) && text.length >= 2) {
      const style = getComputedStyle(parent);
      const fg = parseRgb(style.color);
      if (fg && fg.a > 0) {
        textSampleCount += 1;
        const bg = effectiveBackground(parent);
        const composed = composite(fg, bg);
        const ratio = contrastRatio(composed, bg);
        const fontSize = parseFloat(style.fontSize) || 16;
        const weight = Number(style.fontWeight) || 400;
        const large = fontSize >= 24 || (fontSize >= 18.66 && weight >= 700);
        const min = large ? input.contrastLarge : input.contrastNormal;
        if (ratio + 0.05 < min) {
          add(
            "unreadable-contrast",
            `Contrast ${ratio.toFixed(2)}:1 is below WCAG AA ${min}:1`,
            cssPath(parent),
            {
              ratio: Number(ratio.toFixed(2)),
              required: min,
              sample: text.slice(0, 80),
            },
          );
        }
      }
    }
    textNode = walker.nextNode();
  }

  const iconish = Array.from(
    document.querySelectorAll(
      "button, [role='button'], [role='img'], nav, h1, h2, h3, .icon, [class*='icon'], [aria-hidden='true']",
    ),
  );
  for (const el of iconish) {
    if (!isVisible(el)) continue;
    const text = (el.textContent ?? "").trim();
    if (text && emojiRe.test(text)) {
      add(
        "emoji-ui-icon",
        `Emoji used as a UI icon or control label: ${text.slice(0, 40)}`,
        cssPath(el),
      );
    }
  }
  for (const el of buttons) {
    if (!isVisible(el)) continue;
    const text = (el.textContent ?? "").trim();
    if (text && emojiRe.test(text) && text.replace(emojiRe, "").trim().length <= 2) {
      add(
        "emoji-ui-icon",
        `Control relies on emoji instead of a drawn icon or word: ${text}`,
        cssPath(el),
      );
    }
  }

  for (const el of all) {
    if (!isVisible(el)) continue;
    const style = getComputedStyle(el);
    const image = `${style.backgroundImage} ${style.background}`;
    if (isAiSlopGradient(image)) {
      add(
        "neon-gradient",
        "Generic AI-slop purple/cyan neon gradient detected",
        cssPath(el),
        { backgroundImage: style.backgroundImage.slice(0, 160) },
      );
    }
    const shadow = style.boxShadow;
    if (shadow && shadow !== "none") {
      const colors = extractColors(shadow);
      const neonGlow = colors.some((c) => {
        const hsl = rgbToHsl(c.r, c.g, c.b);
        return isNeonHue(hsl.h, hsl.s, hsl.l);
      });
      if (neonGlow && /gradient/i.test(image) === false) {
        const blur = shadow.match(/(\d+)px/g);
        if (blur && blur.some((v) => Number.parseInt(v, 10) >= 12)) {
          add(
            "neon-gradient",
            "Neon purple/cyan glow shadow typical of generic AI UI",
            cssPath(el),
            { boxShadow: shadow.slice(0, 160) },
          );
        }
      }
    }
  }

  let pillCount = 0;
  const pillSelectors = [];
  for (const el of all) {
    if (!isVisible(el)) continue;
    const rect = el.getBoundingClientRect();
    if (rect.height < 14 || rect.height > 48 || rect.width < rect.height) continue;
    const style = getComputedStyle(el);
    const radii = [
      style.borderTopLeftRadius,
      style.borderTopRightRadius,
      style.borderBottomLeftRadius,
      style.borderBottomRightRadius,
    ].map((v) => parseFloat(v) || 0);
    const minRadius = Math.min(...radii);
    const pillLike = minRadius >= rect.height / 2 - 1 || minRadius >= 999;
    if (!pillLike) continue;
    pillCount += 1;
    pillSelectors.push(cssPath(el));
    const floating =
      style.position === "fixed" ||
      style.position === "sticky" ||
      (style.position === "absolute" && Number.parseFloat(style.zIndex || "0") >= 1);
    if (floating && pillCount <= 3) {
      add(
        "excessive-floating-pills",
        "Floating pill chip overlays the play surface",
        cssPath(el),
      );
    }
  }
  if (pillCount >= input.pillFailThreshold) {
    add(
      "excessive-floating-pills",
      `${pillCount} pill-shaped chips is excessive for a tabletop UI`,
      pillSelectors[0],
      { pillCount, threshold: input.pillFailThreshold },
    );
  }

  const tableSurface = document.querySelector(
    "[data-region='table'], [data-table], #table, .table-surface, .play-surface, [data-region='arena']",
  );
  const opponents = Array.from(
    document.querySelectorAll(
      "[data-seat='opponent'], [data-region='opponents'], .opponent, .opponents, #opponents",
    ),
  ).filter(isVisible);
  const selfSeat = document.querySelector(
    "[data-seat='self'], [data-region='hand'], [data-region='self'], .self-hand, #hand, .your-hand",
  );
  const youMarked = Array.from(document.querySelectorAll(".you, [data-you='true']")).find(
    isVisible,
  );

  const hasTableSurface = Boolean(tableSurface && isVisible(tableSurface));
  let opponentAboveSelf = false;
  let selfInLowerHalf = false;

  const selfEl =
    (selfSeat && isVisible(selfSeat) ? selfSeat : null) ?? youMarked ?? null;
  if (selfEl) {
    const selfRect = selfEl.getBoundingClientRect();
    selfInLowerHalf = selfRect.top >= viewportHeight * 0.42;
    const opponentRects = opponents.map((el) => el.getBoundingClientRect());
    if (opponentRects.length > 0) {
      opponentAboveSelf = opponentRects.every(
        (rect) => rect.bottom <= selfRect.top + 8,
      );
    } else {
      const playerItems = Array.from(
        document.querySelectorAll("#players li, [data-player]"),
      ).filter(isVisible);
      const others = playerItems.filter((el) => el !== selfEl && !el.classList.contains("you"));
      if (others.length > 0) {
        opponentAboveSelf = others.every(
          (el) => el.getBoundingClientRect().bottom <= selfRect.top + 8,
        );
      }
    }
  }

  if (input.requireTableHierarchy) {
    const stackedDocument =
      Boolean(document.querySelector("#players")) &&
      Boolean(document.querySelector("#your-cards")) &&
      Boolean(document.querySelector("#choices")) &&
      !hasTableSurface;
    const geometricTable = hasTableSurface && opponentAboveSelf && selfInLowerHalf;
    const markedTable =
      hasTableSurface &&
      (opponents.length > 0 || Boolean(selfSeat)) &&
      (selfInLowerHalf || Boolean(selfSeat));
    if (stackedDocument || !(geometricTable || markedTable)) {
      add(
        "missing-first-person-table-hierarchy",
        "Game view lacks a first-person table: opponents across the felt, local hand in the near field, shared surface",
        "body",
        {
          hasTableSurface,
          opponentAboveSelf,
          selfInLowerHalf,
          stackedDocument,
        },
      );
    }
  }

  return {
    findings,
    metrics: {
      viewportWidth,
      viewportHeight,
      scrollWidth,
      buttonCount: buttons.filter(isVisible).length,
      pillCount,
      textSampleCount,
      hasTableSurface,
      opponentAboveSelf,
      selfInLowerHalf,
    },
  };
}
