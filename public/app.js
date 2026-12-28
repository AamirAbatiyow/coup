const STORAGE_KEY = "coup.session";

const CHARACTERS = {
  Duke: { mark: "Duke", rule: "Tax 3 · Block aid" },
  Assassin: { mark: "Assn", rule: "Pay 3 · Assassinate" },
  Captain: { mark: "Capt", rule: "Steal 2 · Block steal" },
  Ambassador: { mark: "Amb", rule: "Exchange · Block steal" },
  Contessa: { mark: "Cont", rule: "Block assassin" },
};

const els = {
  status: document.getElementById("status"),
  home: document.getElementById("home"),
  lobby: document.getElementById("lobby"),
  game: document.getElementById("game"),
  name: document.getElementById("name"),
  room: document.getElementById("room"),
  homeError: document.getElementById("home-error"),
  homeFan: document.getElementById("home-fan"),
  lobbyCode: document.getElementById("lobby-code"),
  lobbyDeck: document.getElementById("lobby-deck"),
  invite: document.getElementById("invite"),
  lobbyNote: document.getElementById("lobby-note"),
  seatList: document.getElementById("seat-list"),
  openSeats: document.getElementById("open-seats"),
  lobbyActions: document.getElementById("lobby-actions"),
  phaseHeader: document.getElementById("phase-header"),
  meta: document.getElementById("meta"),
  players: document.getElementById("players"),
  yourCards: document.getElementById("your-cards"),
  yourRevealed: document.getElementById("your-revealed"),
  revealedBlock: document.getElementById("revealed-block"),
  youName: document.getElementById("you-name"),
  youCoins: document.getElementById("you-coins"),
  courtStack: document.getElementById("court-stack"),
  courtCount: document.getElementById("court-count"),
  treasuryCount: document.getElementById("treasury-count"),
  treasuryCoins: document.getElementById("treasury-coins"),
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

function showError(message) {
  els.homeError.hidden = !message;
  els.homeError.textContent = message || "";
  if (message) els.status.textContent = message;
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

function paperSafe() {
  return "#f3ead4";
}

function emblemSvg(character) {
  const ink = "#1c1712";
  const red = "#8d1d18";
  switch (character) {
    case "Duke":
      return `<svg viewBox="0 0 64 64" aria-hidden="true"><path fill="${ink}" d="M12 46h40v4H12zM14 44l6-20 12 10 12-10 6 20z"/><rect x="20" y="16" width="5" height="8" fill="${red}"/><rect x="39" y="16" width="5" height="8" fill="${red}"/><rect x="29.5" y="12" width="5" height="10" fill="${red}"/></svg>`;
    case "Assassin":
      return `<svg viewBox="0 0 64 64" aria-hidden="true"><path fill="${ink}" d="M30 8h4v28h-4z"/><path fill="${red}" d="M22 36h20l-4 8H26z"/><path fill="${ink}" d="M24 46h16v4H24zM28 50h8v6h-8z"/></svg>`;
    case "Captain":
      return `<svg viewBox="0 0 64 64" aria-hidden="true"><circle cx="32" cy="30" r="14" fill="none" stroke="${ink}" stroke-width="3"/><path fill="${ink}" d="M30 12h4v36h-4zM14 28h36v4H14z"/><circle cx="32" cy="30" r="4" fill="${red}"/><path fill="${ink}" d="M20 50h24v4H20z"/></svg>`;
    case "Ambassador":
      return `<svg viewBox="0 0 64 64" aria-hidden="true"><rect x="16" y="12" width="32" height="40" fill="none" stroke="${ink}" stroke-width="3"/><path fill="${ink}" d="M22 22h20v3H22zm0 8h20v3H22zm0 8h12v3H22z"/><circle cx="40" cy="42" r="6" fill="${red}"/></svg>`;
    case "Contessa":
      return `<svg viewBox="0 0 64 64" aria-hidden="true"><circle cx="32" cy="30" r="14" fill="none" stroke="${ink}" stroke-width="3.2"/><circle cx="32" cy="30" r="6" fill="${red}"/><path fill="${ink}" d="M22 48h20v4H22z"/></svg>`;
    default:
      return "";
  }
}

function backSvg() {
  return `<svg viewBox="0 0 50 70" aria-hidden="true">
    <rect x="1.5" y="1.5" width="47" height="67" fill="#8d1d18" stroke="#1c1712" stroke-width="1.2"/>
    <rect x="4.5" y="4.5" width="41" height="61" fill="none" stroke="#c4a15a" stroke-width="0.8"/>
    <g fill="none" stroke="#c4a15a" stroke-width="0.6">
      <path d="M25 10 40 35 25 60 10 35Z"/>
      <path d="M25 16 35 35 25 54 15 35Z"/>
    </g>
    <text x="25" y="37.5" text-anchor="middle" fill="#f3ead4" font-size="6.2" font-family="serif">COUP</text>
  </svg>`;
}

function makeCardBack(mini) {
  const card = document.createElement("div");
  card.className = mini ? "card card-back mini" : "card card-back";
  card.innerHTML = backSvg();
  return card;
}

function makeFaceCard(character, options = {}) {
  const info = CHARACTERS[character] || { mark: "?", rule: "" };
  const card = document.createElement(options.button ? "button" : "div");
  if (options.button) card.type = "button";
  card.className = "card";
  if (options.mini) card.classList.add("mini");
  if (options.lost) card.classList.add("lost");
  if (options.selectable) card.classList.add("selectable");
  if (options.kept) card.classList.add("kept");
  card.innerHTML = `
    <div class="card-face">
      <div class="card-index"><span>${info.mark}</span></div>
      <div class="card-art">${emblemSvg(character)}</div>
      <div class="card-title">${character}</div>
      <p class="card-rule">${info.rule}</p>
    </div>
  `;
  return card;
}

function fillStack(target) {
  target.replaceChildren();
  ["s3", "s2", "s1"].forEach((cls) => {
    const card = makeCardBack(false);
    card.classList.add(cls);
    target.append(card);
  });
}

function renderPile(target, count) {
  target.replaceChildren();
  const pile = document.createElement("span");
  pile.className = "pile";
  const shown = Math.min(count, 5);
  for (let i = 0; i < shown; i += 1) {
    const coin = document.createElement("span");
    coin.className = "coin";
    coin.style.bottom = `${i * 0.34}rem`;
    pile.append(coin);
  }
  const label = document.createElement("span");
  label.className = "pile-count";
  label.textContent = String(count);
  target.append(pile, label);
}

function paintHomeFan() {
  els.homeFan.replaceChildren(
    makeFaceCard("Duke"),
    makeFaceCard("Assassin"),
    makeFaceCard("Captain"),
    makeFaceCard("Ambassador"),
    makeFaceCard("Contessa"),
  );
}

function render() {
  const inRoom = Boolean(latestLobby);
  const inGame = Boolean(latestGame);
  els.home.hidden = inRoom;
  els.lobby.hidden = !inRoom || inGame;
  els.game.hidden = !inGame;

  if (!inRoom) {
    els.status.textContent =
      ws?.readyState === WebSocket.OPEN ? "Connected" : els.status.textContent;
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
  els.lobbyNote.textContent =
    lobby.seats.length <= 2 ? lobby.twoPlayerNote : "";
  els.lobbyNote.hidden = lobby.seats.length > 2;
  fillStack(els.lobbyDeck);

  els.seatList.replaceChildren(
    ...lobby.seats.map((seat) => {
      const li = document.createElement("li");
      li.className = "tent";
      const tags = [];
      if (seat.host) tags.push("host");
      if (seat.bot) tags.push("bot");
      if (!seat.connected && !seat.bot) tags.push("disconnected");
      if (seat.id === lobby.youId) tags.push("you");
      li.innerHTML = `<p class="who"></p><p class="meta"></p>`;
      li.querySelector(".who").textContent = seat.name;
      li.querySelector(".meta").textContent = tags.join(" · ");
      if (seat.bot && lobby.youId === lobby.hostId) {
        const remove = document.createElement("button");
        remove.type = "button";
        remove.className = "ink-btn small";
        remove.textContent = "Remove";
        remove.addEventListener("click", () =>
          send({ type: "removeBot", botId: seat.id }),
        );
        li.append(remove);
      }
      return li;
    }),
  );

  const open = 6 - lobby.seats.length;
  els.openSeats.textContent =
    open === 1 ? "1 seat open" : `${open} seats open`;

  els.lobbyActions.replaceChildren();
  if (lobby.youId === lobby.hostId) {
    const addBot = document.createElement("button");
    addBot.type = "button";
    addBot.id = "add-bot";
    addBot.className = "ink-btn";
    addBot.textContent = "Add Bot";
    addBot.addEventListener("click", () => send({ type: "addBot" }));
    els.lobbyActions.append(addBot);

    const start = document.createElement("button");
    start.type = "button";
    start.id = "start-game";
    start.className = "ink-btn crimson";
    start.textContent = "Start game";
    start.disabled = !lobby.canStart;
    start.addEventListener("click", () => send({ type: "start" }));
    els.lobbyActions.append(start);
  }
  const leave = document.createElement("button");
  leave.type = "button";
  leave.className = "ink-btn";
  leave.textContent = "Leave";
  leave.addEventListener("click", () => send({ type: "leave" }));
  els.lobbyActions.append(leave);
  els.status.textContent = "Connected";
}

function activePlayerId(game) {
  const phase = game.phase;
  if (phase.type === "AwaitingAction") return phase.playerId;
  if (phase.type === "AwaitingInfluenceLoss") return phase.playerId;
  if (phase.type === "AwaitingExchangeSelection") return phase.playerId;
  if (phase.type === "AwaitingActionResponse") return phase.actorId;
  if (phase.type === "AwaitingBlockResponse") return phase.blockerId;
  return null;
}

function renderGame() {
  const game = latestGame;
  const you = game.players.find((p) => p.id === game.youId);
  const activeId = activePlayerId(game);
  els.phaseHeader.textContent = phaseText(game);
  els.meta.textContent = `Turn ${game.turn} · Court ${game.deckCount} · Treasury ${game.treasury}${
    game.seed != null ? ` · Seed ${game.seed}` : ""
  }${game.twoPlayerStartingCoinRule ? " · 2-player starting-coin rule" : ""}`;

  fillStack(els.courtStack);
  els.courtCount.textContent = String(game.deckCount);
  els.treasuryCount.textContent = String(game.treasury);
  renderPile(els.treasuryCoins, game.treasury);

  els.players.replaceChildren(
    ...game.players
      .filter((p) => p.id !== game.youId)
      .map((p) => renderSeat(p, activeId)),
  );

  if (you) {
    els.youName.textContent = you.name;
    renderPile(els.youCoins, you.coins);
    const loseChoices =
      game.phase.type === "AwaitingInfluenceLoss" && game.phase.playerId === game.youId
        ? game.legal.filter((c) => c.type === "LoseInfluence")
        : [];
    els.yourCards.replaceChildren(
      ...(you.influence || []).map((character, index) => {
        const lose = loseChoices.find((c) => c.cardIndex === index);
        const card = makeFaceCard(character, {
          button: Boolean(lose),
          selectable: Boolean(lose),
        });
        if (lose) card.addEventListener("click", () => sendChoice(lose));
        return card;
      }),
    );
    if (!you.influence?.length) {
      const note = document.createElement("p");
      note.className = "wait-note";
      note.textContent = you.alive
        ? "(none)"
        : "You are spectating. Hidden cards stay hidden.";
      els.yourCards.replaceChildren(note);
    }
    els.revealedBlock.hidden = you.revealed.length === 0;
    els.yourRevealed.replaceChildren(
      ...you.revealed.map((character) => makeFaceCard(character, { mini: true, lost: true })),
    );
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

function renderSeat(player, activeId) {
  const seat = document.createElement("article");
  seat.className = "seat";
  if (!player.alive) seat.classList.add("dead");
  if (player.id === activeId) seat.classList.add("active");

  const name = document.createElement("p");
  name.className = "who";
  name.textContent = player.name;

  const hidden = document.createElement("div");
  hidden.className = "mini-hand";
  for (let i = 0; i < player.faceDownCount; i += 1) {
    hidden.append(makeCardBack(true));
  }

  const revealed = document.createElement("div");
  revealed.className = "mini-hand";
  player.revealed.forEach((character) => {
    revealed.append(makeFaceCard(character, { mini: true, lost: true }));
  });

  const coins = document.createElement("div");
  coins.className = "pile-row";
  renderPile(coins, player.coins);

  seat.append(name, hidden, revealed, coins);
  return seat;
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
        const card = makeFaceCard(character, { button: true, selectable: true });
        card.addEventListener("click", () => {
          if (exchangeKeep.has(index)) exchangeKeep.delete(index);
          else if (exchangeKeep.size < game.phase.keepCount) exchangeKeep.add(index);
          card.classList.toggle("kept", exchangeKeep.has(index));
          card.setAttribute("aria-pressed", exchangeKeep.has(index) ? "true" : "false");
        });
        return card;
      }),
    );
    return;
  }

  game.legal.forEach((choice, index) => {
    const button = document.createElement("button");
    button.type = "button";
    button.className = choice.type === "Challenge" ? "ticket challenge" : "ticket";
    button.innerHTML = `<span class="idx">${index + 1}</span><span class="ticket-label"></span>`;
    button.querySelector(".ticket-label").textContent = choice.label;
    button.addEventListener("click", () => sendChoice(choice));
    els.choices.append(button);
  });

  if (game.legal.length === 0) {
    const wait = document.createElement("p");
    wait.className = "wait-note";
    wait.textContent =
      game.phase.type === "GameOver"
        ? "Game over."
        : "Waiting for other players.";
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

paintHomeFan();
fillStack(els.lobbyDeck);
connect();
render();
