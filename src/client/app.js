import {
  avatarSvg,
  cardBackHtml,
  cardFaceHtml,
  CHARACTERS,
  coinSvg,
  hueFor,
  preloadArt,
} from "./cards.js";
import { isMuted, play, setMuted, unlockAudio } from "./audio.js";
import {
  captureCourtAnchors,
  playTableEvents,
  replacementAnchor,
  resetCourtMotion,
} from "./court.js";

const SESSION_KEY = "coup.session";
const PLAYER_KEY = "coup.player";
const ROOM_KEY = "coup.room";
const NAME_KEY = "coup.name";
const ACTION_ORDER = [
  "income",
  "foreignAid",
  "coup",
  "tax",
  "assassinate",
  "steal",
  "exchange",
];

const els = {
  status: document.getElementById("status"),
  home: document.getElementById("home"),
  lobby: document.getElementById("lobby"),
  game: document.getElementById("game"),
  name: document.getElementById("name"),
  room: document.getElementById("room"),
  homeError: document.getElementById("home-error"),
  lobbyCode: document.getElementById("lobby-code"),
  invite: document.getElementById("invite"),
  lobbyNote: document.getElementById("lobby-note"),
  seatList: document.getElementById("seat-list"),
  lobbySeats: document.getElementById("lobby-seats"),
  lobbyActions: document.getElementById("lobby-actions"),
  roomChip: document.getElementById("room-chip"),
  turnChip: document.getElementById("turn-chip"),
  leaveTop: document.getElementById("leave-top"),
  phaseHeader: document.getElementById("phase-header"),
  phaseKicker: document.getElementById("phase-kicker"),
  meta: document.getElementById("meta"),
  opponents: document.getElementById("opponents"),
  courtStack: document.getElementById("court-stack"),
  courtCount: document.getElementById("court-count"),
  treasuryWell: document.getElementById("treasury-well"),
  treasuryCount: document.getElementById("treasury-count"),
  selfAvatar: document.getElementById("self-avatar"),
  selfName: document.getElementById("self-name"),
  selfCoins: document.getElementById("self-coins"),
  selfCoinIcon: document.getElementById("self-coin-icon"),
  selfRevealed: document.getElementById("self-revealed"),
  hand: document.getElementById("hand"),
  actionTray: document.getElementById("action-tray"),
  targetHint: document.getElementById("target-hint"),
  handPrompt: document.getElementById("hand-prompt"),
  stackRail: document.getElementById("stack-rail"),
  stackChain: document.getElementById("stack-chain"),
  stackList: document.getElementById("stack-list"),
  stackActions: document.getElementById("stack-actions"),
  exchange: document.getElementById("exchange"),
  exchangePrompt: document.getElementById("exchange-prompt"),
  exchangeCount: document.getElementById("exchange-count"),
  exchangePool: document.getElementById("exchange-pool"),
  exchangeKeep: document.getElementById("exchange-keep"),
  exchangeReturn: document.getElementById("exchange-return"),
  exchangeKeepLabel: document.getElementById("exchange-keep-label"),
  exchangeReturnLabel: document.getElementById("exchange-return-label"),
  exchangeConfirm: document.getElementById("exchange-confirm"),
  feed: document.getElementById("feed"),
  logToggle: document.getElementById("log-toggle"),
  rematch: document.getElementById("rematch"),
  gameOver: document.getElementById("game-over"),
  winnerLine: document.getElementById("winner-line"),
  seedLine: document.getElementById("seed-line"),
  bluffRecap: document.getElementById("bluff-recap"),
  phasePass: document.getElementById("phase-pass"),
  mute: document.getElementById("mute"),
  rulesOpen: document.getElementById("rules-open"),
  rulesModal: document.getElementById("rules-modal"),
  rulesClose: document.getElementById("rules-close"),
  rulesRoles: document.getElementById("rules-roles"),
  copyCode: document.getElementById("copy-code"),
  targetArc: document.getElementById("target-arc"),
  targetArcPath: document.getElementById("target-arc-path"),
  targetArcHead: document.getElementById("target-arc-head"),
};

let ws;
let snapshot = null;
let prevSnapshot = null;
let sessionToken = localStorage.getItem(SESSION_KEY) ?? "";
let playerId = localStorage.getItem(PLAYER_KEY) ?? "";
let exchangeKeep = [];
let exchangeOpen = false;
let targeting = null;
let aimedId = null;
let logOpen = false;
let dealtOnce = false;
let seenTableSeq = 0;
let primedTableEvents = false;
let pendingProveIndex = null;
let motionHold = null;
let motionTicket = 0;

function titleRole(role) {
  if (!role) return "";
  return role.charAt(0).toUpperCase() + role.slice(1);
}

function youId() {
  return snapshot?.you?.id ?? playerId ?? null;
}

function isHost() {
  return Boolean(snapshot && youId() && snapshot.hostId === youId() && snapshot.you?.role === "player");
}

function showError(message) {
  els.homeError.hidden = !message;
  els.homeError.textContent = message || "";
  if (message) els.status.textContent = message;
}

function wsUrl() {
  const proto = location.protocol === "https:" ? "wss" : "ws";
  return `${proto}://${location.host}/ws`;
}

async function post(path, body) {
  const response = await fetch(path, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify(body),
  });
  const data = await response.json();
  if (!response.ok) {
    throw new Error(data.error ?? "request failed");
  }
  return data;
}

function remember(data) {
  sessionToken = data.sessionToken ?? "";
  playerId = data.playerId ?? "";
  localStorage.setItem(SESSION_KEY, sessionToken);
  localStorage.setItem(PLAYER_KEY, playerId);
  localStorage.setItem(ROOM_KEY, data.roomCode ?? "");
  localStorage.setItem(NAME_KEY, displayName());
  history.replaceState(null, "", data.joinPath ?? location.pathname);
  connect();
}

function connect() {
  if (!sessionToken) return;
  primedTableEvents = false;
  if (ws && (ws.readyState === WebSocket.OPEN || ws.readyState === WebSocket.CONNECTING)) {
    ws.close();
  }
  ws = new WebSocket(wsUrl());
  ws.addEventListener("open", () => {
    els.status.textContent = "Connected";
    ws.send(JSON.stringify({ type: "hello", sessionToken }));
  });
  ws.addEventListener("message", (event) => {
    onMessage(JSON.parse(event.data));
  });
  ws.addEventListener("close", () => {
    if (!sessionToken) return;
    els.status.textContent = "Disconnected. Retrying…";
    setTimeout(connect, 800);
  });
}

function send(payload) {
  if (!ws || ws.readyState !== WebSocket.OPEN) {
    showError("Not connected yet");
    return;
  }
  ws.send(JSON.stringify(payload));
}

function sendCommand(command) {
  send({ type: "command", commandId: crypto.randomUUID(), command });
}

function onMessage(message) {
  if (message.type === "error") {
    showError(message.message);
    return;
  }
  if (message.type === "welcome" && message.playerId) {
    playerId = message.playerId;
    localStorage.setItem(PLAYER_KEY, playerId);
    if (message.joinPath) history.replaceState(null, "", message.joinPath);
    els.homeError.hidden = true;
    return;
  }
  if (message.type === "snapshot" && message.snapshot) {
    prevSnapshot = snapshot;
    snapshot = message.snapshot;
    if (targeting && snapshot.phaseKind !== "awaitAction") {
      targeting = null;
      aimedId = null;
    }
    const freshEvents = takeFreshTableEvents(snapshot);
    const anchors = captureCourtAnchors({
      proveIndex: pendingProveIndex,
      prevCards: prevSnapshot?.you?.cards ?? [],
    });
    cueFromState(prevSnapshot, snapshot);
    showError("");
    if (freshEvents.length) armMotionHold(freshEvents, prevSnapshot);
    render();
    if (freshEvents.length) {
      const replacement = replacementAnchor(
        anchors.prevCardIds,
        snapshot.you?.cards ?? [],
      );
      anchors.replacement = replacement.rect;
      const ticket = motionTicket;
      playTableEvents(freshEvents, {
        snapshot,
        youId: youId(),
        anchors,
        play,
        replacementRole: replacement.role,
        onLanded: (event) => releaseMotion(event),
        onSettled: () => {
          if (ticket !== motionTicket) return;
          motionHold = null;
          render();
        },
      });
    }
    pendingProveIndex = null;
  }
}

function armMotionHold(events, prev) {
  motionTicket += 1;
  const hold = motionHold ?? {
    deckCount: null,
    hiddenOwnId: null,
    hiddenSeatId: null,
    hideDrawn: false,
  };
  let holdDeck = hold.deckCount != null;
  for (const event of events) {
    if (event.kind === "proveShuffle") {
      if (event.playerId === youId()) {
        const prevIds = new Set((prev?.you?.cards ?? []).map((card) => card.id));
        hold.hiddenOwnId =
          (snapshot.you?.cards ?? []).find((card) => !prevIds.has(card.id))?.id ?? null;
      } else {
        hold.hiddenSeatId = event.playerId;
      }
    } else if (event.kind === "exchangeDraw") {
      hold.hideDrawn = event.playerId === youId();
      holdDeck = true;
    } else if (event.kind === "exchangeReturn") {
      holdDeck = true;
    }
  }
  if (holdDeck) hold.deckCount = prev?.deckCount ?? snapshot.deckCount;
  motionHold = hold;
}

function releaseMotion(event) {
  if (!motionHold) return;
  if (event.kind === "proveShuffle") {
    motionHold.hiddenOwnId = null;
    motionHold.hiddenSeatId = null;
  } else if (event.kind === "exchangeDraw") {
    motionHold.hideDrawn = false;
    motionHold.deckCount = snapshot.deckCount;
  } else if (event.kind === "exchangeReturn") {
    motionHold.deckCount = snapshot.deckCount;
  }
  render();
}

function heldDeckCount() {
  return motionHold?.deckCount ?? snapshot.deckCount;
}

function takeFreshTableEvents(next) {
  const events = next.tableEvents ?? [];
  const maxSeq = events.reduce((max, event) => Math.max(max, event.seq ?? 0), seenTableSeq);
  if (!primedTableEvents) {
    primedTableEvents = true;
    seenTableSeq = maxSeq;
    return [];
  }
  const fresh = events.filter((event) => (event.seq ?? 0) > seenTableSeq);
  seenTableSeq = Math.max(seenTableSeq, maxSeq);
  return fresh;
}

function cueFromState(prev, next) {
  if (!next?.started) return;
  if (!prev?.started) {
    play("deal");
    return;
  }
  const you = next.players.find((p) => p.id === youId());
  const prevYou = prev.players.find((p) => p.id === youId());
  if (you && prevYou && you.coins !== prevYou.coins) play("clink");
  if (next.log.length > prev.log.length) {
    const last = next.log[next.log.length - 1] || "";
    if (/\bcoup/i.test(last) || /\bassassinat/i.test(last)) play("thump");
  }
  if (next.phaseKind !== prev.phaseKind) {
    if (
      next.phaseKind === "awaitActionChallenge" ||
      next.phaseKind === "awaitBlock" ||
      next.phaseKind === "awaitBlockChallenge"
    ) {
      play("chime");
    }
  }
  if (next.phaseKind === "gameOver" && prev.phaseKind !== "gameOver") {
    play("fanfare");
  }
}

function playerName(id) {
  return snapshot?.players.find((p) => p.id === id)?.name || id || "";
}

function phaseKicker(kind) {
  switch (kind) {
    case "awaitAction":
      return "Action";
    case "awaitActionChallenge":
      return "Challenge";
    case "awaitBlock":
      return "Block";
    case "awaitBlockChallenge":
      return "Challenge block";
    case "awaitProve":
      return "Prove";
    case "awaitLoseInfluence":
      return "Influence";
    case "awaitExchange":
      return "Exchange";
    case "gameOver":
      return "Complete";
    default:
      return "Phase";
  }
}

function renderMute() {
  const muted = isMuted();
  els.mute.textContent = muted ? "Muted" : "Sound";
  els.mute.setAttribute("aria-pressed", muted ? "true" : "false");
}

function render() {
  const inRoom = Boolean(snapshot);
  const inGame = Boolean(snapshot?.started);
  els.home.hidden = inRoom;
  els.lobby.hidden = !inRoom || inGame;
  els.game.hidden = !inGame;
  els.leaveTop.hidden = !inRoom;
  els.roomChip.hidden = !inRoom;
  els.turnChip.hidden = !inGame;
  document.body.classList.toggle("in-game", inGame);
  renderMute();

  if (!inRoom) {
    hideArc();
    return;
  }

  els.roomChip.textContent = `Room ${snapshot.roomCode}`;

  if (!inGame) {
    renderLobby();
    hideArc();
    return;
  }
  renderGame();
}

function fillAvatar(node, id, name) {
  node.innerHTML = avatarSvg(name, hueFor(id));
}

function makeCard({ character, faceDown, extraClass, onClick, pressed, compact, dealing, cardId, origin }) {
  const btn = document.createElement(onClick ? "button" : "div");
  if (onClick) btn.type = "button";
  btn.className = `card${extraClass ? ` ${extraClass}` : ""}${dealing ? " dealing" : ""}`;
  btn.innerHTML = faceDown ? cardBackHtml() : cardFaceHtml(character, { compact });
  if (pressed != null) btn.setAttribute("aria-pressed", pressed ? "true" : "false");
  if (cardId) btn.dataset.cardId = cardId;
  if (origin) btn.dataset.origin = origin;
  if (onClick) {
    btn.addEventListener("click", () => {
      play("flick");
      onClick();
    });
  }
  return btn;
}

function exchangeCards() {
  const hand = snapshot.you?.cards ?? [];
  const drawn = motionHold?.hideDrawn ? [] : (snapshot.you?.exchangeDrawn ?? []);
  return [
    ...hand.map((card) => ({ ...card, origin: "hand" })),
    ...drawn.map((card) => ({ ...card, origin: "court" })),
  ];
}

function resetExchangeChoice() {
  exchangeKeep = [];
  exchangeOpen = false;
}

function keeping(cardId) {
  return exchangeKeep.includes(cardId);
}

function keepWord(count) {
  return count === 1 ? "card" : "cards";
}

function exchangeEmpty(text) {
  const note = document.createElement("p");
  note.className = "exchange-empty";
  note.textContent = text;
  return note;
}

function renderExchangeCard(card, kept) {
  const wrap = document.createElement("div");
  wrap.className = "exchange-slot";
  const node = makeCard({
    character: titleRole(card.role),
    extraClass: `exchange-card ${kept ? "keep" : "return"}`,
    pressed: kept,
    compact: true,
    cardId: card.id,
    origin: card.origin,
    onClick: () => chooseExchangeCard(card.id),
  });
  const mark = document.createElement("span");
  mark.className = "exchange-mark";
  mark.textContent = kept ? "Keep" : "Return";
  node.append(mark);
  const origin = document.createElement("span");
  origin.className = "exchange-origin";
  origin.textContent = card.origin === "hand" ? "In hand" : "Drawn";
  wrap.append(node, origin);
  return wrap;
}

function chooseExchangeCard(cardId) {
  const keepCount = snapshot.you.cards.length;
  const keptAt = exchangeKeep.indexOf(cardId);
  if (keptAt >= 0) {
    exchangeKeep.splice(keptAt, 1);
    renderChoices();
    return;
  }
  if (exchangeKeep.length >= keepCount) {
    exchangeKeep.shift();
  }
  exchangeKeep.push(cardId);
  renderChoices();
}

function renderLobby() {
  els.lobbyCode.textContent = snapshot.roomCode;
  const inviteUrl = `${location.origin}${snapshot.joinPath}`;
  els.invite.href = inviteUrl;
  els.invite.textContent = inviteUrl;
  els.lobbyNote.textContent =
    snapshot.players.length === 2
      ? "Two-player table: the starting player begins with 1 coin."
      : "Need 2–6 seats. Hidden cards stay hidden.";

  const seats = [...snapshot.players];
  while (seats.length < 2) seats.push(null);
  els.lobbySeats.replaceChildren(
    ...seats.map((seat) => {
      const wrap = document.createElement("div");
      wrap.className = `lobby-seat${seat ? "" : " empty"}`;
      const avatar = document.createElement("div");
      avatar.className = "avatar";
      if (seat) fillAvatar(avatar, seat.id, seat.name);
      else avatar.innerHTML = `<div class="empty-seat">+</div>`;
      const name = document.createElement("div");
      name.className = "seat-name";
      name.textContent = seat ? seat.name : "Open seat";
      wrap.append(avatar, name);
      return wrap;
    }),
  );

  els.seatList.replaceChildren(
    ...snapshot.players.map((seat) => {
      const li = document.createElement("li");
      const bits = [seat.name];
      if (seat.host) bits.push("host");
      if (seat.bot) bits.push("bot");
      if (!seat.connected && !seat.bot) bits.push("disconnected");
      if (seat.id === youId()) bits.push("you");
      const label = document.createElement("span");
      label.textContent = bits.join(" · ");
      li.append(label);
      if (seat.bot && isHost()) {
        const remove = document.createElement("button");
        remove.type = "button";
        remove.className = "secondary";
        remove.textContent = "Remove Bot";
        remove.addEventListener("click", () => send({ type: "removeBot", botId: seat.id }));
        li.append(remove);
      }
      return li;
    }),
  );

  els.lobbyActions.replaceChildren();
  if (isHost()) {
    const addBot = document.createElement("button");
    addBot.type = "button";
    addBot.id = "add-bot";
    addBot.textContent = "Add Bot";
    addBot.disabled = snapshot.players.length >= 6;
    addBot.addEventListener("click", () => send({ type: "addBot" }));
    els.lobbyActions.append(addBot);

    const start = document.createElement("button");
    start.type = "button";
    start.id = "start-game";
    start.textContent = "Start Game";
    start.disabled = snapshot.players.length < 2;
    start.addEventListener("click", () => send({ type: "start" }));
    els.lobbyActions.append(start);
  }
  const leave = document.createElement("button");
  leave.type = "button";
  leave.className = "secondary";
  leave.textContent = "Leave";
  leave.addEventListener("click", leaveTable);
  els.lobbyActions.append(leave);
  els.status.textContent = "Connected";
}

function leaveTable() {
  sessionToken = "";
  playerId = "";
  localStorage.removeItem(SESSION_KEY);
  localStorage.removeItem(PLAYER_KEY);
  localStorage.removeItem(ROOM_KEY);
  snapshot = null;
  prevSnapshot = null;
  targeting = null;
  dealtOnce = false;
  seenTableSeq = 0;
  primedTableEvents = false;
  pendingProveIndex = null;
  motionHold = null;
  motionTicket += 1;
  resetCourtMotion();
  if (ws) {
    ws.close();
    ws = null;
  }
  history.replaceState(null, "", "/");
  els.status.textContent = "Create or join a room.";
  render();
}

function renderGame() {
  const you = snapshot.players.find((p) => p.id === youId());
  els.phaseHeader.textContent = snapshot.phaseLabel;
  els.phaseKicker.textContent = phaseKicker(snapshot.phaseKind);
  els.turnChip.textContent = `Turn ${snapshot.turn}`;
  els.meta.textContent = `Court ${heldDeckCount()} · Treasury ${snapshot.treasury}${
    snapshot.players.length === 2 ? " · 2-player coins" : ""
  }`;

  renderPiles();
  renderOpponents();
  renderSelf(you);
  renderStack();
  renderChoices();
  renderLog();
  els.game.classList.toggle("log-open", logOpen);

  const over = snapshot.phaseKind === "gameOver";
  els.game.classList.toggle("game-ended", over);
  els.gameOver.hidden = !over;
  if (over) {
    els.winnerLine.textContent = `${playerName(snapshot.winnerId)} wins`;
    els.seedLine.textContent = isHost() ? "" : "Waiting for the host to rematch.";
    els.rematch.hidden = !isHost();
    const recap = snapshot.log.filter((line) =>
      /challenge|block|prove|concede|reveals/i.test(line),
    );
    els.bluffRecap.replaceChildren(
      ...(recap.length > 0 ? recap : ["No challenges or blocks this game."]).map((line) => {
        const item = document.createElement("li");
        item.textContent = line;
        return item;
      }),
    );
  }
  els.status.textContent = "Connected";
  requestAnimationFrame(updateArc);
}

function renderPiles() {
  const deckCount = heldDeckCount();
  els.courtCount.textContent = String(deckCount);
  els.treasuryCount.textContent = String(snapshot.treasury);
  const backs = Math.min(5, Math.max(1, deckCount));
  els.courtStack.replaceChildren(
    ...Array.from({ length: deckCount > 0 ? backs : 0 }, () =>
      makeCard({ faceDown: true, compact: true }),
    ),
  );
  const coins = Math.min(4, Math.max(snapshot.treasury > 0 ? 1 : 0, Math.ceil(snapshot.treasury / 12)));
  els.treasuryWell.replaceChildren(
    ...Array.from({ length: coins }, () => {
      const span = document.createElement("span");
      span.innerHTML = coinSvg();
      return span.firstElementChild;
    }),
  );
}

function targetIdsFor() {
  return new Set(
    targeting
      ? snapshot.legal
          .filter((command) => command.kind === targeting && command.target)
          .map((command) => command.target)
      : [],
  );
}

function renderOpponents() {
  const others = snapshot.players.filter((p) => p.id !== youId());
  const active = snapshot.actorId;
  const targetIds = targetIdsFor();

  els.opponents.dataset.count = String(others.length);
  const mid = (others.length - 1) / 2;
  els.opponents.replaceChildren(
    ...others.map((p, index) => {
      const seat = document.createElement("div");
      seat.className = "opponent";
      seat.dataset.playerId = p.id;
      seat.style.setProperty("--arc", String(index - mid));
      if (!p.alive) seat.classList.add("dead");
      if (p.id === active) seat.classList.add("active");
      if (aimedId === p.id) seat.classList.add("aimed");
      if (targetIds.has(p.id)) {
        seat.classList.add("targetable");
        seat.addEventListener("mouseenter", () => {
          aimedId = p.id;
          seat.classList.add("aimed");
          updateArc();
        });
        seat.addEventListener("mouseleave", () => {
          if (aimedId === p.id) aimedId = null;
          seat.classList.remove("aimed");
          updateArc();
        });
        seat.addEventListener("click", () => {
          const choice = snapshot.legal.find(
            (command) => command.kind === targeting && command.target === p.id,
          );
          if (choice) {
            targeting = null;
            aimedId = null;
            playAction(choice);
          }
        });
      }

      const avatar = document.createElement("div");
      avatar.className = "avatar";
      fillAvatar(avatar, p.id, p.name);
      const name = document.createElement("div");
      name.className = "seat-name";
      name.textContent = p.name;
      const coins = document.createElement("div");
      coins.className = "coin-readout";
      coins.innerHTML = `<span class="coin-icon">${coinSvg()}</span><strong>${p.coins}</strong>`;
      const cards = document.createElement("div");
      cards.className = "opp-cards";
      const hidden = motionHold?.hiddenSeatId === p.id ? 1 : 0;
      for (let i = 0; i < Math.max(0, p.influenceCount - hidden); i++) {
        cards.append(makeCard({ faceDown: true, compact: true }));
      }
      for (const card of p.revealed) {
        cards.append(makeCard({ character: titleRole(card.role), extraClass: "revealed-loss", compact: true }));
      }
      seat.append(avatar, name, coins, cards);
      return seat;
    }),
  );
}

function renderSelf(you) {
  if (!you) return;
  fillAvatar(els.selfAvatar, you.id, you.name);
  els.selfName.textContent = you.name;
  els.selfCoins.textContent = String(you.coins);
  els.selfCoinIcon.innerHTML = coinSvg();

  const ownCards = snapshot.you?.cards ?? [];
  els.selfRevealed.replaceChildren(
    ...you.revealed.map((card) =>
      makeCard({ character: titleRole(card.role), extraClass: "revealed-loss", compact: true }),
    ),
  );

  const revealChoices = snapshot.legal.filter((command) => command.kind === "reveal");
  const proveChoices = snapshot.legal.filter((command) => command.kind === "prove");
  const canLose =
    snapshot.phaseKind === "awaitLoseInfluence" && snapshot.influenceLossPlayerId === youId();
  const canProve = snapshot.phaseKind === "awaitProve" && snapshot.proveClaimantId === youId();
  els.handPrompt.hidden = !(canLose || canProve);
  els.handPrompt.textContent = canLose
    ? "Choose a card to reveal"
    : canProve
      ? "Prove the claim, or concede"
      : "";

  const dealing = !dealtOnce;
  if (ownCards.length) {
    els.hand.replaceChildren(
      ...ownCards.map((card, index) => {
        const held = motionHold?.hiddenOwnId === card.id;
        const reveal = revealChoices.find((command) => command.influenceIndex === index);
        const prove = proveChoices.find((command) => command.influenceIndex === index);
        const choice = held ? null : reveal || prove;
        return makeCard({
          character: titleRole(card.role),
          extraClass: [choice ? "selectable" : "", held ? "slot-empty" : ""]
            .filter(Boolean)
            .join(" "),
          dealing,
          cardId: card.id,
          onClick: choice ? () => playAction(choice) : undefined,
        });
      }),
    );
    dealtOnce = true;
  } else if (you.revealed.length) {
    els.hand.replaceChildren(
      ...you.revealed.map((card) =>
        makeCard({ character: titleRole(card.role), extraClass: "revealed-loss" }),
      ),
    );
    els.selfRevealed.replaceChildren();
  } else {
    els.hand.replaceChildren();
    const note = document.createElement("p");
    note.className = "note";
    note.textContent =
      snapshot.you?.role === "spectator"
        ? "Spectating. Hidden cards stay hidden."
        : "No influence remaining.";
    els.hand.append(note);
  }
}

function labelAction(kind) {
  switch (kind) {
    case "income":
      return "Income";
    case "foreignAid":
      return "Foreign Aid";
    case "coup":
      return "Coup";
    case "tax":
      return "Tax";
    case "assassinate":
      return "Assassinate";
    case "steal":
      return "Steal";
    case "exchange":
      return "Exchange";
    default:
      return kind;
  }
}

function pendingActionTitle(pending) {
  const claim = pending.claimedRole ? ` (${titleRole(pending.claimedRole)})` : "";
  const target = pending.targetId ? ` → ${playerName(pending.targetId)}` : "";
  return `${labelAction(pending.actionKind)}${claim}${target}`;
}

function stackEntries() {
  const entries = [];
  const waiting = snapshot.waitingOn.length
    ? `Waiting on ${snapshot.waitingOn.map(playerName).join(", ")}`
    : "Resolving";
  const pending = snapshot.pending;
  if (pending) {
    entries.push({
      title: pendingActionTitle(pending),
      who: playerName(pending.actorId),
      pending:
        snapshot.phaseKind === "awaitActionChallenge" || snapshot.phaseKind === "awaitBlock",
    });
  }
  if (pending?.blockRole) {
    entries.push({
      title: `Block (${titleRole(pending.blockRole)})`,
      who: playerName(pending.blockerId),
      pending: snapshot.phaseKind === "awaitBlockChallenge",
    });
  }
  if (snapshot.phaseKind === "awaitActionChallenge") {
    entries.push({ title: "Challenge?", who: waiting, pending: true });
  }
  if (snapshot.phaseKind === "awaitBlock") {
    entries.push({ title: "Block?", who: waiting, pending: true });
  }
  if (snapshot.phaseKind === "awaitBlockChallenge") {
    entries.push({ title: "Challenge?", who: waiting, pending: true });
  }
  if (snapshot.phaseKind === "awaitProve") {
    entries.push({
      title: `Prove ${titleRole(pending?.blockRole || pending?.claimedRole || "")}?`,
      who: playerName(snapshot.proveClaimantId),
      pending: true,
    });
  }
  if (snapshot.phaseKind === "awaitLoseInfluence") {
    entries.push({
      title: "Lose influence",
      who: playerName(snapshot.influenceLossPlayerId),
      pending: true,
    });
  }
  if (snapshot.phaseKind === "awaitExchange") {
    entries.push({
      title: "Exchange",
      who: playerName(snapshot.exchangePlayerId),
      pending: true,
    });
  }
  return entries;
}

function renderStack() {
  const entries = stackEntries();
  const show = entries.length > 0;
  els.stackRail.hidden = !show;
  els.game.classList.toggle("stack-open", show);
  els.game.classList.toggle("log-open", logOpen);
  els.stackChain.textContent = entries.map((entry) => entry.title).join(" → ");
  els.stackList.replaceChildren(
    ...entries.map((entry) => {
      const li = document.createElement("li");
      li.className = `stack-item${entry.pending ? " pending" : ""}`;
      const title = document.createElement("strong");
      title.textContent = entry.title;
      const who = document.createElement("span");
      who.className = "who";
      who.textContent = entry.who;
      li.append(title, who);
      return li;
    }),
  );
}

function groupedActions() {
  const groups = [];
  const seen = new Set();
  for (const command of snapshot.legal) {
    if (!ACTION_ORDER.includes(command.kind)) continue;
    if (seen.has(command.kind)) continue;
    seen.add(command.kind);
    const matches = snapshot.legal.filter((entry) => entry.kind === command.kind);
    groups.push({ kind: command.kind, matches, label: untargetedLabel(command.kind) });
  }
  return groups;
}

function untargetedLabel(kind) {
  switch (kind) {
    case "income":
      return "1 · Income (+1)";
    case "foreignAid":
      return "2 · Foreign Aid (+2)";
    case "coup":
      return "3 · Coup (7)";
    case "tax":
      return "4 · Tax as Duke (+3)";
    case "assassinate":
      return "5 · Assassinate (3)";
    case "steal":
      return "6 · Steal";
    case "exchange":
      return "7 · Exchange as Ambassador";
    default:
      return kind;
  }
}

function actionAvailability(you, kind) {
  const legal = snapshot.legal.some((command) => command.kind === kind);
  if (legal) return "legal";
  if (kind === "coup" && (you?.coins ?? 0) < 7) return "unaffordable";
  if (kind === "assassinate" && (you?.coins ?? 0) < 3) return "unaffordable";
  return "blocked-action";
}

function responseLabel(command) {
  switch (command.kind) {
    case "challenge":
      return "Challenge";
    case "pass":
      return "Pass";
    case "block":
      return `Block as ${titleRole(command.role)}`;
    case "concede":
      return "Concede";
    case "prove": {
      const card = snapshot.you?.cards[command.influenceIndex];
      return `Prove ${titleRole(card?.role ?? "claim")}`;
    }
    default:
      return command.kind;
  }
}

function renderChoices() {
  els.actionTray.replaceChildren();
  els.actionTray.hidden = true;
  els.exchange.hidden = true;
  els.stackActions.replaceChildren();
  els.targetHint.hidden = true;
  els.phasePass.disabled = true;
  els.phasePass.textContent = "Pass";

  const pass = snapshot.legal.find((command) => command.kind === "pass");
  if (pass) {
    els.phasePass.disabled = false;
    els.phasePass.onclick = () => playAction(pass);
  } else if (snapshot.phaseKind === "awaitAction" && snapshot.actorId === youId()) {
    els.phasePass.textContent = "Your turn";
  } else if (snapshot.phaseKind === "gameOver") {
    els.phasePass.textContent = "Game over";
  } else {
    els.phasePass.textContent = "Waiting";
  }

  if (snapshot.phaseKind !== "awaitExchange") {
    resetExchangeChoice();
  }

  const exchanging =
    snapshot.phaseKind === "awaitExchange" &&
    snapshot.exchangePlayerId === youId() &&
    snapshot.you?.exchangeDrawn;
  els.game.classList.toggle("exchanging", Boolean(exchanging));
  if (exchanging) {
    els.exchange.hidden = false;
    const keepCount = snapshot.you.cards.length;
    const pool = exchangeCards();
    if (!exchangeOpen) {
      exchangeKeep = snapshot.you.cards.map((card) => card.id);
      exchangeOpen = true;
    }
    const kept = exchangeKeep
      .map((id) => pool.find((card) => card.id === id))
      .filter(Boolean);
    const returned = pool.filter((card) => !keeping(card.id));
    const ready = exchangeKeep.length === keepCount && !motionHold?.hideDrawn;
    els.exchangePrompt.textContent =
      keepCount === 1
        ? "Tap a card to keep it. The other cards return to the Court."
        : "Tap a card to keep it. A full hand returns the oldest kept card.";
    els.exchangeCount.textContent = `Keeping ${exchangeKeep.length} of ${keepCount}`;
    els.exchangeKeepLabel.textContent = `Keep in hand · ${kept.length}/${keepCount}`;
    els.exchangeReturnLabel.textContent = `Return to Court · ${returned.length}`;
    els.exchangeKeep.replaceChildren(
      ...(kept.length
        ? kept.map((card) => renderExchangeCard(card, true))
        : [exchangeEmpty("Tap a card below to keep it")]),
    );
    els.exchangeReturn.replaceChildren(
      ...(returned.length
        ? returned.map((card) => renderExchangeCard(card, false))
        : [exchangeEmpty("Returned cards land here")]),
    );
    els.exchangeConfirm.disabled = !ready;
    els.exchangeConfirm.classList.toggle("ready", ready);
    els.exchangeConfirm.textContent = ready
      ? keepCount === 1
        ? "Keep this card"
        : `Keep these ${keepCount}`
      : motionHold?.hideDrawn
        ? "Drawing"
        : `Keep ${keepCount - exchangeKeep.length} more`;
    hideArc();
    return;
  }

  const responseChoices = snapshot.legal.filter((command) =>
    ["challenge", "pass", "block", "concede", "prove"].includes(command.kind),
  );
  if (responseChoices.length) {
    for (const command of responseChoices) {
      if (command.kind === "prove") continue;
      const button = document.createElement("button");
      button.type = "button";
      button.textContent = responseLabel(command);
      if (command.kind === "challenge") button.className = "challenge";
      if (command.kind === "block") button.className = "block";
      if (command.kind === "pass" || command.kind === "concede") button.className = "pass";
      button.addEventListener("click", () => playAction(command));
      els.stackActions.append(button);
    }
  }

  if (snapshot.phaseKind === "awaitAction" && snapshot.actorId === youId()) {
    const you = snapshot.players.find((p) => p.id === youId());
    const forced = (you?.coins ?? 0) >= 10;
    els.actionTray.hidden = false;
    if (targeting) {
      els.targetHint.hidden = false;
      els.targetHint.textContent = `Aim ${untargetedLabel(targeting).replace(/^\d · /, "")} — choose a rival`;
      const cancel = document.createElement("button");
      cancel.type = "button";
      cancel.className = "secondary";
      cancel.textContent = "Cancel target";
      cancel.addEventListener("click", () => {
        targeting = null;
        aimedId = null;
        renderGame();
      });
      els.actionTray.append(cancel);
    }
    const groups = groupedActions();
    for (const kind of ACTION_ORDER) {
      const group = groups.find((entry) => entry.kind === kind);
      const button = document.createElement("button");
      button.type = "button";
      button.dataset.action = kind;
      button.textContent = untargetedLabel(kind);
      const avail = actionAvailability(you, kind);
      button.classList.add(avail);
      if (forced && kind === "coup") button.classList.add("forced");
      if (!group) {
        button.disabled = true;
        els.actionTray.append(button);
        continue;
      }
      button.addEventListener("click", () => {
        play("click");
        if (!group.matches[0].target) {
          playAction(group.matches[0]);
          return;
        }
        targeting = group.kind;
        aimedId = group.matches[0]?.target ?? null;
        renderGame();
      });
      els.actionTray.append(button);
    }
  } else {
    hideArc();
  }
}

function renderLog() {
  els.feed.hidden = !logOpen;
  els.logToggle.setAttribute("aria-expanded", logOpen ? "true" : "false");
  els.logToggle.textContent = logOpen ? "Hide log" : "Move log";
  els.feed.replaceChildren(
    ...snapshot.log.map((line) => {
      const li = document.createElement("li");
      li.textContent = line;
      return li;
    }),
  );
  els.feed.scrollTop = els.feed.scrollHeight;
}

function hideArc() {
  els.targetArc.setAttribute("hidden", "");
}

function updateArc() {
  if (!snapshot?.started || !targeting) {
    hideArc();
    return;
  }
  const targetId = aimedId || [...targetIdsFor()][0];
  const seat = targetId
    ? els.opponents.querySelector(`[data-player-id="${CSS.escape(targetId)}"]`)
    : null;
  const origin = els.hand.querySelector(".card") || els.actionTray;
  if (!seat || !origin) {
    hideArc();
    return;
  }
  const board = els.game.getBoundingClientRect();
  const from = origin.getBoundingClientRect();
  const to = seat.getBoundingClientRect();
  const x1 = from.left + from.width / 2 - board.left;
  const y1 = from.top + 8 - board.top;
  const x2 = to.left + to.width / 2 - board.left;
  const y2 = to.top + to.height * 0.55 - board.top;
  const bow = Math.max(90, Math.abs(x2 - x1) * 0.35);
  const cx = (x1 + x2) / 2 + (x2 >= x1 ? bow : -bow);
  const cy = (y1 + y2) / 2 - 40;
  els.targetArc.removeAttribute("hidden");
  els.targetArc.setAttribute("viewBox", `0 0 ${board.width} ${board.height}`);
  els.targetArcPath.setAttribute("d", `M ${x1} ${y1} Q ${cx} ${cy} ${x2} ${y2}`);
  els.targetArcHead.setAttribute("cx", String(x2));
  els.targetArcHead.setAttribute("cy", String(y2));
}

function playAction(command) {
  targeting = null;
  aimedId = null;
  hideArc();
  if (command.kind === "prove") pendingProveIndex = command.influenceIndex;
  if (command.kind === "coup" || command.kind === "assassinate") play("thump");
  else if (command.kind === "challenge" || command.kind === "block") play("chime");
  else if (command.kind !== "pass" && command.kind !== "concede") play("flick");
  sendCommand(command);
}

function confirmExchange() {
  if (!snapshot || snapshot.phaseKind !== "awaitExchange" || !snapshot.you?.exchangeDrawn) return;
  const keepCount = snapshot.you.cards.length;
  if (exchangeKeep.length !== keepCount) {
    showError(`Keep exactly ${keepCount} ${keepWord(keepCount)}`);
    return;
  }
  const pool = exchangeCards();
  const returned = pool.filter((card) => !keeping(card.id)).map((card) => card.id);
  if (returned.length !== 2) {
    showError("Return exactly two cards.");
    return;
  }
  sendCommand({ kind: "returnCards", cardIds: [returned[0], returned[1]] });
  resetExchangeChoice();
}

function fillRulesRoles() {
  els.rulesRoles.replaceChildren(
    ...Object.keys(CHARACTERS).map((character) => makeCard({ character, compact: false })),
  );
}

function openRules() {
  fillRulesRoles();
  els.rulesModal.hidden = false;
}

function closeRules() {
  els.rulesModal.hidden = true;
}

function displayName() {
  return els.name.value.trim() || "Player";
}

document.getElementById("create").addEventListener("click", () => {
  unlockAudio();
  void post("/api/rooms", { name: displayName() })
    .then(remember)
    .catch((error) => showError(error instanceof Error ? error.message : "create failed"));
});
document.getElementById("solo-quick").addEventListener("click", () => {
  unlockAudio();
  void post("/api/quick", { name: displayName() })
    .then(remember)
    .catch((error) => showError(error instanceof Error ? error.message : "quick play failed"));
});
document.getElementById("join").addEventListener("click", () => {
  unlockAudio();
  const code = els.room.value.trim().toUpperCase();
  void post(`/api/rooms/${code}/join`, { name: displayName() })
    .then(remember)
    .catch((error) => showError(error instanceof Error ? error.message : "join failed"));
});
document.getElementById("copy-invite").addEventListener("click", async () => {
  if (!snapshot) return;
  await navigator.clipboard.writeText(`${location.origin}${snapshot.joinPath}`);
  play("click");
});
els.copyCode.addEventListener("click", async () => {
  if (!snapshot) return;
  await navigator.clipboard.writeText(snapshot.roomCode);
  play("click");
});
els.leaveTop.addEventListener("click", leaveTable);
els.rematch.addEventListener("click", () => send({ type: "rematch" }));
els.exchangeConfirm.addEventListener("click", confirmExchange);
els.logToggle.addEventListener("click", () => {
  logOpen = !logOpen;
  els.game.classList.toggle("log-open", logOpen);
  if (snapshot?.started) renderLog();
});
els.mute.addEventListener("click", () => {
  unlockAudio();
  setMuted(!isMuted());
  renderMute();
});
els.rulesOpen.addEventListener("click", openRules);
els.rulesClose.addEventListener("click", closeRules);
els.rulesModal.addEventListener("click", (event) => {
  if (event.target === els.rulesModal) closeRules();
});

document.addEventListener("pointerdown", unlockAudio, { once: true });
window.addEventListener("resize", updateArc);

document.addEventListener("keydown", (event) => {
  if (event.target instanceof HTMLInputElement) return;
  const key = event.key.toLowerCase();
  if (key === "escape") {
    if (!els.rulesModal.hidden) {
      closeRules();
      return;
    }
    if (targeting) {
      targeting = null;
      aimedId = null;
      if (snapshot?.started) renderGame();
    }
    return;
  }
  if (!snapshot?.started) return;
  if (key >= "1" && key <= "7") {
    if (targeting) {
      const targets = [...targetIdsFor()];
      const id = targets[Number(key) - 1];
      const choice = snapshot.legal.find(
        (command) => command.kind === targeting && command.target === id,
      );
      if (choice) playAction(choice);
      return;
    }
    const kind = ACTION_ORDER[Number(key) - 1];
    const button = els.actionTray.querySelector(`[data-action="${kind}"]`);
    if (button && !button.disabled) button.click();
    return;
  }
  if (key === "c") {
    const challenge = snapshot.legal.find((command) => command.kind === "challenge");
    if (challenge) playAction(challenge);
  }
  if (key === "p") {
    const pass = snapshot.legal.find((command) => command.kind === "pass");
    if (pass) playAction(pass);
  }
  if (key === "b") {
    const block = snapshot.legal.find((command) => command.kind === "block");
    if (block) playAction(block);
  }
  if (key === "enter") confirmExchange();
});

function roomFromLocation() {
  const query = new URLSearchParams(location.search).get("room");
  if (query && /^[A-Za-z]{4}$/.test(query)) {
    return query.toUpperCase();
  }
  const path = location.pathname.match(/^\/r\/([A-Za-z]{4})$/);
  return path?.[1]?.toUpperCase() ?? "";
}

const invited = roomFromLocation();
if (invited) {
  els.room.value = invited;
}
els.name.value = localStorage.getItem(NAME_KEY) || "Player";
els.name.maxLength = 24;
els.room.maxLength = 4;

preloadArt();
fillRulesRoles();
if (sessionToken && localStorage.getItem(ROOM_KEY) && (!invited || invited === localStorage.getItem(ROOM_KEY))) {
  connect();
} else {
  els.status.textContent = invited ? `Join room ${invited}.` : "Create or join a room.";
}
render();
