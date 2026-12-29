import { cardBackHtml, cardFaceHtml } from "./cards.js";

const layerId = "court-flight";
const cueId = "table-cue";

let queue = Promise.resolve();
let cueTimer = 0;

function reducedMotion() {
  return window.matchMedia("(prefers-reduced-motion: reduce)").matches;
}

function boardRect() {
  return document.getElementById("game")?.getBoundingClientRect() ?? null;
}

function rectOf(node) {
  if (!node) return null;
  const box = node.getBoundingClientRect();
  if (box.width < 2 || box.height < 2) return null;
  return box;
}

function courtRect() {
  return rectOf(document.getElementById("court-stack"));
}

function seatRect(playerId, youId) {
  if (playerId === youId) {
    return rectOf(document.querySelector("#hand .card") || document.getElementById("hand"));
  }
  const seat = document.querySelector(`[data-player-id="${CSS.escape(playerId)}"]`);
  return rectOf(seat?.querySelector(".opp-cards .card") || seat);
}

function wait(ms) {
  return new Promise((resolve) => {
    window.setTimeout(resolve, ms);
  });
}

function showCue(text) {
  const cue = document.getElementById(cueId);
  if (!cue) return;
  cue.hidden = false;
  cue.textContent = text;
  window.clearTimeout(cueTimer);
  cueTimer = window.setTimeout(() => {
    cue.hidden = true;
  }, 2400);
}

function makeFlyer({ faceDown, character, compact }) {
  const node = document.createElement("div");
  node.className = "card court-flyer";
  node.innerHTML = faceDown ? cardBackHtml() : cardFaceHtml(character, { compact });
  return node;
}

function place(node, box, board) {
  node.style.width = `${box.width}px`;
  node.style.height = `${box.height}px`;
  node.style.left = `${box.left - board.left}px`;
  node.style.top = `${box.top - board.top}px`;
}

async function flyCard({ from, to, faceDown, character, compact, duration, flipToBack }) {
  const layer = document.getElementById(layerId);
  const board = boardRect();
  if (!layer || !board || !from || !to) return;
  const node = makeFlyer({ faceDown, character, compact });
  place(node, from, board);
  layer.append(node);
  const dx = to.left + to.width / 2 - (from.left + from.width / 2);
  const dy = to.top + to.height / 2 - (from.top + from.height / 2);
  const scale = Math.max(0.42, Math.min(1.15, to.width / Math.max(from.width, 1)));
  const animation = node.animate(
    [
      { transform: "translate(0, 0) rotate(0deg) scale(1)", opacity: 1 },
      {
        transform: `translate(${dx}px, ${dy}px) rotate(${dx >= 0 ? 10 : -10}deg) scale(${scale})`,
        opacity: 1,
      },
    ],
    { duration, easing: "cubic-bezier(0.2, 0.8, 0.2, 1)", fill: "forwards" },
  );
  if (flipToBack) {
    window.setTimeout(() => {
      node.innerHTML = cardBackHtml();
    }, Math.round(duration * 0.45));
  }
  try {
    await animation.finished;
  } catch {
  }
  node.remove();
}

async function shuffleCourt(play) {
  const stack = document.getElementById("court-stack");
  play("shuffle");
  if (!stack || reducedMotion()) {
    await wait(reducedMotion() ? 80 : 280);
    return;
  }
  stack.classList.add("shuffling");
  await wait(340);
  stack.classList.remove("shuffling");
}

function playerName(snapshot, id) {
  return snapshot?.players.find((player) => player.id === id)?.name || "A player";
}

function titleRole(role) {
  if (!role) return "a card";
  return role.charAt(0).toUpperCase() + role.slice(1);
}

async function playProveShuffle(event, ctx) {
  const role = titleRole(event.role);
  const who = event.playerId === ctx.youId ? "You" : playerName(ctx.snapshot, event.playerId);
  const cue =
    event.playerId === ctx.youId
      ? `You proved ${role}. Replacement dealt.`
      : `${who} proved ${role}. Replacement dealt.`;
  showCue(cue);
  ctx.play("reveal");
  if (reducedMotion()) {
    ctx.play("slide");
    await shuffleCourt(ctx.play);
    ctx.play("deal");
    ctx.onLanded?.(event);
    return;
  }
  const from =
    event.playerId === ctx.youId
      ? ctx.anchors.proveCard || seatRect(event.playerId, ctx.youId)
      : ctx.anchors.seats[event.playerId] || seatRect(event.playerId, ctx.youId);
  const court = courtRect() || ctx.anchors.court;
  const hold = makeFlyer({
    faceDown: false,
    character: role,
    compact: event.playerId !== ctx.youId,
  });
  const layer = document.getElementById(layerId);
  const board = boardRect();
  if (layer && board && from) {
    place(hold, from, board);
    hold.classList.add("proving");
    layer.append(hold);
    await wait(420);
    hold.remove();
  } else {
    await wait(180);
  }
  ctx.play("slide");
  await flyCard({
    from: from || court,
    to: court,
    faceDown: false,
    character: role,
    compact: true,
    duration: 300,
    flipToBack: true,
  });
  await shuffleCourt(ctx.play);
  ctx.play("deal");
  const dest =
    event.playerId === ctx.youId
      ? ctx.anchors.replacement || seatRect(event.playerId, ctx.youId)
      : seatRect(event.playerId, ctx.youId);
  const replacementFace =
    event.playerId === ctx.youId ? ctx.replacementRole : null;
  await flyCard({
    from: court,
    to: dest || court,
    faceDown: !replacementFace,
    character: replacementFace,
    compact: event.playerId !== ctx.youId,
    duration: 280,
  });
  ctx.onLanded?.(event);
}

async function playExchangeDraw(event, ctx) {
  const who = event.playerId === ctx.youId ? "You" : playerName(ctx.snapshot, event.playerId);
  showCue(
    event.playerId === ctx.youId
      ? "You drew 2 cards from the Court."
      : `${who} drew 2 cards from the Court.`,
  );
  const court = courtRect() || ctx.anchors.court;
  const dest =
    event.playerId === ctx.youId
      ? rectOf(document.querySelector("#exchange-pool .card") || document.getElementById("exchange")) ||
        seatRect(event.playerId, ctx.youId)
      : seatRect(event.playerId, ctx.youId);
  ctx.play("deal");
  if (reducedMotion()) {
    ctx.onLanded?.(event);
    return;
  }
  await Promise.all([
    flyCard({
      from: court,
      to: dest,
      faceDown: true,
      compact: true,
      duration: 280,
    }),
    wait(90).then(() =>
      flyCard({
        from: court,
        to: dest,
        faceDown: true,
        compact: true,
        duration: 280,
      }),
    ),
  ]);
  ctx.onLanded?.(event);
}

async function playExchangeReturn(event, ctx) {
  const who = event.playerId === ctx.youId ? "You" : playerName(ctx.snapshot, event.playerId);
  showCue(
    event.playerId === ctx.youId
      ? "You returned 2 cards. Court shuffled."
      : `${who} returned 2 cards. Court shuffled.`,
  );
  const court = courtRect() || ctx.anchors.court;
  const from =
    event.playerId === ctx.youId
      ? ctx.anchors.returnCards?.[0] || seatRect(event.playerId, ctx.youId)
      : ctx.anchors.seats[event.playerId] || seatRect(event.playerId, ctx.youId);
  ctx.play("slide");
  if (!reducedMotion()) {
    await Promise.all([
      flyCard({
        from,
        to: court,
        faceDown: true,
        compact: true,
        duration: 280,
      }),
      wait(80).then(() =>
        flyCard({
          from: ctx.anchors.returnCards?.[1] || from,
          to: court,
          faceDown: true,
          compact: true,
          duration: 280,
        }),
      ),
    ]);
  }
  ctx.onLanded?.(event);
  await shuffleCourt(ctx.play);
}

export function captureCourtAnchors({ proveIndex, prevCards } = {}) {
  const seats = {};
  for (const seat of document.querySelectorAll("#opponents .opponent")) {
    const id = seat.dataset.playerId;
    if (!id) continue;
    seats[id] = rectOf(seat.querySelector(".opp-cards .card") || seat);
  }
  const handCards = [...document.querySelectorAll("#hand .card")];
  const returnNodes = [...document.querySelectorAll("#exchange-return .exchange-card")];
  return {
    court: courtRect(),
    seats,
    proveCard:
      proveIndex != null && handCards[proveIndex] ? rectOf(handCards[proveIndex]) : rectOf(handCards[0]),
    returnCards: returnNodes.map((node) => rectOf(node)).filter(Boolean),
    prevCardIds: (prevCards ?? []).map((card) => card.id),
  };
}

export function replacementAnchor(prevCardIds, nextCards) {
  const next = nextCards ?? [];
  const fresh = next.find((card) => !prevCardIds.includes(card.id));
  if (!fresh) return { rect: rectOf(document.querySelector("#hand .card")), role: null };
  const index = next.findIndex((card) => card.id === fresh.id);
  const node = document.querySelectorAll("#hand .card")[index];
  return {
    rect: rectOf(node) || rectOf(document.querySelector("#hand .card")),
    role: fresh.role ? titleRole(fresh.role) : null,
  };
}

export function playTableEvents(events, ctx) {
  if (!events.length) return queue;
  queue = queue.then(async () => {
    try {
      for (const event of events) {
        if (event.kind === "proveShuffle") await playProveShuffle(event, ctx);
        else if (event.kind === "exchangeDraw") await playExchangeDraw(event, ctx);
        else if (event.kind === "exchangeReturn") await playExchangeReturn(event, ctx);
      }
    } finally {
      ctx.onSettled?.();
    }
  });
  return queue;
}

export function resetCourtMotion() {
  queue = Promise.resolve();
  window.clearTimeout(cueTimer);
  const cue = document.getElementById(cueId);
  if (cue) cue.hidden = true;
  document.getElementById(layerId)?.replaceChildren();
  document.getElementById("court-stack")?.classList.remove("shuffling");
}
