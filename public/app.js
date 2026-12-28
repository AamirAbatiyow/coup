const STORAGE_KEY = "coup.session";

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
  phaseBanner: document.getElementById("phase-banner"),
  phaseHeader: document.getElementById("phase-header"),
  meta: document.getElementById("meta"),
  players: document.getElementById("players"),
  yourCards: document.getElementById("your-cards"),
  choices: document.getElementById("choices"),
  exchange: document.getElementById("exchange"),
  exchangeNote: document.getElementById("exchange-note"),
  exchangePool: document.getElementById("exchange-pool"),
  exchangeError: document.getElementById("exchange-error"),
  exchangeConfirm: document.getElementById("exchange-confirm"),
  feed: document.getElementById("feed"),
  rematch: document.getElementById("rematch"),
};

let ws;
let session = loadSession();
let latestLobby = null;
let latestGame = null;
let exchangeKeep = new Set();
let exchangePoolKey = "";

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
    const message = JSON.parse(event.data);
    onMessage(message);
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
    history.replaceState(null, "", "/");
    render();
    return;
  }
  if (message.type === "lobby") {
    latestLobby = message.lobby;
    latestGame = null;
    render();
    return;
  }
  if (message.type === "state") {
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

function phaseTone(game) {
  const phase = game.phase;
  if (phase.type === "GameOver") return "win";
  if (phase.type === "AwaitingInfluenceLoss") return "danger";
  if (phase.type === "AwaitingActionResponse" && phase.window === "challenge") {
    return "challenge";
  }
  if (
    phase.type === "AwaitingBlockResponse" ||
    (phase.type === "AwaitingActionResponse" && phase.window === "block")
  ) {
    return "block";
  }
  if (phase.type === "AwaitingAction" && phase.playerId === game.youId) return "you";
  if (
    (phase.type === "AwaitingAction" && phase.playerId !== game.youId) ||
    (phase.type === "AwaitingExchangeSelection" && phase.playerId !== game.youId)
  ) {
    return "wait";
  }
  if (phase.type === "AwaitingExchangeSelection") return "you";
  return "wait";
}

function describeAction(action) {
  if (action.targetId) return `${action.type} → ${playerName(action.targetId)}`;
  return action.type;
}

function stampSrc(character) {
  return `/stamps/${String(character).toLowerCase()}.svg`;
}

function makeStamp(character, options = {}) {
  const wrap = document.createElement("div");
  wrap.className = `stamp-card${options.revealed ? " revealed" : ""}${
    options.facedown ? " facedown" : ""
  }`;
  const img = document.createElement("img");
  img.className = "role";
  if (options.facedown) {
    img.src = "/stamps/facedown.svg";
    img.alt = "Face-down influence";
  } else {
    img.src = stampSrc(character);
    img.alt = character;
  }
  wrap.append(img);
  if (options.revealed) {
    const exposed = document.createElement("img");
    exposed.className = "exposed";
    exposed.src = "/stamps/exposed.svg";
    exposed.alt = "Exposed";
    wrap.append(exposed);
  }
  return wrap;
}

function makeCoinChip(count) {
  const chip = document.createElement("span");
  chip.className = "coin-chip";
  const img = document.createElement("img");
  img.src = "/stamps/coin.svg";
  img.alt = "";
  const text = document.createElement("span");
  text.textContent = `${count} ${count === 1 ? "coin" : "coins"}`;
  chip.append(img, text);
  return chip;
}

function badge(text, extra) {
  const span = document.createElement("span");
  span.className = `badge${extra ? ` ${extra}` : ""}`;
  span.textContent = text;
  return span;
}

function render() {
  const inRoom = Boolean(latestLobby);
  const inGame = Boolean(latestGame);
  els.home.hidden = inRoom;
  els.lobby.hidden = !inRoom || inGame;
  els.game.hidden = !inGame;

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
      li.className = "seat";
      const name = document.createElement("span");
      name.className = "seat-name";
      name.textContent = seat.name;
      li.append(name);
      if (seat.host) li.append(badge("host", "badge-host"));
      if (seat.bot) li.append(badge("bot", "badge-bot"));
      if (!seat.connected && !seat.bot) li.append(badge("disconnected", "badge-down"));
      if (seat.id === lobby.youId) li.append(badge("you", "badge-you"));
      if (seat.bot && lobby.youId === lobby.hostId) {
        const remove = document.createElement("button");
        remove.type = "button";
        remove.className = "btn btn-small";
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
    addBot.className = "btn";
    addBot.textContent = "Add Bot";
    addBot.addEventListener("click", () => send({ type: "addBot" }));
    els.lobbyActions.append(addBot);

    const start = document.createElement("button");
    start.type = "button";
    start.id = "start-game";
    start.className = "btn btn-acid";
    start.textContent = "Start game";
    start.disabled = !lobby.canStart;
    start.addEventListener("click", () => send({ type: "start" }));
    els.lobbyActions.append(start);
  }
  const leave = document.createElement("button");
  leave.type = "button";
  leave.className = "btn";
  leave.textContent = "Leave";
  leave.addEventListener("click", () => send({ type: "leave" }));
  els.lobbyActions.append(leave);
  els.status.textContent = "Connected";
}

function renderGame() {
  const game = latestGame;
  const you = game.players.find((p) => p.id === game.youId);
  els.phaseHeader.textContent = phaseText(game);
  els.phaseBanner.dataset.tone = phaseTone(game);
  els.meta.textContent = `Turn ${game.turn} · Court ${game.deckCount} · Treasury ${game.treasury}${
    game.seed != null ? ` · Seed ${game.seed}` : ""
  }${game.twoPlayerStartingCoinRule ? " · 2-player starting-coin rule" : ""}`;

  els.players.replaceChildren(
    ...game.players.map((p) => {
      const li = document.createElement("li");
      li.className = "player-card";
      if (p.id === game.youId) li.classList.add("you");
      if (!p.alive) li.classList.add("dead");

      const top = document.createElement("div");
      top.className = "player-top";
      const name = document.createElement("div");
      name.className = "player-name";
      name.textContent = p.name;
      top.append(name, makeCoinChip(p.coins));
      li.append(top);

      const flags = document.createElement("div");
      flags.className = "row";
      if (p.id === game.youId) flags.append(badge("you", "badge-you"));
      if (!p.alive) flags.append(badge("eliminated", "badge-down"));
      if (game.phase.type === "AwaitingAction" && game.phase.playerId === p.id) {
        flags.append(badge("acting", "badge-host"));
      }
      li.append(flags);

      const row = document.createElement("div");
      row.className = "influence-row";
      for (let i = 0; i < p.faceDownCount; i++) {
        if (p.id === game.youId && p.influence?.[i]) {
          row.append(makeStamp(p.influence[i]));
        } else {
          row.append(makeStamp(null, { facedown: true }));
        }
      }
      for (const character of p.revealed) {
        row.append(makeStamp(character, { revealed: true }));
      }
      li.append(row);
      return li;
    }),
  );

  els.yourCards.replaceChildren();
  if (you?.influence?.length) {
    for (const character of you.influence) {
      els.yourCards.append(makeStamp(character));
    }
  } else {
    const empty = document.createElement("p");
    empty.textContent = you?.alive
      ? "(none)"
      : "You are spectating. Hidden cards stay hidden.";
    els.yourCards.append(empty);
  }

  renderChoices(game);
  if (
    !(
      game.phase.type === "AwaitingExchangeSelection" &&
      game.phase.playerId === game.youId &&
      game.phase.pool
    )
  ) {
    els.exchangePool.replaceChildren();
  }
  els.feed.replaceChildren(
    ...game.events.map((event) => {
      const li = document.createElement("li");
      li.textContent = event.text;
      li.className = classifyEvent(event.text);
      return li;
    }),
  );
  els.feed.scrollTop = els.feed.scrollHeight;
  els.rematch.hidden = game.phase.type !== "GameOver";
  els.status.textContent = "Connected";
}

function classifyEvent(text) {
  const lower = text.toLowerCase();
  if (lower.includes(" wins")) return "event-win";
  if (
    lower.includes(" reveals ") ||
    lower.includes(" proves ") ||
    lower.includes("must lose") ||
    lower.includes("loses an influence") ||
    lower.includes("loses influence")
  ) {
    return "event-reveal";
  }
  if (lower.includes(" challenges ")) return "event-challenge";
  if (lower.includes(" blocks ") || lower.includes("waiting for blocks")) {
    return "event-block";
  }
  if (lower.includes("coup")) return "event-coup";
  if (lower.includes("assassinat")) return "event-assassinate";
  return "";
}

function choiceClass(choice) {
  if (choice.type === "Challenge") return "choice choice-challenge";
  if (choice.type === "Pass") return "choice choice-pass";
  if (choice.type === "Block") return "choice choice-block";
  if (choice.type === "LoseInfluence") return "choice choice-loseinfluence";
  if (choice.type === "Exchange") return "choice choice-exchange";
  if (choice.type === "DeclareAction") {
    return `choice choice-${choice.action.type.toLowerCase()}`;
  }
  return "choice";
}

function choiceKicker(choice) {
  if (choice.type === "Challenge") return "Challenge";
  if (choice.type === "Block") return "Block";
  if (choice.type === "Pass") return "Pass";
  if (choice.type === "LoseInfluence") return "Reveal";
  if (choice.type === "DeclareAction") {
    return choice.action.type === "ForeignAid" ? "Foreign Aid" : choice.action.type;
  }
  return choice.type;
}

function choiceStamp(choice) {
  if (choice.type === "DeclareAction") {
    const claim = {
      Tax: "Duke",
      Assassinate: "Assassin",
      Steal: "Captain",
      Exchange: "Ambassador",
    }[choice.action.type];
    if (claim) return stampSrc(claim);
    if (choice.action.type === "Income" || choice.action.type === "ForeignAid") {
      return "/stamps/coin.svg";
    }
  }
  if (choice.type === "Block") return stampSrc(choice.claim);
  if (choice.type === "LoseInfluence") return stampSrc(choice.character);
  return null;
}

function choiceHotkeys(choice, index, game) {
  const keys = [];
  if (index < 9) keys.push(String(index + 1));
  if (choice.type === "Challenge") keys.push("C");
  if (choice.type === "Pass") keys.push("P");
  if (choice.type === "Block") {
    const firstBlock = game.legal.findIndex((c) => c.type === "Block");
    if (firstBlock === index) keys.push("B");
  }
  return keys;
}

function exchangeIsLocal(game) {
  return (
    game?.phase.type === "AwaitingExchangeSelection" &&
    game.phase.playerId === game.youId &&
    Array.isArray(game.phase.pool)
  );
}

function setExchangeError(message) {
  els.exchangeError.hidden = !message;
  els.exchangeError.textContent = message || "";
  if (!message && ws?.readyState === WebSocket.OPEN) {
    els.status.textContent = "Connected";
  }
}

function updateExchangeNote(game) {
  const keepCount = game.phase.keepCount ?? 0;
  els.exchangeNote.textContent = `Keep ${keepCount} card${keepCount === 1 ? "" : "s"}. Court draws are included. Kept ${exchangeKeep.size} of ${keepCount}.`;
}

function paintExchangeStamp(button, character, index) {
  const kept = exchangeKeep.has(index);
  button.setAttribute("aria-pressed", kept ? "true" : "false");
  const label = button.querySelector("span");
  if (label) label.textContent = `${index + 1}. ${character}${kept ? " [keep]" : ""}`;
}

function toggleExchangeCard(index) {
  const game = latestGame;
  if (!exchangeIsLocal(game)) return;
  const pool = game.phase.pool;
  if (index < 0 || index >= pool.length) return;
  const keepCount = game.phase.keepCount ?? 0;
  if (exchangeKeep.has(index)) {
    exchangeKeep.delete(index);
    setExchangeError("");
  } else if (exchangeKeep.size < keepCount) {
    exchangeKeep.add(index);
    setExchangeError("");
  } else {
    setExchangeError("Unkeep a card to choose another.");
    return;
  }
  const button = els.exchangePool.children[index];
  if (button) paintExchangeStamp(button, pool[index], index);
  updateExchangeNote(game);
}

function renderChoices(game) {
  els.choices.replaceChildren();
  els.choices.classList.remove("choices-stack");

  if (exchangeIsLocal(game)) {
    const nextKey = `${game.phase.keepCount}:${game.phase.pool.join("|")}`;
    if (nextKey !== exchangePoolKey) {
      exchangeKeep = new Set();
      exchangePoolKey = nextKey;
      setExchangeError("");
    }
    const focusedIndex = [...els.exchangePool.children].indexOf(document.activeElement);
    els.exchange.hidden = false;
    updateExchangeNote(game);
    els.exchangePool.replaceChildren(
      ...game.phase.pool.map((character, index) => {
        const button = document.createElement("button");
        button.type = "button";
        button.className = "stamp-pick";
        const img = document.createElement("img");
        img.src = stampSrc(character);
        img.alt = "";
        const label = document.createElement("span");
        button.append(img, label);
        paintExchangeStamp(button, character, index);
        button.addEventListener("click", () => toggleExchangeCard(index));
        return button;
      }),
    );
    if (focusedIndex >= 0) els.exchangePool.children[focusedIndex]?.focus();
    return;
  }

  els.exchange.hidden = true;
  exchangeKeep = new Set();
  exchangePoolKey = "";
  setExchangeError("");

  const responseOnly =
    game.legal.length > 0 &&
    game.legal.every((choice) =>
      ["Challenge", "Block", "Pass", "LoseInfluence"].includes(choice.type),
    );
  if (responseOnly) els.choices.classList.add("choices-stack");

  game.legal.forEach((choice, index) => {
    const button = document.createElement("button");
    button.type = "button";
    button.className = choiceClass(choice);
    button.setAttribute("aria-label", `${index + 1}. ${choice.label}`);
    const stamp = choiceStamp(choice);
    if (stamp) {
      const img = document.createElement("img");
      img.className = "choice-stamp";
      img.src = stamp;
      img.alt = "";
      button.append(img);
    }
    const text = document.createElement("span");
    const kicker = document.createElement("span");
    kicker.className = "choice-kicker";
    kicker.textContent = choiceKicker(choice);
    const label = document.createElement("span");
    label.className = "choice-label";
    label.textContent = choice.label;
    text.append(kicker, label);
    button.append(text);
    for (const key of choiceHotkeys(choice, index, game)) {
      const kbd = document.createElement("span");
      kbd.className = "kbd";
      kbd.setAttribute("aria-hidden", "true");
      kbd.textContent = key;
      button.append(kbd);
    }
    button.addEventListener("click", () => sendChoice(choice));
    els.choices.append(button);
  });

  if (game.legal.length === 0 && game.phase.type !== "GameOver") {
    const wait = document.createElement("p");
    wait.className = "help";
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
  if (latestGame.phase.playerId !== latestGame.youId) return;
  const keepCount = latestGame.phase.keepCount ?? 0;
  if (exchangeKeep.size !== keepCount) {
    setExchangeError(`Keep exactly ${keepCount} card(s)`);
    return;
  }
  setExchangeError("");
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
  const key = event.key.toLowerCase();
  if (exchangeIsLocal(latestGame) && !els.exchange.hidden) {
    if (key >= "1" && key <= "9") {
      event.preventDefault();
      toggleExchangeCard(Number(key) - 1);
      return;
    }
    if (key === "enter") {
      event.preventDefault();
      confirmExchange();
      return;
    }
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
