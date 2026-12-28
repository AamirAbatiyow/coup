import { ACTION_BY_KEY, TARGET_KEYS, livingOpponents, resolvePlayKey } from "./keymap.js";
import { cardBackSvg, coinSvg, roleMarkSvg } from "./marks.js";
import { ROLE_ORDER, ROLES } from "./roles.js";

const STORAGE_KEY = "coup.session";

const ACTION_META = {
  Income: { label: "Income", detail: "+1 coin" },
  ForeignAid: { label: "Foreign Aid", detail: "+2 coins" },
  Coup: { label: "Coup", detail: "Pay 7" },
  Tax: { label: "Tax", detail: "Duke · +3" },
  Assassinate: { label: "Assassinate", detail: "Assassin · 3" },
  Steal: { label: "Steal", detail: "Captain · 2" },
  Exchange: { label: "Exchange", detail: "Ambassador" },
};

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
  lobbyActions: document.getElementById("lobby-actions"),
  phaseHeader: document.getElementById("phase-header"),
  meta: document.getElementById("meta"),
  opponents: document.getElementById("opponents"),
  youZone: document.getElementById("you-zone"),
  callout: document.getElementById("callout"),
  actionRail: document.getElementById("action-rail"),
  responseRail: document.getElementById("response-rail"),
  exchange: document.getElementById("exchange"),
  exchangePool: document.getElementById("exchange-pool"),
  exchangeConfirm: document.getElementById("exchange-confirm"),
  feed: document.getElementById("feed"),
  rematch: document.getElementById("rematch"),
  roleLegend: document.getElementById("role-legend"),
};

let ws;
let session = loadSession();
let latestLobby = null;
let latestGame = null;
let exchangeKeep = new Set();
let exchangeStamp = "";
let targeting = null;
let blockPick = false;

function loadSession() {
  try {
    return JSON.parse(localStorage.getItem(STORAGE_KEY) || "null");
  } catch {
    return null;
  }
}

function saveSession(next) {
  session = next;
  if (next) localStorage.setItem(STORAGE_KEY, JSON.stringify(next));
  else localStorage.removeItem(STORAGE_KEY);
}

function showError(message) {
  els.homeError.hidden = !message;
  els.homeError.textContent = message || "";
  els.status.textContent = message || els.status.textContent;
}

function connect() {
  const proto = location.protocol === "https:" ? "wss" : "ws";
  ws = new WebSocket(`${proto}://${location.host}/ws`);
  ws.addEventListener("open", () => {
    els.status.textContent = "Connected";
    if (session?.room && session?.token) {
      send({ type: "reconnect", room: session.room, token: session.token });
    }
  });
  ws.addEventListener("message", (event) => {
    onMessage(JSON.parse(event.data));
  });
  ws.addEventListener("close", () => {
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

function onMessage(message) {
  if (message.type === "error") {
    showError(message.message);
    return;
  }
  if (message.type === "welcome") {
    saveSession({
      room: message.room,
      token: message.token,
      playerId: message.playerId,
      name: message.name,
    });
    els.homeError.hidden = true;
    history.replaceState(null, "", `/?room=${message.room}`);
    return;
  }
  if (message.type === "left") {
    saveSession(null);
    latestLobby = null;
    latestGame = null;
    targeting = null;
    blockPick = false;
    history.replaceState(null, "", "/");
    render();
    return;
  }
  if (message.type === "lobby") {
    latestLobby = message.lobby;
    latestGame = null;
    targeting = null;
    blockPick = false;
    render();
    return;
  }
  if (message.type === "state") {
    latestLobby = message.lobby;
    latestGame = message.game;
    if (latestGame.phase.type !== "AwaitingAction") targeting = null;
    if (latestGame.legal.every((choice) => choice.type !== "Block")) blockPick = false;
    render();
  }
}

function playerName(id) {
  return (
    latestGame?.players.find((p) => p.id === id)?.name ||
    latestLobby?.seats.find((s) => s.id === id)?.name ||
    id
  );
}

function phaseText(game) {
  const phase = game.phase;
  switch (phase.type) {
    case "AwaitingAction":
      return `${playerName(phase.playerId)} to act`;
    case "AwaitingActionResponse":
      return phase.window === "challenge"
        ? `Challenge window: ${describeAction(phase.action)} by ${playerName(phase.actorId)}`
        : `Block window: ${describeAction(phase.action)} by ${playerName(phase.actorId)}`;
    case "AwaitingBlockResponse":
      return `${playerName(phase.blockerId)} blocks with ${phase.claim}. Challenge or pass.`;
    case "AwaitingInfluenceLoss":
      return `${playerName(phase.playerId)} must lose influence (${phase.reason})`;
    case "AwaitingExchangeSelection":
      return `${playerName(phase.playerId)} is exchanging with the Court`;
    case "GameOver":
      return `${playerName(phase.winnerId)} wins`;
    default:
      return phase.type;
  }
}

function describeAction(action) {
  if (action.targetId) return `${action.type} → ${playerName(action.targetId)}`;
  return action.type;
}

function escapeHtml(value) {
  return String(value)
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
}

function actingId(game) {
  const phase = game.phase;
  if (phase.type === "AwaitingAction") return phase.playerId;
  if (phase.type === "AwaitingInfluenceLoss" || phase.type === "AwaitingExchangeSelection") {
    return phase.playerId;
  }
  if (phase.type === "AwaitingBlockResponse") return phase.blockerId;
  if (phase.type === "AwaitingActionResponse") return phase.actorId;
  return null;
}

function renderLegend() {
  els.roleLegend.replaceChildren(
    ...ROLE_ORDER.map((name) => {
      const role = ROLES[name];
      const li = document.createElement("li");
      li.innerHTML = `${roleMarkSvg(name, 40)}<span class="copy"><strong>${role.name}</strong><small>${role.shape} · ${role.pattern}</small><small>${role.power}</small></span>`;
      return li;
    }),
  );
}

function render() {
  const inRoom = Boolean(latestLobby);
  const inGame = Boolean(latestGame);
  els.home.hidden = inRoom;
  els.lobby.hidden = !inRoom || inGame;
  els.game.hidden = !inGame;
  document.body.className = inGame ? "screen-game" : inRoom ? "screen-lobby" : "screen-home";

  if (!inRoom) {
    els.status.textContent = ws?.readyState === WebSocket.OPEN ? "Connected" : els.status.textContent;
    return;
  }
  if (!inGame) {
    renderLobby();
    return;
  }
  renderGame();
}

function renderLobby() {
  const lobby = latestLobby;
  els.lobbyCode.textContent = lobby.room;
  const inviteUrl = `${location.origin}${lobby.invitePath}`;
  els.invite.href = inviteUrl;
  els.invite.textContent = inviteUrl;
  els.lobbyNote.textContent = lobby.twoPlayerNote;
  els.seatList.replaceChildren(
    ...lobby.seats.map((seat) => {
      const li = document.createElement("li");
      const bits = [seat.name];
      if (seat.host) bits.push("host");
      if (seat.bot) bits.push("bot");
      if (!seat.connected && !seat.bot) bits.push("disconnected");
      if (seat.id === lobby.youId) bits.push("you");
      li.innerHTML = `${cardBackSvg(36, 50)}<span class="copy"><strong>${escapeHtml(bits.join(" · "))}</strong></span>`;
      if (seat.bot && lobby.youId === lobby.hostId) {
        const remove = document.createElement("button");
        remove.type = "button";
        remove.textContent = "Remove";
        remove.addEventListener("click", () => send({ type: "removeBot", botId: seat.id }));
        li.append(remove);
      }
      return li;
    }),
  );

  els.lobbyActions.replaceChildren();
  if (lobby.youId === lobby.hostId) {
    const addBot = document.createElement("button");
    addBot.type = "button";
    addBot.id = "add-bot";
    addBot.textContent = "Add Bot";
    addBot.addEventListener("click", () => send({ type: "addBot" }));
    els.lobbyActions.append(addBot);

    const start = document.createElement("button");
    start.type = "button";
    start.id = "start-game";
    start.textContent = "Start game";
    start.disabled = !lobby.canStart;
    start.addEventListener("click", () => send({ type: "start" }));
    els.lobbyActions.append(start);
  }
  const leave = document.createElement("button");
  leave.type = "button";
  leave.textContent = "Leave";
  leave.addEventListener("click", () => send({ type: "leave" }));
  els.lobbyActions.append(leave);
  els.status.textContent = "Connected";
}

function faceCard(character, options = {}) {
  const role = ROLES[character];
  const card = document.createElement(options.button ? "button" : "div");
  if (options.button) card.type = "button";
  card.className = options.mini ? "mini-face" : "play-card";
  if (options.keep) card.classList.add("keep");
  card.innerHTML = `${roleMarkSvg(character, options.mini ? 28 : 52)}<strong>${role.name}</strong>`;
  if (!options.mini) {
    const power = document.createElement("p");
    power.className = "power";
    power.textContent = role.power;
    card.append(power);
  }
  if (options.keyhint) {
    const hint = document.createElement("span");
    hint.className = "keyhint";
    hint.textContent = options.keyhint;
    card.append(hint);
  }
  card.setAttribute("aria-label", `${role.name}, ${role.shape}, ${role.pattern} pattern`);
  return card;
}

function backCard() {
  const wrap = document.createElement("div");
  wrap.className = "mini-back";
  wrap.innerHTML = cardBackSvg(28, 40);
  wrap.setAttribute("aria-label", "Face-down influence");
  return wrap;
}

function renderGame() {
  const game = latestGame;
  const you = game.players.find((p) => p.id === game.youId);
  els.phaseHeader.textContent = phaseText(game);
  els.meta.textContent = `Turn ${game.turn} · Court ${game.deckCount} · Treasury ${game.treasury}${
    game.seed != null ? ` · Seed ${game.seed}` : ""
  }${game.twoPlayerStartingCoinRule ? " · 2-player starting-coin rule" : ""}`;

  const opponents = game.players.filter((p) => p.id !== game.youId);
  const living = livingOpponents(game);
  const actor = actingId(game);

  els.opponents.replaceChildren(
    ...opponents.map((player) => {
      const li = document.createElement("li");
      li.className = "seat";
      if (!player.alive) li.classList.add("dead");
      if (player.id === actor) li.classList.add("acting");
      const targetIndex = living.findIndex((p) => p.id === player.id);
      const canTarget =
        Boolean(targeting) &&
        targetIndex >= 0 &&
        game.legal.some(
          (choice) =>
            choice.type === "DeclareAction" &&
            choice.action.type === targeting &&
            choice.action.targetId === player.id,
        );
      if (canTarget) li.classList.add("targetable");

      const head = document.createElement("div");
      head.className = "seat-head";
      const name = document.createElement("span");
      name.className = "seat-name";
      name.textContent = player.alive ? player.name : `${player.name} · OUT`;
      head.append(name);
      if (player.id === actor) {
        const acting = document.createElement("span");
        acting.className = "seat-acting";
        acting.textContent = "ACTING";
        head.append(acting);
      }
      if (canTarget) {
        const key = document.createElement("span");
        key.className = "seat-key";
        key.textContent = (TARGET_KEYS[targetIndex] || String(targetIndex + 1)).toUpperCase();
        head.append(key);
      }
      li.append(head);

      const coins = document.createElement("div");
      coins.innerHTML = coinSvg(player.coins);
      li.append(coins);

      const cards = document.createElement("div");
      cards.className = "card-row";
      for (let i = 0; i < player.faceDownCount; i++) cards.append(backCard());
      for (const character of player.revealed) cards.append(faceCard(character, { mini: true }));
      li.append(cards);

      if (canTarget) {
        li.tabIndex = 0;
        li.setAttribute("role", "button");
        li.addEventListener("click", () => {
          const choice = game.legal.find(
            (item) =>
              item.type === "DeclareAction" &&
              item.action.type === targeting &&
              item.action.targetId === player.id,
          );
          if (choice) sendChoice(choice);
        });
      }
      return li;
    }),
  );

  renderYou(game, you);
  renderCallout(game);
  renderRails(game);
  renderExchange(game);

  els.feed.replaceChildren(
    ...game.events.map((event, index) => {
      const li = document.createElement("li");
      li.textContent = `${index + 1}. ${event.text}`;
      return li;
    }),
  );
  els.feed.scrollTop = els.feed.scrollHeight;
  requestAnimationFrame(() => {
    els.feed.scrollTop = els.feed.scrollHeight;
  });
  els.rematch.hidden = game.phase.type !== "GameOver";
  els.status.textContent = "Connected";
}

function renderYou(game, you) {
  els.youZone.replaceChildren();
  const cluster = document.createElement("div");
  cluster.className = "you-cluster";
  const meta = document.createElement("div");
  meta.className = "you-meta";
  const title = document.createElement("p");
  title.innerHTML = `<strong>${escapeHtml(you?.name ?? "You")}</strong>`;
  meta.append(title);
  const coins = document.createElement("p");
  coins.innerHTML = you ? coinSvg(you.coins) : "";
  meta.append(coins);
  if (you && you.coins >= 10 && you.alive) {
    const forced = document.createElement("p");
    forced.textContent = "Must Coup";
    meta.append(forced);
  } else if (you && you.coins >= 7 && you.alive) {
    const threat = document.createElement("p");
    threat.textContent = "Coup available";
    meta.append(threat);
  }
  cluster.append(meta);

  const hand = document.createElement("div");
  hand.className = "hand";
  if (you?.influence?.length) {
    you.influence.forEach((character, index) => {
      const losing =
        game.phase.type === "AwaitingInfluenceLoss" && game.phase.playerId === game.youId;
      const card = faceCard(character, {
        button: losing,
        keyhint: losing ? String(index + 1) : "",
      });
      if (losing) {
        card.addEventListener("click", () => {
          const choice = game.legal.find(
            (item) => item.type === "LoseInfluence" && item.cardIndex === index,
          );
          if (choice) sendChoice(choice);
        });
      }
      hand.append(card);
    });
  } else if (you?.alive) {
    const empty = document.createElement("p");
    empty.textContent = "No face-down influence.";
    hand.append(empty);
  } else {
    const spec = document.createElement("p");
    spec.className = "spectating";
    spec.textContent = "Spectating. Hidden cards stay hidden.";
    meta.append(spec);
  }
  cluster.append(hand);

  if (you?.revealed?.length) {
    const revealed = document.createElement("div");
    revealed.className = "revealed-row";
    for (const character of you.revealed) {
      revealed.append(faceCard(character, { mini: Boolean(you.alive) }));
    }
    cluster.append(revealed);
  }
  els.youZone.append(cluster);
}

function renderCallout(game) {
  if (targeting) {
    els.callout.hidden = false;
    els.callout.textContent = `${ACTION_META[targeting].label}: choose a target with Q W E R T`;
    return;
  }
  if (blockPick) {
    els.callout.hidden = false;
    els.callout.textContent = "Block Steal: 1 Captain or 2 Ambassador";
    return;
  }
  if (game.legal.length === 0 && game.phase.type !== "GameOver") {
    els.callout.hidden = false;
    els.callout.textContent = "Waiting for other players.";
    return;
  }
  els.callout.hidden = true;
}

function renderRails(game) {
  const legalTypes = new Set(
    game.legal.filter((c) => c.type === "DeclareAction").map((c) => c.action.type),
  );
  els.actionRail.replaceChildren(
    ...Object.keys(ACTION_BY_KEY).map((key) => {
      const type = ACTION_BY_KEY[key];
      const meta = ACTION_META[type];
      const button = document.createElement("button");
      button.type = "button";
      button.className = "action-btn";
      button.disabled = !legalTypes.has(type);
      if (legalTypes.has(type)) button.classList.add("legal");
      if (targeting === type) button.classList.add("armed");
      button.innerHTML = `<span class="k">${key}</span><strong>${meta.label}</strong><span>${meta.detail}</span>`;
      button.addEventListener("click", () => applyIntent(resolvePlayKey(game, key, uiState())));
      return button;
    }),
  );

  const challenge = game.legal.find((c) => c.type === "Challenge");
  const blocks = game.legal.filter((c) => c.type === "Block");
  const pass = game.legal.find((c) => c.type === "Pass");
  els.responseRail.replaceChildren();

  const makeResponse = (key, label, enabled, onClick) => {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "response-btn";
    button.disabled = !enabled;
    if (enabled) button.classList.add("legal");
    button.innerHTML = `<span class="k">${key}</span><strong>${label}</strong>`;
    button.addEventListener("click", onClick);
    els.responseRail.append(button);
  };

  makeResponse("C", challenge ? challenge.label : "Challenge", Boolean(challenge), () => {
    if (challenge) sendChoice(challenge);
  });
  makeResponse(
    "B",
    blocks.length === 1 ? blocks[0].label : blocks.length > 1 ? "Block…" : "Block",
    blocks.length > 0,
    () => applyIntent(resolvePlayKey(game, "b", uiState())),
  );
  makeResponse("P", "Pass", Boolean(pass), () => {
    if (pass) sendChoice(pass);
  });

  if (blockPick) {
    blocks.forEach((choice, index) => {
      makeResponse(String(index + 1), choice.label, true, () => sendChoice(choice));
    });
  }
}

function renderExchange(game) {
  const exchanging =
    game.phase.type === "AwaitingExchangeSelection" &&
    game.phase.playerId === game.youId &&
    game.phase.pool;
  els.exchange.hidden = !exchanging;
  if (!exchanging) {
    exchangeKeep = new Set();
    exchangeStamp = "";
    return;
  }
  const stamp = `${game.turn}:${game.phase.pool.join(",")}:${game.phase.keepCount}`;
  if (stamp !== exchangeStamp) {
    exchangeKeep = new Set();
    exchangeStamp = stamp;
  }
  els.exchangePool.replaceChildren(
    ...game.phase.pool.map((character, index) => {
      const card = faceCard(character, {
        button: true,
        keep: exchangeKeep.has(index),
        keyhint: String(index + 1),
      });
      card.setAttribute("aria-pressed", exchangeKeep.has(index) ? "true" : "false");
      card.addEventListener("click", () => toggleExchange(index, game.phase.keepCount));
      return card;
    }),
  );
}

function toggleExchange(index, keepCount) {
  if (exchangeKeep.has(index)) exchangeKeep.delete(index);
  else if (exchangeKeep.size < keepCount) exchangeKeep.add(index);
  if (latestGame) renderExchange(latestGame);
}

function uiState() {
  return { targeting, blockPick };
}

function applyIntent(intent) {
  if (!intent || intent.kind === "none") return;
  if (intent.kind === "cancel") {
    targeting = null;
    blockPick = false;
    if (latestGame) renderGame();
    return;
  }
  if (intent.kind === "target") {
    targeting = intent.actionType;
    blockPick = false;
    if (latestGame) renderGame();
    return;
  }
  if (intent.kind === "blockPick") {
    blockPick = true;
    targeting = null;
    if (latestGame) renderGame();
    return;
  }
  if (intent.kind === "toggleExchange") {
    if (latestGame?.phase.keepCount != null) {
      toggleExchange(intent.index, latestGame.phase.keepCount);
    }
    return;
  }
  if (intent.kind === "confirmExchange") {
    confirmExchange();
    return;
  }
  if (intent.kind === "command") {
    targeting = null;
    blockPick = false;
    sendChoice(intent.choice);
  }
}

function sendChoice(choice) {
  if (choice.type === "DeclareAction") {
    send({ type: "command", command: { type: "DeclareAction", action: choice.action } });
    return;
  }
  if (choice.type === "Challenge") {
    send({ type: "command", command: { type: "Challenge" } });
    return;
  }
  if (choice.type === "Pass") {
    send({ type: "command", command: { type: "Pass" } });
    return;
  }
  if (choice.type === "Block") {
    send({ type: "command", command: { type: "Block", claim: choice.claim } });
    return;
  }
  if (choice.type === "LoseInfluence") {
    send({
      type: "command",
      command: { type: "LoseInfluence", cardIndex: choice.cardIndex },
    });
    return;
  }
  if (choice.type === "Exchange") {
    send({
      type: "command",
      command: { type: "Exchange", keepIndices: choice.keepIndices },
    });
  }
}

function confirmExchange() {
  if (!latestGame || latestGame.phase.type !== "AwaitingExchangeSelection") return;
  const keepCount = latestGame.phase.keepCount ?? 0;
  if (exchangeKeep.size !== keepCount) {
    showError(`Keep exactly ${keepCount} card(s)`);
    return;
  }
  send({
    type: "command",
    command: { type: "Exchange", keepIndices: [...exchangeKeep].sort((a, b) => a - b) },
  });
}

document.getElementById("create").addEventListener("click", () => {
  send({ type: "create", name: els.name.value });
});
document.getElementById("join").addEventListener("click", () => {
  send({ type: "join", room: els.room.value, name: els.name.value });
});
document.getElementById("copy-invite").addEventListener("click", async () => {
  if (!latestLobby) return;
  await navigator.clipboard.writeText(`${location.origin}${latestLobby.invitePath}`);
});
document.getElementById("leave").addEventListener("click", () => send({ type: "leave" }));
els.rematch.addEventListener("click", () => send({ type: "rematch" }));
els.exchangeConfirm.addEventListener("click", confirmExchange);

document.addEventListener("keydown", (event) => {
  if (event.target instanceof HTMLInputElement) return;
  if (!latestGame) return;
  if (event.key === "Enter" || event.key === "Escape" || event.key.length === 1) {
    const intent = resolvePlayKey(latestGame, event.key, uiState());
    if (intent.kind !== "none") {
      event.preventDefault();
      applyIntent(intent);
    }
  }
});

const params = new URLSearchParams(location.search);
if (params.get("room")) {
  els.room.value = params.get("room").toUpperCase();
}
if (session?.name) {
  els.name.value = session.name;
}

renderLegend();
connect();
render();
