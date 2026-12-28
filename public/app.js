const STORAGE_KEY = "coup.session";

const CHARACTER_FILE = {
  Duke: "/emblems/duke.svg",
  Assassin: "/emblems/assassin.svg",
  Captain: "/emblems/captain.svg",
  Ambassador: "/emblems/ambassador.svg",
  Contessa: "/emblems/contessa.svg",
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
  players: document.getElementById("players"),
  yourCards: document.getElementById("your-cards"),
  actionsHeading: document.getElementById("actions-heading"),
  choices: document.getElementById("choices"),
  exchange: document.getElementById("exchange"),
  exchangePool: document.getElementById("exchange-pool"),
  exchangeConfirm: document.getElementById("exchange-confirm"),
  feed: document.getElementById("feed"),
  rematch: document.getElementById("rematch"),
};

let ws;
let session = loadSession();
let latestLobby = null;
let latestGame = null;
let exchangeKeep = new Set();
let exchangeSignature = "";
let reconnectTimer = null;
let reconnecting = false;
let lastError = "";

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
  lastError = message || "";
  els.homeError.hidden = !message;
  els.homeError.textContent = message || "";
  els.status.textContent = message || els.status.textContent;
}

function clearError() {
  lastError = "";
  els.homeError.hidden = true;
  els.homeError.textContent = "";
}

function paintStatus(fallback) {
  els.status.textContent = lastError || fallback;
}

function connect() {
  if (ws && (ws.readyState === WebSocket.OPEN || ws.readyState === WebSocket.CONNECTING)) {
    return;
  }
  if (reconnectTimer) {
    clearTimeout(reconnectTimer);
    reconnectTimer = null;
  }
  const proto = location.protocol === "https:" ? "wss" : "ws";
  const socket = new WebSocket(`${proto}://${location.host}/ws`);
  ws = socket;
  socket.addEventListener("open", () => {
    if (ws !== socket) return;
    paintStatus("Connected");
    if (session?.room && session?.token) {
      reconnecting = true;
      send({ type: "reconnect", room: session.room, token: session.token });
    }
  });
  socket.addEventListener("message", (event) => {
    if (ws !== socket) return;
    try {
      onMessage(JSON.parse(event.data));
    } catch {
      showError("Invalid server message");
    }
  });
  socket.addEventListener("close", () => {
    if (ws !== socket) return;
    els.status.textContent = "Disconnected. Retrying…";
    reconnectTimer = setTimeout(connect, 800);
  });
}

function send(payload) {
  if (!ws || ws.readyState !== WebSocket.OPEN) {
    showError("Not connected yet");
    return;
  }
  clearError();
  ws.send(JSON.stringify(payload));
}

function onMessage(message) {
  if (message.type === "error") {
    if (
      reconnecting &&
      (message.message === "Room not found" || message.message === "Session not found")
    ) {
      reconnecting = false;
      saveSession(null);
      latestLobby = null;
      latestGame = null;
      history.replaceState(null, "", "/");
      render();
    }
    showError(message.message);
    return;
  }
  if (message.type === "welcome") {
    reconnecting = false;
    clearError();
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
    exchangeKeep = new Set();
    exchangeSignature = "";
    clearError();
    history.replaceState(null, "", "/");
    render();
    return;
  }
  if (message.type === "lobby") {
    reconnecting = false;
    latestLobby = message.lobby;
    latestGame = null;
    render();
    return;
  }
  if (message.type === "state") {
    reconnecting = false;
    latestLobby = message.lobby;
    latestGame = message.game;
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

function emblemImg(character, className = "emblem") {
  const img = document.createElement("img");
  img.src = CHARACTER_FILE[character] || "/emblems/back.svg";
  img.alt = "";
  img.width = 40;
  img.height = 40;
  img.className = className;
  return img;
}

function makeCard({ character, facedown, revealed, kicker }) {
  const card = document.createElement("article");
  card.className = "card";
  if (facedown) card.classList.add("facedown");
  if (revealed) card.classList.add("revealed");
  const top = document.createElement("p");
  top.className = "card-kicker";
  top.textContent = kicker;
  const img = document.createElement("img");
  img.src = facedown ? "/emblems/back.svg" : CHARACTER_FILE[character] || "/emblems/back.svg";
  img.alt = facedown ? "Face-down influence" : character;
  img.width = 28;
  img.height = 28;
  const name = document.createElement("p");
  name.className = "card-name";
  name.textContent = facedown ? "Hidden" : character;
  card.append(top, img, name);
  return card;
}

function isDangerChoice(choice) {
  if (choice.type !== "DeclareAction") return false;
  return choice.action.type === "Coup" || choice.action.type === "Assassinate";
}

function activePlayerId(game) {
  const phase = game.phase;
  if (phase.type === "AwaitingAction") return phase.playerId;
  if (phase.type === "AwaitingInfluenceLoss") return phase.playerId;
  if (phase.type === "AwaitingExchangeSelection") return phase.playerId;
  if (phase.type === "AwaitingBlockResponse") return phase.blockerId;
  return null;
}

function render() {
  const inRoom = Boolean(latestLobby);
  const inGame = Boolean(latestGame);
  els.home.hidden = inRoom;
  els.lobby.hidden = !inRoom || inGame;
  els.game.hidden = !inGame;

  if (!inRoom) {
    paintStatus(ws?.readyState === WebSocket.OPEN ? "Connected" : els.status.textContent);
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
    ...lobby.seats.map((seat, index) => {
      const li = document.createElement("li");
      const left = document.createElement("div");
      const indexEl = document.createElement("span");
      indexEl.className = "seat-index";
      indexEl.textContent = String(index + 1).padStart(2, "0");
      const name = document.createElement("strong");
      name.textContent = ` ${seat.name}`;
      left.append(indexEl, name);
      const meta = document.createElement("span");
      meta.className = "seat-meta";
      const bits = [];
      if (seat.host) bits.push("host");
      if (seat.bot) bits.push("bot");
      if (!seat.connected && !seat.bot) bits.push("disconnected");
      if (seat.id === lobby.youId) bits.push("you");
      meta.textContent = bits.join(" · ") || "seated";
      li.append(left, meta);
      if (seat.bot && lobby.youId === lobby.hostId) {
        const remove = document.createElement("button");
        remove.type = "button";
        remove.className = "ghost";
        remove.textContent = "Remove";
        remove.addEventListener("click", () =>
          send({ type: "removeBot", botId: seat.id }),
        );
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
  leave.className = "ghost";
  leave.textContent = "Leave";
  leave.addEventListener("click", () => send({ type: "leave" }));
  els.lobbyActions.append(leave);
  paintStatus("Connected");
}

function renderGame() {
  const game = latestGame;
  const you = game.players.find((p) => p.id === game.youId);
  const activeId = activePlayerId(game);
  els.phaseHeader.textContent = phaseText(game);
  els.meta.textContent = `Turn ${game.turn} · Court ${game.deckCount} · Treasury ${game.treasury}${
    game.seed != null ? ` · Seed ${game.seed}` : ""
  }${game.twoPlayerStartingCoinRule ? " · 2-player starting-coin rule" : ""}`;

  els.players.replaceChildren(
    ...game.players.map((p) => {
      const li = document.createElement("li");
      li.className = "player-card";
      if (p.id === game.youId) li.classList.add("you");
      if (!p.alive) li.classList.add("dead");
      if (p.id === activeId) li.classList.add("active");

      const head = document.createElement("div");
      head.className = "player-head";
      const name = document.createElement("div");
      name.className = "player-name";
      name.textContent = p.id === game.youId ? `${p.name} · you` : p.name;
      const coins = document.createElement("div");
      coins.className = "coins";
      coins.textContent = String(p.coins);
      head.append(name, coins);

      const meta = document.createElement("p");
      meta.className = "seat-meta";
      meta.textContent = p.alive
        ? `${p.faceDownCount} influence${p.coins >= 10 ? " · must Coup" : ""}`
        : "eliminated / spectator";
      if (p.alive && p.coins >= 10) meta.classList.add("must-coup");

      const row = document.createElement("div");
      row.className = "influence-row";
      for (let i = 0; i < p.faceDownCount; i += 1) {
        row.append(makeCard({ facedown: true, kicker: "Influence" }));
      }
      for (const character of p.revealed) {
        row.append(makeCard({ character, revealed: true, kicker: "Revealed" }));
      }

      li.append(head, meta, row);
      return li;
    }),
  );

  els.yourCards.replaceChildren();
  if (you?.influence?.length) {
    you.influence.forEach((character) => {
      els.yourCards.append(makeCard({ character, kicker: "Yours" }));
    });
  } else {
    const empty = document.createElement("p");
    empty.className = "note";
    empty.textContent = you?.alive
      ? "(none)"
      : "You are spectating. Hidden cards stay hidden.";
    els.yourCards.append(empty);
  }

  if (els.actionsHeading) {
    els.actionsHeading.hidden = game.phase.type === "GameOver";
  }
  renderChoices(game);
  els.feed.replaceChildren(
    ...game.events.map((event, index) => {
      const li = document.createElement("li");
      const n = document.createElement("span");
      n.className = "feed-n";
      n.textContent = String(index + 1).padStart(2, "0");
      const text = document.createElement("span");
      text.textContent = event.text;
      li.append(n, text);
      return li;
    }),
  );
  els.feed.scrollTop = els.feed.scrollHeight;
  els.rematch.hidden = game.phase.type !== "GameOver";
  paintStatus("Connected");
}

function exchangeSignatureFor(game) {
  if (
    game.phase.type === "AwaitingExchangeSelection" &&
    game.phase.playerId === game.youId &&
    game.phase.pool
  ) {
    return `${game.turn}:${game.phase.keepCount}:${game.phase.pool.join("|")}`;
  }
  return "";
}

function paintExchangeButton(button, character, index) {
  const kept = exchangeKeep.has(index);
  button.setAttribute("aria-pressed", kept ? "true" : "false");
  button.replaceChildren(
    emblemImg(character),
    document.createTextNode(`${index + 1}. ${character}${kept ? " [keep]" : ""}`),
  );
}

function syncExchangeConfirm(game) {
  const keepCount = game?.phase?.keepCount ?? 0;
  els.exchangeConfirm.disabled =
    !game ||
    game.phase.type !== "AwaitingExchangeSelection" ||
    game.phase.playerId !== game.youId ||
    exchangeKeep.size !== keepCount;
}

function toggleExchangeIndex(index) {
  if (!latestGame || latestGame.phase.type !== "AwaitingExchangeSelection") return;
  if (latestGame.phase.playerId !== latestGame.youId || !latestGame.phase.pool) return;
  if (index < 0 || index >= latestGame.phase.pool.length) return;
  if (exchangeKeep.has(index)) exchangeKeep.delete(index);
  else if (exchangeKeep.size < latestGame.phase.keepCount) exchangeKeep.add(index);
  [...els.exchangePool.children].forEach((button, buttonIndex) => {
    paintExchangeButton(button, latestGame.phase.pool[buttonIndex], buttonIndex);
  });
  syncExchangeConfirm(latestGame);
}

function renderChoices(game) {
  const signature = exchangeSignatureFor(game);
  if (signature !== exchangeSignature) {
    exchangeKeep = new Set();
    exchangeSignature = signature;
  }

  els.choices.replaceChildren();
  els.exchange.hidden = true;
  els.exchangePool.replaceChildren();
  els.exchangeConfirm.disabled = true;

  if (signature) {
    els.exchange.hidden = false;
    els.exchangePool.replaceChildren(
      ...game.phase.pool.map((character, index) => {
        const button = document.createElement("button");
        button.type = "button";
        paintExchangeButton(button, character, index);
        button.addEventListener("click", () => toggleExchangeIndex(index));
        return button;
      }),
    );
    syncExchangeConfirm(game);
    return;
  }

  game.legal.forEach((choice, index) => {
    const button = document.createElement("button");
    button.type = "button";
    if (isDangerChoice(choice)) button.classList.add("danger");
    const idx = document.createElement("span");
    idx.className = "choice-index";
    idx.textContent = String(index + 1).padStart(2, "0");
    const label = document.createElement("span");
    label.className = "choice-label";
    label.textContent = choice.label;
    button.append(idx, label);
    button.addEventListener("click", () => sendChoice(choice));
    els.choices.append(button);
  });

  if (game.legal.length === 0 && game.phase.type !== "GameOver") {
    const wait = document.createElement("p");
    wait.className = "note";
    wait.textContent = "Waiting for other players.";
    els.choices.append(wait);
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
  if (latestGame.phase.playerId !== latestGame.youId || !latestGame.phase.pool) return;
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

document.getElementById("create-form").addEventListener("submit", (event) => {
  event.preventDefault();
  send({ type: "create", name: els.name.value });
});
document.getElementById("join-form").addEventListener("submit", (event) => {
  event.preventDefault();
  send({ type: "join", room: els.room.value, name: els.name.value });
});

document.addEventListener("keydown", (event) => {
  if (event.target instanceof HTMLInputElement) return;
  if (event.ctrlKey || event.metaKey || event.altKey || event.repeat || event.isComposing) return;
  if (!latestGame) return;
  const key = event.key.toLowerCase();
  const exchanging =
    latestGame.phase.type === "AwaitingExchangeSelection" &&
    latestGame.phase.playerId === latestGame.youId &&
    latestGame.phase.pool;
  if (exchanging) {
    if (key >= "1" && key <= "9") {
      event.preventDefault();
      toggleExchangeIndex(Number(key) - 1);
      return;
    }
    if (key === "enter") {
      event.preventDefault();
      confirmExchange();
    }
    return;
  }
  if (key >= "1" && key <= "9") {
    const choice = latestGame.legal[Number(key) - 1];
    if (choice) sendChoice(choice);
    return;
  }
  if (key === "c") {
    const challenge = latestGame.legal.find((c) => c.type === "Challenge");
    if (challenge) sendChoice(challenge);
  }
  if (key === "p") {
    const pass = latestGame.legal.find((c) => c.type === "Pass");
    if (pass) sendChoice(pass);
  }
  if (key === "b") {
    const block = latestGame.legal.find((c) => c.type === "Block");
    if (block) sendChoice(block);
  }
  if (key === "enter") confirmExchange();
});

const params = new URLSearchParams(location.search);
if (params.get("room")) {
  els.room.value = params.get("room").toUpperCase();
}
if (session?.name) {
  els.name.value = session.name;
}

connect();
render();
