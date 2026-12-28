const STORAGE_KEY = "coup.session";

const CRESTS = {
  Duke: "/art/duke.svg",
  Assassin: "/art/assassin.svg",
  Captain: "/art/captain.svg",
  Ambassador: "/art/ambassador.svg",
  Contessa: "/art/contessa.svg",
};

const POWERS = {
  Duke: "Take 3 coins · Tax",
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
  tableBoard: document.getElementById("table-board"),
  centerStats: document.getElementById("center-stats"),
};

let ws;
let session = loadSession();
let latestLobby = null;
let latestGame = null;
let exchangeKeep = new Set();
let lastView = null;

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

function actingIds(game) {
  const phase = game.phase;
  if (phase.type === "AwaitingAction") return [phase.playerId];
  if (phase.type === "AwaitingActionResponse" || phase.type === "AwaitingBlockResponse") {
    return phase.waitingOn || [];
  }
  if (phase.type === "AwaitingInfluenceLoss" || phase.type === "AwaitingExchangeSelection") {
    return [phase.playerId];
  }
  return [];
}

function crestImg(character, className) {
  const img = document.createElement("img");
  img.src = CRESTS[character] || "/art/card-back.svg";
  img.alt = "";
  if (className) img.className = className;
  return img;
}

function makeFaceCard(character, mini) {
  const card = document.createElement("div");
  card.className = mini ? "mini-card" : "play-card";
  card.append(crestImg(character, mini ? "" : "crest"));
  const label = document.createElement("span");
  label.className = "label";
  label.textContent = character;
  card.append(label);
  if (!mini) {
    const power = document.createElement("p");
    power.className = "power";
    power.textContent = POWERS[character] || "";
    card.append(power);
  }
  card.setAttribute("aria-label", `${character} influence`);
  return card;
}

function makeBackCard(mini) {
  const card = document.createElement("div");
  card.className = mini ? "mini-card back" : "play-card back";
  const img = document.createElement("img");
  img.src = "/art/card-back.svg";
  img.alt = "";
  card.append(img);
  card.setAttribute("aria-label", "Face-down influence");
  return card;
}

function makeCoins(count) {
  const wrap = document.createElement("div");
  wrap.className = "coin-count" + (count >= 10 ? " rich" : "");
  const img = document.createElement("img");
  img.src = "/art/coin.svg";
  img.alt = "";
  wrap.append(img);
  const text = document.createElement("span");
  text.textContent =
    count >= 10
      ? `${count} coins · must Coup`
      : `${count} ${count === 1 ? "coin" : "coins"}`;
  wrap.append(text);
  return wrap;
}

function currentView() {
  if (!latestLobby) return "home";
  if (!latestGame) return "lobby";
  return "game";
}

function focusViewHeading(view) {
  const heading =
    view === "home"
      ? document.querySelector("#home h2")
      : view === "lobby"
        ? document.querySelector("#lobby h2")
        : els.phaseHeader;
  heading?.focus();
}

function restoreGameFocus() {
  const active = document.activeElement;
  if (active && active !== document.body && active !== document.documentElement) {
    return;
  }
  const next =
    els.choices.querySelector("button") ||
    els.exchangePool.querySelector("button") ||
    els.phaseHeader;
  next?.focus();
}

function render() {
  const inRoom = Boolean(latestLobby);
  const inGame = Boolean(latestGame);
  const view = currentView();
  const viewChanged = lastView !== null && lastView !== view;
  els.home.hidden = inRoom;
  els.lobby.hidden = !inRoom || inGame;
  els.game.hidden = !inGame;

  if (!inRoom) {
    els.status.textContent = ws?.readyState === WebSocket.OPEN ? "Connected" : els.status.textContent;
    if (viewChanged) focusViewHeading("home");
    lastView = view;
    return;
  }

  if (!inGame) {
    renderLobby();
    if (viewChanged) focusViewHeading("lobby");
    lastView = view;
    return;
  }
  renderGame();
  if (viewChanged) focusViewHeading("game");
  else restoreGameFocus();
  lastView = view;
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
      const info = document.createElement("span");
      const bits = [seat.name];
      if (seat.host) bits.push("host");
      if (seat.bot) bits.push("bot");
      if (!seat.connected && !seat.bot) bits.push("disconnected");
      if (seat.id === lobby.youId) bits.push("you");
      info.textContent = bits.join(" · ");
      li.append(info);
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
  els.status.textContent = "Connected";
}

function renderGame() {
  const game = latestGame;
  const you = game.players.find((p) => p.id === game.youId);
  const acting = new Set(actingIds(game));
  els.phaseHeader.textContent = phaseText(game);
  els.meta.textContent = `Turn ${game.turn} · Court ${game.deckCount} · Treasury ${game.treasury}${
    game.seed != null ? ` · Seed ${game.seed}` : ""
  }${game.twoPlayerStartingCoinRule ? " · 2-player starting-coin rule" : ""}`;
  if (els.centerStats) {
    els.centerStats.textContent = `Court ${game.deckCount} · Treasury ${game.treasury}`;
  }
  if (els.tableBoard) {
    els.tableBoard.className = `chessboard players-${game.players.length}`;
  }

  els.players.replaceChildren(
    ...game.players.map((p, index) => {
      const li = document.createElement("li");
      li.className = `seat seat-pos-${index}`;
      if (p.id === game.youId) li.classList.add("you");
      if (!p.alive) li.classList.add("dead");
      if (acting.has(p.id)) li.classList.add("to-act");

      const nameRow = document.createElement("div");
      nameRow.className = "seat-name";
      const name = document.createElement("span");
      name.textContent = p.name;
      const tags = document.createElement("span");
      tags.className = "seat-tags";
      const tagBits = [];
      if (p.id === game.youId) tagBits.push("you");
      if (acting.has(p.id)) tagBits.push("to act");
      if (!p.alive) tagBits.push("eliminated");
      tags.textContent = tagBits.join(" · ");
      nameRow.append(name, tags);

      const coins = makeCoins(p.coins);
      const cards = document.createElement("div");
      cards.className = "mini-cards";
      for (let i = 0; i < p.faceDownCount; i++) cards.append(makeBackCard(true));
      for (const character of p.revealed) cards.append(makeFaceCard(character, true));

      li.append(nameRow, coins, cards);
      if (p.revealed.length) {
        const summary = document.createElement("p");
        summary.className = "help";
        summary.textContent = `Revealed: ${p.revealed.join(", ")}`;
        li.append(summary);
      }
      if (!p.alive) {
        const gone = document.createElement("p");
        gone.className = "help";
        gone.textContent = "Eliminated · spectating";
        li.append(gone);
      }
      return li;
    }),
  );

  els.yourCards.replaceChildren();
  if (you?.influence?.length) {
    for (const character of you.influence) {
      els.yourCards.append(makeFaceCard(character, false));
    }
  } else {
    const empty = document.createElement("p");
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
      return li;
    }),
  );
  els.feed.scrollTop = els.feed.scrollHeight;
  els.rematch.hidden = game.phase.type !== "GameOver";
  els.status.textContent = "Connected";
}

function renderChoices(game) {
  els.choices.replaceChildren();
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
        button.className = "exchange-card";
        button.append(makeFaceCard(character, false));
        const caption = document.createElement("span");
        caption.textContent = `${index + 1}. ${character}`;
        button.append(caption);
        button.setAttribute("aria-pressed", "false");
        button.addEventListener("click", () => {
          if (exchangeKeep.has(index)) exchangeKeep.delete(index);
          else if (exchangeKeep.size < game.phase.keepCount) exchangeKeep.add(index);
          button.setAttribute(
            "aria-pressed",
            exchangeKeep.has(index) ? "true" : "false",
          );
          caption.textContent = `${index + 1}. ${character}${
            exchangeKeep.has(index) ? " [keep]" : ""
          }`;
        });
        return button;
      }),
    );
    return;
  }

  game.legal.forEach((choice, index) => {
    const button = document.createElement("button");
    button.type = "button";
    button.className = `choice choice-${choice.type.toLowerCase()}`;
    if (choice.type === "DeclareAction" && choice.action?.type === "Coup") {
      button.classList.add("choice-coup");
    }
    button.textContent = `${index + 1}. ${choice.label}`;
    button.addEventListener("click", () => sendChoice(choice));
    els.choices.append(button);
  });

  if (game.legal.length === 0 && game.phase.type !== "GameOver") {
    const wait = document.createElement("p");
    wait.textContent = "Waiting for other players.";
    els.choices.append(wait);
  }
  if (game.phase.type === "GameOver") {
    const done = document.createElement("p");
    done.textContent = "The court is adjourned.";
    els.choices.append(done);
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
  try {
    await navigator.clipboard.writeText(`${location.origin}${latestLobby.invitePath}`);
    els.status.textContent = "Invite link copied";
  } catch {
    els.status.textContent = "Could not copy invite link";
  }
});
document.getElementById("leave").addEventListener("click", () => send({ type: "leave" }));
els.rematch.addEventListener("click", () => send({ type: "rematch" }));
els.exchangeConfirm.addEventListener("click", confirmExchange);

document.addEventListener("keydown", (event) => {
  if (event.target instanceof HTMLInputElement) return;
  if (!latestGame) return;
  const target = event.target;
  if (
    target instanceof HTMLElement &&
    (target.closest("#leave") ||
      target.closest("#rematch") ||
      target.closest("#copy-invite") ||
      target.closest("a"))
  ) {
    return;
  }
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
