const STORAGE_KEY = "coup.session";
const ROLE_FILE = {
  Duke: "duke",
  Assassin: "assassin",
  Captain: "captain",
  Ambassador: "ambassador",
  Contessa: "contessa",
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
  choices: document.getElementById("choices"),
  actionDock: document.querySelector(".action-dock"),
  challengeBar: document.getElementById("challenge-bar"),
  challengeCopy: document.getElementById("challenge-copy"),
  challengeActions: document.getElementById("challenge-actions"),
  exchange: document.getElementById("exchange"),
  exchangePool: document.getElementById("exchange-pool"),
  exchangeConfirm: document.getElementById("exchange-confirm"),
  exchangeHelp: document.getElementById("exchange-help"),
  feed: document.getElementById("feed"),
  rematch: document.getElementById("rematch"),
};

let ws;
let session = loadSession();
let latestLobby = null;
let latestGame = null;
let exchangeKeep = new Set();
let exchangeKey = "";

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

function describeAction(action) {
  if (action.targetId) return `${action.type} → ${playerName(action.targetId)}`;
  return action.type;
}

function roleSrc(character) {
  const file = ROLE_FILE[character] || "back";
  return `/cards/${file}.svg`;
}

function coinRow(count) {
  const wrap = document.createElement("div");
  wrap.className = "coin-row";
  const shown = Math.min(count, 12);
  for (let i = 0; i < shown; i += 1) {
    const chip = document.createElement("span");
    chip.className = "coin-chip";
    chip.setAttribute("aria-hidden", "true");
    wrap.append(chip);
  }
  const label = document.createElement("span");
  label.className = "coin-count";
  label.textContent = `${count} ${count === 1 ? "coin" : "coins"}`;
  wrap.append(label);
  return wrap;
}

function faceDownRow(count) {
  const wrap = document.createElement("div");
  wrap.className = "influence-row";
  for (let i = 0; i < count; i += 1) {
    const card = document.createElement("span");
    card.className = "mini-card";
    card.style.backgroundImage = "url('/cards/back.svg')";
    card.title = "Face-down influence";
    wrap.append(card);
  }
  if (count === 0) {
    const none = document.createElement("span");
    none.className = "spectator-note";
    none.textContent = "No influence";
    wrap.append(none);
  }
  return wrap;
}

function revealedRow(revealed) {
  const wrap = document.createElement("div");
  wrap.className = "revealed-row";
  if (!revealed.length) {
    const none = document.createElement("span");
    none.className = "spectator-note";
    none.textContent = "None revealed";
    wrap.append(none);
    return wrap;
  }
  revealed.forEach((character) => {
    const figure = document.createElement("figure");
    figure.className = "revealed-card";
    const img = document.createElement("img");
    img.src = roleSrc(character);
    img.alt = `${character}, revealed`;
    const caption = document.createElement("figcaption");
    caption.textContent = character;
    figure.append(img, caption);
    wrap.append(figure);
  });
  return wrap;
}

function activePlayerId(game) {
  const phase = game.phase;
  if (phase.type === "AwaitingAction") return phase.playerId;
  if (phase.type === "AwaitingInfluenceLoss") return phase.playerId;
  if (phase.type === "AwaitingExchangeSelection") return phase.playerId;
  if (phase.type === "AwaitingBlockResponse") return phase.blockerId;
  if (phase.type === "AwaitingActionResponse") return phase.actorId;
  return null;
}

function render() {
  const inRoom = Boolean(latestLobby);
  const inGame = Boolean(latestGame);
  els.home.hidden = inRoom;
  els.lobby.hidden = !inRoom || inGame;
  els.game.hidden = !inGame;
  document.body.classList.toggle("in-game", inGame);

  if (!inRoom) {
    els.status.textContent = ws?.readyState === WebSocket.OPEN ? "Connected" : els.status.textContent;
    els.exchange.hidden = true;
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
      const meta = document.createElement("div");
      const name = document.createElement("div");
      name.className = "seat-meta";
      name.textContent = seat.name;
      if (seat.host) name.append(badge("host"));
      if (seat.bot) name.append(badge("bot"));
      if (!seat.connected && !seat.bot) name.append(badge("disconnected"));
      if (seat.id === lobby.youId) name.append(badge("you"));
      meta.append(name);
      li.append(meta);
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
    start.className = "btn btn-gold";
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

function badge(text) {
  const span = document.createElement("span");
  span.className = "badge";
  span.textContent = text;
  return span;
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
      if (p.id === activeId) li.classList.add("active-turn");

      const name = document.createElement("div");
      name.className = "player-name";
      name.textContent = p.name;
      if (p.id === game.youId) name.append(badge("you"));
      if (!p.alive) name.append(badge("spectator"));

      li.append(name, coinRow(p.coins), faceDownRow(p.faceDownCount), revealedRow(p.revealed));
      return li;
    }),
  );

  els.yourCards.replaceChildren();
  if (you?.influence?.length) {
    you.influence.forEach((character) => {
      const figure = document.createElement("figure");
      figure.className = "hand-card";
      const img = document.createElement("img");
      img.className = "role-card";
      img.src = roleSrc(character);
      img.alt = `Your ${character}`;
      figure.append(img);
      els.yourCards.append(figure);
    });
  } else {
    const note = document.createElement("p");
    note.className = "spectator-note";
    note.textContent = you?.alive
      ? "(none)"
      : "You are spectating. Hidden cards stay hidden.";
    els.yourCards.append(note);
  }

  renderChoices(game);
  els.feed.replaceChildren(
    ...game.events.map((event) => {
      const li = document.createElement("li");
      li.textContent = event.text;
      return li;
    }),
  );
  els.feed.scrollTop = els.feed.scrollHeight;
  els.rematch.hidden = game.phase.type !== "GameOver";
  els.status.textContent = "Connected";
}

function isResponsePhase(game) {
  return (
    game.phase.type === "AwaitingActionResponse" ||
    game.phase.type === "AwaitingBlockResponse"
  );
}

function choiceButton(choice, index) {
  const button = document.createElement("button");
  button.type = "button";
  button.textContent = `${index + 1}. ${choice.label}`;
  if (choice.type === "Challenge") button.classList.add("challenge");
  if (choice.type === "Pass") button.classList.add("btn");
  button.addEventListener("click", () => sendChoice(choice));
  return button;
}

function renderChoices(game) {
  els.choices.replaceChildren();
  els.challengeActions.replaceChildren();
  els.challengeBar.hidden = true;
  els.actionDock.hidden = false;
  els.exchange.hidden = true;
  els.exchangeConfirm.disabled = true;

  if (
    game.phase.type === "AwaitingExchangeSelection" &&
    game.phase.playerId === game.youId &&
    game.phase.pool
  ) {
    const keepCount = game.phase.keepCount ?? 0;
    const nextKey = `${game.turn}:${game.phase.pool.join(",")}:${keepCount}`;
    if (exchangeKey !== nextKey) {
      exchangeKeep = new Set();
      exchangeKey = nextKey;
    }
    els.exchange.hidden = false;
    els.exchangeHelp.textContent = `Keep exactly ${keepCount} card${keepCount === 1 ? "" : "s"}. Court draws are included.`;
    els.exchangePool.replaceChildren(
      ...game.phase.pool.map((character, index) => {
        const button = document.createElement("button");
        button.type = "button";
        button.className = "exchange-card";
        const kept = exchangeKeep.has(index);
        button.setAttribute("aria-pressed", kept ? "true" : "false");
        button.classList.toggle("keep", kept);
        const img = document.createElement("img");
        img.className = "role-card";
        img.src = roleSrc(character);
        img.alt = `${index + 1}. ${character}`;
        button.append(img);
        button.addEventListener("click", () => toggleExchangeKeep(index, keepCount));
        return button;
      }),
    );
    els.exchangeConfirm.disabled = exchangeKeep.size !== keepCount;
    return;
  }

  exchangeKeep = new Set();
  exchangeKey = "";

  if (isResponsePhase(game) && game.legal.length) {
    els.challengeBar.hidden = false;
    els.actionDock.hidden = true;
    els.challengeCopy.textContent = phaseText(game);
    game.legal.forEach((choice, index) => {
      els.challengeActions.append(choiceButton(choice, index));
    });
    return;
  }

  game.legal.forEach((choice, index) => {
    els.choices.append(choiceButton(choice, index));
  });

  if (game.legal.length === 0 && game.phase.type !== "GameOver") {
    const wait = document.createElement("p");
    wait.className = "wait-copy";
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

function isLocalExchange(game) {
  return (
    game?.phase.type === "AwaitingExchangeSelection" &&
    game.phase.playerId === game.youId &&
    Array.isArray(game.phase.pool)
  );
}

function toggleExchangeKeep(index, keepCount) {
  if (exchangeKeep.has(index)) exchangeKeep.delete(index);
  else if (exchangeKeep.size < keepCount) exchangeKeep.add(index);
  const buttons = [...els.exchangePool.querySelectorAll(".exchange-card")];
  buttons.forEach((button, buttonIndex) => {
    const kept = exchangeKeep.has(buttonIndex);
    button.setAttribute("aria-pressed", kept ? "true" : "false");
    button.classList.toggle("keep", kept);
  });
  els.exchangeConfirm.disabled = exchangeKeep.size !== keepCount;
}

function confirmExchange() {
  if (!isLocalExchange(latestGame)) return;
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
  if (event.metaKey || event.ctrlKey || event.altKey) return;
  if (!latestGame) return;
  const key = event.key.toLowerCase();
  if (isLocalExchange(latestGame)) {
    if (key >= "1" && key <= "9") {
      const index = Number(key) - 1;
      if (index < latestGame.phase.pool.length) {
        toggleExchangeKeep(index, latestGame.phase.keepCount ?? 0);
      }
      event.preventDefault();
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
