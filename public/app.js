const STORAGE_KEY = "coup.session";
const FEED_KEY = "coup.feedOpen";
const CHARACTERS = ["Duke", "Assassin", "Captain", "Ambassador", "Contessa"];
const POWERS = {
  Duke: "Tax · Block foreign aid",
  Assassin: "Pay 3 · Assassinate",
  Captain: "Steal 2 · Block steal",
  Ambassador: "Exchange · Block steal",
  Contessa: "Block assassination",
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
  banner: document.getElementById("banner"),
  bannerKicker: document.getElementById("banner-kicker"),
  phaseHeader: document.getElementById("phase-header"),
  meta: document.getElementById("meta"),
  table: document.getElementById("table"),
  potValue: document.getElementById("pot-value"),
  potCoins: document.getElementById("pot-coins"),
  players: document.getElementById("players"),
  yourCards: document.getElementById("your-cards"),
  choices: document.getElementById("choices"),
  influenceModal: document.getElementById("influence-modal"),
  influenceChoices: document.getElementById("influence-choices"),
  exchange: document.getElementById("exchange"),
  exchangePool: document.getElementById("exchange-pool"),
  exchangeConfirm: document.getElementById("exchange-confirm"),
  feedPanel: document.getElementById("feed-panel"),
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

function crestSrc(character) {
  return `/assets/crests/${String(character).toLowerCase()}.svg`;
}

function coinStack(count) {
  const wrap = document.createElement("span");
  wrap.className = "coin-row";
  const shown = Math.max(0, Math.min(count, 8));
  for (let i = 0; i < shown; i += 1) {
    const coin = document.createElement("span");
    coin.className = "coin";
    wrap.append(coin);
  }
  const n = document.createElement("span");
  n.className = "coin-count";
  n.textContent = String(count);
  wrap.append(n);
  wrap.setAttribute("aria-label", `${count} coin${count === 1 ? "" : "s"}`);
  return wrap;
}

function makeCard(character, { mini = false, faceUp = true, flipped = false } = {}) {
  const card = document.createElement("div");
  card.className = `card${mini ? " mini" : ""}${character ? ` ${String(character).toLowerCase()}` : ""}`;
  if (faceUp) card.classList.add("face-up");
  if (flipped) card.classList.add("is-flipped");
  card.setAttribute(
    "aria-label",
    faceUp && character ? character : "Face-down influence",
  );

  const inner = document.createElement("div");
  inner.className = "card-inner";

  const back = document.createElement("div");
  back.className = "card-back";

  const face = document.createElement("div");
  face.className = "card-face";
  if (character && CHARACTERS.includes(character)) {
    const img = document.createElement("img");
    img.src = crestSrc(character);
    img.alt = "";
    const name = document.createElement("span");
    name.className = "card-name";
    name.textContent = character;
    const power = document.createElement("span");
    power.className = "card-power";
    power.textContent = POWERS[character] || "";
    face.append(img, name, power);
  }

  inner.append(back, face);
  card.append(inner);
  return card;
}

function actingIds(game) {
  const phase = game.phase;
  switch (phase.type) {
    case "AwaitingAction":
      return [phase.playerId];
    case "AwaitingActionResponse":
    case "AwaitingBlockResponse":
      return phase.waitingOn || [];
    case "AwaitingInfluenceLoss":
    case "AwaitingExchangeSelection":
      return [phase.playerId];
    default:
      return [];
  }
}

function orderedPlayers(game) {
  const idx = game.players.findIndex((p) => p.id === game.youId);
  if (idx <= 0) return game.players;
  return [...game.players.slice(idx), ...game.players.slice(0, idx)];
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
      const who = document.createElement("span");
      who.className = "who";
      who.textContent = seat.name;
      if (seat.host) who.append(pill("host"));
      if (seat.bot) who.append(pill("bot"));
      if (!seat.connected && !seat.bot) who.append(pill("disconnected"));
      if (seat.id === lobby.youId) who.append(pill("you"));
      li.append(who);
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

function pill(text) {
  const span = document.createElement("span");
  span.className = "pill";
  span.textContent = text;
  return span;
}

function renderGame() {
  const game = latestGame;
  const you = game.players.find((p) => p.id === game.youId);
  const acting = new Set(actingIds(game));
  els.phaseHeader.textContent = phaseText(game);
  els.meta.textContent = `Turn ${game.turn} · Court ${game.deckCount} · Treasury ${game.treasury}${
    game.seed != null ? ` · Seed ${game.seed}` : ""
  }${game.twoPlayerStartingCoinRule ? " · 2-player starting-coin rule" : ""}`;
  els.potValue.textContent = `${game.deckCount} · ${game.treasury}`;
  els.potCoins.replaceChildren(coinStack(game.treasury));

  els.banner.classList.remove("is-challenge", "is-block", "is-win");
  if (game.phase.type === "AwaitingActionResponse" && game.phase.window === "challenge") {
    els.banner.classList.add("is-challenge");
    els.bannerKicker.textContent = "Challenge window";
  } else if (
    game.phase.type === "AwaitingActionResponse" ||
    game.phase.type === "AwaitingBlockResponse"
  ) {
    els.banner.classList.add("is-block");
    els.bannerKicker.textContent = "Block window";
  } else if (game.phase.type === "GameOver") {
    els.banner.classList.add("is-win");
    els.bannerKicker.textContent = "The table is settled";
  } else if (game.phase.type === "AwaitingInfluenceLoss") {
    els.bannerKicker.textContent = "Influence lost";
  } else if (game.phase.type === "AwaitingExchangeSelection") {
    els.bannerKicker.textContent = "Court exchange";
  } else {
    els.bannerKicker.textContent = "Table call";
  }

  const seats = orderedPlayers(game);
  els.table.dataset.count = String(seats.length);
  els.players.replaceChildren(
    ...seats.map((p, index) => {
      const li = document.createElement("li");
      li.className = "seat";
      li.dataset.seat = String(index);
      if (p.id === game.youId) li.classList.add("is-you", "you");
      if (!p.alive) li.classList.add("is-dead", "dead");
      if (acting.has(p.id)) li.classList.add("is-turn");

      const name = document.createElement("p");
      name.className = "seat-name";
      name.textContent = p.name + (p.id === game.youId ? " · you" : "");

      const meta = document.createElement("p");
      meta.className = "seat-meta";
      meta.append(coinStack(p.coins));

      const cards = document.createElement("div");
      cards.className = "seat-cards";
      if (p.id === game.youId && p.influence) {
        p.influence.forEach((character) => {
          cards.append(makeCard(character, { mini: true, faceUp: true }));
        });
      } else {
        for (let i = 0; i < p.faceDownCount; i += 1) {
          cards.append(makeCard(null, { mini: true, faceUp: false }));
        }
      }
      p.revealed.forEach((character) => {
        cards.append(makeCard(character, { mini: true, faceUp: true }));
      });

      li.append(name, meta, cards);
      if (!p.alive) {
        const gone = document.createElement("p");
        gone.className = "seat-meta";
        gone.textContent = "Eliminated";
        li.append(gone);
      }
      return li;
    }),
  );

  els.yourCards.replaceChildren();
  if (you?.influence?.length) {
    you.influence.forEach((character) => {
      els.yourCards.append(makeCard(character, { faceUp: true, flipped: true }));
    });
  } else {
    const note = document.createElement("p");
    note.className = "spectating";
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

function choiceClass(choice) {
  if (choice.type === "Challenge") return "choice-challenge btn-danger";
  if (choice.type === "Pass") return "choice-pass";
  if (choice.type === "DeclareAction" && choice.action?.type === "Coup") return "choice-coup";
  if (choice.type === "DeclareAction" && choice.action?.type === "Assassinate") {
    return "choice-assassinate";
  }
  return "";
}

function makeChoiceButton(choice, index) {
  const button = document.createElement("button");
  button.type = "button";
  button.className = choiceClass(choice);
  button.textContent = `${index + 1}. ${choice.label}`;
  button.addEventListener("click", () => sendChoice(choice));
  return button;
}

function renderChoices(game) {
  els.choices.replaceChildren();
  els.influenceChoices.replaceChildren();
  els.influenceModal.hidden = true;
  els.exchange.hidden = true;
  exchangeKeep = new Set();

  if (
    game.phase.type === "AwaitingExchangeSelection" &&
    game.phase.playerId === game.youId &&
    game.phase.pool
  ) {
    els.exchange.hidden = false;
    els.exchangePool.replaceChildren(
      ...game.phase.pool.map((character, index) => {
        const button = document.createElement("button");
        button.type = "button";
        button.className = "card-choice";
        button.setAttribute("aria-pressed", "false");
        button.setAttribute("aria-label", `${index + 1}. ${character}`);
        const card = makeCard(character, { faceUp: true, flipped: true });
        button.append(card);
        button.addEventListener("click", () => {
          if (exchangeKeep.has(index)) exchangeKeep.delete(index);
          else if (exchangeKeep.size < game.phase.keepCount) exchangeKeep.add(index);
          const kept = exchangeKeep.has(index);
          button.setAttribute("aria-pressed", kept ? "true" : "false");
          card.classList.toggle("is-keep", kept);
        });
        return button;
      }),
    );
    return;
  }

  if (
    game.phase.type === "AwaitingInfluenceLoss" &&
    game.phase.playerId === game.youId
  ) {
    els.influenceModal.hidden = false;
    game.legal.forEach((choice, index) => {
      const button = document.createElement("button");
      button.type = "button";
      button.className = "card-choice";
      button.setAttribute("aria-label", `${index + 1}. ${choice.label}`);
      button.append(makeCard(choice.character, { faceUp: true, flipped: true }));
      button.addEventListener("click", () => sendChoice(choice));
      els.influenceChoices.append(button);
      els.choices.append(makeChoiceButton(choice, index));
    });
    return;
  }

  game.legal.forEach((choice, index) => {
    els.choices.append(makeChoiceButton(choice, index));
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

if (sessionStorage.getItem(FEED_KEY) === "0") {
  els.feedPanel.open = false;
} else if (window.matchMedia("(max-width: 720px)").matches) {
  els.feedPanel.open = false;
}
els.feedPanel.addEventListener("toggle", () => {
  sessionStorage.setItem(FEED_KEY, els.feedPanel.open ? "1" : "0");
});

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
