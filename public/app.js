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

function setStatus(text, kind) {
  els.status.textContent = text;
  els.status.classList.toggle("is-error", kind === "error");
  els.status.classList.toggle("is-down", kind === "down");
}

function showError(message) {
  els.homeError.hidden = !message;
  els.homeError.textContent = message || "";
  if (message) setStatus(message, "error");
}

function connect() {
  const proto = location.protocol === "https:" ? "wss" : "ws";
  ws = new WebSocket(`${proto}://${location.host}/ws`);
  ws.addEventListener("open", () => {
    setStatus("Connected");
    if (session?.room && session?.token) {
      send({ type: "reconnect", room: session.room, token: session.token });
    }
  });
  ws.addEventListener("message", (event) => {
    const message = JSON.parse(event.data);
    onMessage(message);
  });
  ws.addEventListener("close", () => {
    setStatus("Disconnected. Retrying…", "down");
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

function badgeSrc(character) {
  const file = ROLE_FILE[character];
  return file ? `/badges/${file}.svg` : "/badges/card-back.svg";
}

function roleClass(character) {
  return character ? `role-${String(character).toLowerCase()}` : "";
}

function featuredId(game) {
  const phase = game.phase;
  switch (phase.type) {
    case "AwaitingAction":
      return phase.playerId;
    case "AwaitingActionResponse":
      return phase.actorId;
    case "AwaitingBlockResponse":
      return phase.blockerId;
    case "AwaitingInfluenceLoss":
    case "AwaitingExchangeSelection":
      return phase.playerId;
    case "GameOver":
      return phase.winnerId;
    default:
      return null;
  }
}

function makeChip(text, extra) {
  const span = document.createElement("span");
  span.className = `chip ${extra || ""}`.trim();
  span.textContent = text;
  return span;
}

function makeCardImg(character, hidden) {
  const img = document.createElement("img");
  img.src = hidden ? "/badges/card-back.svg" : badgeSrc(character);
  img.alt = hidden ? "Hidden influence" : character;
  return img;
}

function render() {
  const inRoom = Boolean(latestLobby);
  const inGame = Boolean(latestGame);
  els.home.hidden = inRoom;
  els.lobby.hidden = !inRoom || inGame;
  els.game.hidden = !inGame;

  if (!inRoom) {
    if (ws?.readyState === WebSocket.OPEN) setStatus("Connected");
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
      li.className = "seat-card";
      const head = document.createElement("div");
      head.className = "seat-head";
      const name = document.createElement("span");
      name.className = "seat-name";
      name.textContent = seat.name;
      const badges = document.createElement("div");
      badges.className = "badges";
      if (seat.host) badges.append(makeChip("host", "host"));
      if (seat.bot) badges.append(makeChip("bot", "bot"));
      if (!seat.connected && !seat.bot) badges.append(makeChip("disconnected", "down"));
      if (seat.id === lobby.youId) badges.append(makeChip("you", "you"));
      head.append(name, badges);
      li.append(head);
      if (seat.bot && lobby.youId === lobby.hostId) {
        const remove = document.createElement("button");
        remove.type = "button";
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
  leave.textContent = "Leave";
  leave.addEventListener("click", () => send({ type: "leave" }));
  els.lobbyActions.append(leave);
  setStatus("Connected");
}

function renderGame() {
  const game = latestGame;
  const you = game.players.find((p) => p.id === game.youId);
  const featured = featuredId(game);
  const yourTurn = game.legal.length > 0;
  els.phaseHeader.textContent = phaseText(game);
  els.meta.textContent = `Turn ${game.turn} · Court ${game.deckCount} · Treasury ${game.treasury}${
    game.seed != null ? ` · Seed ${game.seed}` : ""
  }${game.twoPlayerStartingCoinRule ? " · 2-player starting-coin rule" : ""}`;

  els.players.dataset.count = String(game.players.length);
  els.players.replaceChildren(
    ...game.players.map((p) => {
      const li = document.createElement("li");
      li.className = "player-seat";
      if (p.id === game.youId) li.classList.add("you");
      if (!p.alive) li.classList.add("dead");
      if (p.id === featured) {
        li.classList.add("acting");
        if (!yourTurn) li.classList.add("waiting-others");
        if (game.phase.type === "GameOver") li.classList.add("winner");
      }

      const head = document.createElement("div");
      head.className = "player-head";
      const name = document.createElement("span");
      name.className = "player-name";
      name.textContent = p.name;
      const badges = document.createElement("div");
      badges.className = "badges";
      if (p.id === game.youId) badges.append(makeChip("you", "you"));
      if (!p.alive) badges.append(makeChip("eliminated", "down"));
      if (p.id === featured && game.phase.type !== "GameOver") {
        badges.append(makeChip(yourTurn && p.id === game.youId ? "your turn" : "in focus", "you"));
      }
      if (p.id === featured && game.phase.type === "GameOver") {
        badges.append(makeChip("winner", "host"));
      }
      head.append(name, badges);

      const coins = document.createElement("div");
      coins.className = "coin-row";
      const coinIcon = document.createElement("img");
      coinIcon.src = "/badges/coin.svg";
      coinIcon.alt = "";
      const coinText = document.createElement("span");
      coinText.textContent = `${p.coins} ${p.coins === 1 ? "coin" : "coins"}`;
      coins.append(coinIcon, coinText);

      const hidden = document.createElement("div");
      hidden.className = "influence-row";
      if (p.id === game.youId && p.influence?.length) {
        hidden.setAttribute("aria-label", "Your influence");
        for (const character of p.influence) {
          hidden.append(makeCardImg(character, false));
        }
      } else {
        hidden.setAttribute("aria-label", `${p.faceDownCount} face-down influence`);
        for (let i = 0; i < p.faceDownCount; i++) {
          hidden.append(makeCardImg(null, true));
        }
      }

      const revealed = document.createElement("div");
      revealed.className = "revealed-row";
      if (p.revealed.length) {
        for (const character of p.revealed) {
          revealed.append(makeCardImg(character, false));
        }
      }

      li.append(head, coins, hidden);
      if (p.revealed.length) li.append(revealed);
      return li;
    }),
  );

  els.yourCards.replaceChildren();
  if (you?.influence?.length) {
    for (const character of you.influence) {
      els.yourCards.append(makeCardImg(character, false));
    }
  } else {
    const empty = document.createElement("p");
    empty.className = "wait-copy";
    empty.textContent = you?.alive
      ? "(none)"
      : "You are spectating. Hidden cards stay hidden.";
    els.yourCards.append(empty);
  }

  renderChoices(game);
  els.feed.replaceChildren(
    ...game.events.map((event) => {
      const li = document.createElement("li");
      li.textContent = event.text;
      if (/challenge|coup|assassin|eliminat|wins/i.test(event.text)) {
        li.classList.add("hot");
      }
      return li;
    }),
  );
  els.feed.scrollTop = els.feed.scrollHeight;
  els.rematch.hidden = game.phase.type !== "GameOver";
  setStatus("Connected");
}

function classifyChoice(choice) {
  if (choice.type === "Challenge") return "btn-challenge";
  if (choice.type === "Pass") return "btn-pass";
  if (choice.type === "Block") return `btn-block ${roleClass(choice.claim)}`;
  if (choice.type === "LoseInfluence") return `choice-card ${roleClass(choice.character)}`;
  if (choice.type === "DeclareAction") {
    const action = choice.action?.type;
    if (action === "Coup" || action === "Assassinate") return "btn-danger";
    if (action === "Tax") return "role-duke";
    if (action === "Steal") return "role-captain";
    if (action === "Exchange") return "role-ambassador";
  }
  return "";
}

function shortcutFor(choice, index) {
  if (index < 9) return String(index + 1);
  if (choice.type === "Challenge") return "C";
  if (choice.type === "Pass") return "P";
  if (choice.type === "Block") return "B";
  return "";
}

function renderChoices(game) {
  els.choices.replaceChildren();
  els.exchange.hidden = true;
  exchangeKeep = new Set();
  els.exchangeConfirm.disabled = true;

  if (
    game.phase.type === "AwaitingExchangeSelection" &&
    game.phase.playerId === game.youId &&
    game.phase.pool
  ) {
    els.exchange.hidden = false;
    const keepCount = game.phase.keepCount ?? 0;
    els.exchangePool.replaceChildren(
      ...game.phase.pool.map((character, index) => {
        const button = document.createElement("button");
        button.type = "button";
        button.className = `exchange-card ${roleClass(character)}`;
        button.setAttribute("aria-pressed", "false");
        button.append(makeCardImg(character, false));
        const label = document.createElement("span");
        label.textContent = `${index + 1}. ${character}`;
        button.append(label);
        button.addEventListener("click", () => {
          if (exchangeKeep.has(index)) exchangeKeep.delete(index);
          else if (exchangeKeep.size < keepCount) exchangeKeep.add(index);
          button.setAttribute(
            "aria-pressed",
            exchangeKeep.has(index) ? "true" : "false",
          );
          label.textContent = `${index + 1}. ${character}${
            exchangeKeep.has(index) ? " · keep" : ""
          }`;
          els.exchangeConfirm.disabled = exchangeKeep.size !== keepCount;
        });
        return button;
      }),
    );
    return;
  }

  game.legal.forEach((choice, index) => {
    const button = document.createElement("button");
    button.type = "button";
    button.className = classifyChoice(choice);
    const key = shortcutFor(choice, index);
    if (key) {
      const cap = document.createElement("span");
      cap.className = "keycap";
      cap.textContent = key;
      button.append(cap);
    }
    if (choice.type === "LoseInfluence") {
      button.append(makeCardImg(choice.character, false));
    }
    if (choice.type === "Block") {
      button.append(makeCardImg(choice.claim, false));
    }
    const label = document.createElement("span");
    label.textContent = choice.label;
    button.append(label);
    button.addEventListener("click", () => sendChoice(choice));
    els.choices.append(button);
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
  const key = event.key.toLowerCase();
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
