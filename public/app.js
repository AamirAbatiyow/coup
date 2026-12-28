const STORAGE_KEY = "coup.session";
const KINTSUGI = ["/art/kintsugi-a.svg", "/art/kintsugi-b.svg", "/art/kintsugi-c.svg"];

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
  phaseKicker: document.getElementById("phase-kicker"),
  phaseHeader: document.getElementById("phase-header"),
  meta: document.getElementById("meta"),
  players: document.getElementById("players"),
  yourCards: document.getElementById("your-cards"),
  choices: document.getElementById("choices"),
  actionsHeading: document.getElementById("actions-heading"),
  exchange: document.getElementById("exchange"),
  exchangePool: document.getElementById("exchange-pool"),
  exchangeConfirm: document.getElementById("exchange-confirm"),
  exchangeTally: document.getElementById("exchange-tally"),
  feed: document.getElementById("feed"),
  rematch: document.getElementById("rematch"),
  courtCount: document.getElementById("court-count"),
  treasuryCount: document.getElementById("treasury-count"),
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

const ACTION_NAMES = {
  Income: "Income",
  ForeignAid: "Foreign Aid",
  Coup: "Coup",
  Tax: "Tax",
  Assassinate: "Assassinate",
  Steal: "Steal",
  Exchange: "Exchange",
};

function actionName(type) {
  return ACTION_NAMES[type] || type;
}

function describeAction(action) {
  const name = actionName(action.type);
  if (action.targetId) return `${name} → ${playerName(action.targetId)}`;
  return name;
}

function phaseKicker(game) {
  switch (game.phase.type) {
    case "AwaitingAction":
      return game.phase.playerId === game.youId ? "Your move" : "The table";
    case "AwaitingActionResponse":
      return game.phase.window === "challenge" ? "Challenge" : "Block";
    case "AwaitingBlockResponse":
      return "The block is claimed";
    case "AwaitingInfluenceLoss":
      return "Influence falls";
    case "AwaitingExchangeSelection":
      return "Exchange";
    case "GameOver":
      return "The last influence stands";
    default:
      return "The table";
  }
}

function ledgerText(text) {
  return String(text).replaceAll("ForeignAid", "Foreign Aid");
}

function actingPlayerId(game) {
  const phase = game.phase;
  if (phase.type === "AwaitingAction") return phase.playerId;
  if (phase.type === "AwaitingInfluenceLoss") return phase.playerId;
  if (phase.type === "AwaitingExchangeSelection") return phase.playerId;
  if (phase.type === "AwaitingBlockResponse") return phase.blockerId;
  return null;
}

function emblemSrc(character) {
  return `/art/${String(character).toLowerCase()}.svg`;
}

function kintsugiSrc(seed) {
  return KINTSUGI[Math.abs(seed) % KINTSUGI.length];
}

function makeChip(text, extra) {
  const span = document.createElement("span");
  span.className = extra ? `chip ${extra}` : "chip";
  span.textContent = text;
  return span;
}

function makeFaceDownCard() {
  const card = document.createElement("div");
  card.className = "card card-back";
  card.setAttribute("aria-label", "Face-down influence");
  const img = document.createElement("img");
  img.src = "/art/card-back.svg";
  img.alt = "";
  card.append(img);
  return card;
}

function makeRoleCard(character, options = {}) {
  const card = document.createElement(options.button ? "button" : "div");
  if (options.button) card.type = "button";
  card.className = `card${options.revealed ? " card-revealed" : ""}${
    options.extraClass ? ` ${options.extraClass}` : ""
  }`;
  card.setAttribute("aria-label", options.revealed ? `${character}, revealed` : character);
  if (options.revealed) {
    const overlay = document.createElement("img");
    overlay.className = "kintsugi";
    overlay.src = kintsugiSrc(options.kintsugiSeed ?? character.length);
    overlay.alt = "";
    card.append(overlay);
  }
  const img = document.createElement("img");
  img.className = "emblem";
  img.src = emblemSrc(character);
  img.alt = "";
  const role = document.createElement("span");
  role.className = "role";
  role.textContent = character;
  card.append(img, role);
  return card;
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
      const name = document.createElement("strong");
      name.textContent = seat.name;
      const meta = document.createElement("div");
      meta.className = "seat-meta";
      if (seat.host) meta.append(makeChip("host", "chip-host"));
      if (seat.bot) meta.append(makeChip("bot"));
      if (!seat.connected && !seat.bot) meta.append(makeChip("disconnected"));
      if (seat.id === lobby.youId) meta.append(makeChip("you", "chip-you"));
      const left = document.createElement("div");
      left.append(name, meta);
      li.append(left);
      if (seat.bot && lobby.youId === lobby.hostId) {
        const remove = document.createElement("button");
        remove.type = "button";
        remove.className = "btn btn-quiet";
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
    start.className = "btn btn-primary";
    start.textContent = "Start game";
    start.disabled = !lobby.canStart;
    start.addEventListener("click", () => send({ type: "start" }));
    els.lobbyActions.append(start);
  }
  const leave = document.createElement("button");
  leave.type = "button";
  leave.className = "btn btn-quiet";
  leave.textContent = "Leave";
  leave.addEventListener("click", () => send({ type: "leave" }));
  els.lobbyActions.append(leave);
  els.status.textContent = "Connected";
}

function renderGame() {
  const game = latestGame;
  const you = game.players.find((p) => p.id === game.youId);
  const acting = actingPlayerId(game);
  els.phaseKicker.textContent = phaseKicker(game);
  els.phaseHeader.textContent = phaseText(game);
  els.courtCount.textContent = String(game.deckCount);
  els.treasuryCount.textContent = String(game.treasury);
  els.meta.textContent = `Turn ${game.turn}${
    game.seed != null ? ` · Seed ${game.seed}` : ""
  }${game.twoPlayerStartingCoinRule ? " · 2-player starting-coin rule" : ""}`;

  els.players.replaceChildren(
    ...game.players.map((p) => {
      const li = document.createElement("li");
      li.className = "seat";
      if (p.id === game.youId) li.classList.add("you");
      if (!p.alive) li.classList.add("dead");
      if (p.id === acting) li.classList.add("acting");

      const top = document.createElement("div");
      top.className = "seat-top";
      const name = document.createElement("div");
      name.className = "seat-name";
      name.textContent = p.name;
      const coins = document.createElement("div");
      coins.className = "coins";
      const coinIcon = document.createElement("img");
      coinIcon.src = "/art/coin.svg";
      coinIcon.alt = "";
      const coinText = document.createElement("span");
      coinText.textContent = `${p.coins} ${p.coins === 1 ? "coin" : "coins"}`;
      coins.append(coinIcon, coinText);
      top.append(name, coins);

      const chips = document.createElement("div");
      chips.className = "seat-meta";
      if (p.id === game.youId) chips.append(makeChip("you", "chip-you"));
      if (!p.alive) chips.append(makeChip("eliminated"));
      else chips.append(makeChip(`${p.faceDownCount} hidden`));

      const row = document.createElement("div");
      row.className = "influence-row";
      for (let i = 0; i < p.faceDownCount; i += 1) {
        row.append(makeFaceDownCard());
      }
      p.revealed.forEach((character, index) => {
        row.append(
          makeRoleCard(character, {
            revealed: true,
            kintsugiSeed: p.name.length * 17 + index * 13 + character.length,
          }),
        );
      });

      li.append(top, chips, row);
      return li;
    }),
  );

  els.yourCards.replaceChildren();
  if (you?.influence?.length) {
    you.influence.forEach((character) => {
      els.yourCards.append(makeRoleCard(character));
    });
  } else {
    const empty = document.createElement("p");
    empty.className = "empty";
    empty.textContent = you?.alive
      ? "(none)"
      : "You are spectating. Hidden cards stay hidden.";
    els.yourCards.append(empty);
  }
  if (you?.revealed?.length) {
    you.revealed.forEach((character, index) => {
      els.yourCards.append(
        makeRoleCard(character, {
          revealed: true,
          kintsugiSeed: index + 3,
        }),
      );
    });
  }

  renderChoices(game);
  const showActions =
    game.legal.length > 0 ||
    (game.phase.type === "AwaitingExchangeSelection" &&
      game.phase.playerId === game.youId);
  els.actionsHeading.hidden = !showActions && game.phase.type === "GameOver";
  els.choices.hidden = !showActions && game.phase.type === "GameOver";
  els.feed.replaceChildren(
    ...game.events.map((event, index) => {
      const li = document.createElement("li");
      const n = document.createElement("span");
      n.className = "n";
      n.textContent = String(event.t ?? index + 1);
      const text = document.createElement("span");
      text.textContent = ledgerText(event.text);
      li.append(n, text);
      return li;
    }),
  );
  scrollFeedToEnd();
  els.rematch.hidden = game.phase.type !== "GameOver";
  els.status.textContent = "Connected";
}

function choiceClass(choice) {
  if (choice.type === "Challenge") return "choice choice-challenge";
  if (choice.type === "Pass") return "choice choice-pass";
  if (choice.type === "Block") return "choice choice-block";
  if (choice.type === "LoseInfluence") return "choice choice-challenge";
  if (choice.type === "Exchange") return "choice choice-exchange";
  if (choice.type === "DeclareAction") {
    return `choice choice-${choice.action.type.toLowerCase()}`;
  }
  return "choice";
}

function choiceKicker(choice, index) {
  if (choice.type === "DeclareAction") return `${index + 1} · ${choice.action.type}`;
  if (choice.type === "LoseInfluence") return `${index + 1} · Reveal`;
  if (choice.type === "ForeignAid") return `${index + 1} · Foreign Aid`;
  return `${index + 1} · ${choice.type}`;
}

function scrollFeedToEnd() {
  const feed = els.feed;
  const items = [...feed.children];
  if (!items.length) return;
  const last = items[items.length - 1];
  const maxH = feed.clientHeight;
  const topOf = (el) => el.getBoundingClientRect().top - feed.getBoundingClientRect().top + feed.scrollTop;
  let start = items.length - 1;
  while (start > 0) {
    const span = topOf(last) + last.offsetHeight - topOf(items[start - 1]);
    if (span > maxH) break;
    start -= 1;
  }
  feed.scrollTop = topOf(items[start]);
}

window.addEventListener("resize", () => {
  if (latestGame) scrollFeedToEnd();
});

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
    const keepCount = game.phase.keepCount ?? 0;
    els.exchangeTally.textContent = `Keep 0 of ${keepCount}`;
    els.exchangeConfirm.disabled = true;
    els.exchangePool.replaceChildren(
      ...game.phase.pool.map((character, index) => {
        const button = makeRoleCard(character, {
          button: true,
          extraClass: "choice",
        });
        button.setAttribute("aria-pressed", "false");
        button.addEventListener("click", () => {
          if (exchangeKeep.has(index)) exchangeKeep.delete(index);
          else if (exchangeKeep.size < keepCount) exchangeKeep.add(index);
          syncExchangeButtons(keepCount);
        });
        button.title = `${index + 1}. ${character}`;
        return button;
      }),
    );
    syncExchangeButtons(keepCount);
    return;
  }

  game.legal.forEach((choice, index) => {
    const button = document.createElement("button");
    button.type = "button";
    button.className = choiceClass(choice);
    const kicker = document.createElement("span");
    kicker.className = "choice-kicker";
    kicker.textContent = choiceKicker(choice, index);
    const label = document.createElement("span");
    label.textContent = choice.label;
    button.append(kicker, label);
    button.addEventListener("click", () => sendChoice(choice));
    els.choices.append(button);
  });

  if (game.legal.length === 0 && game.phase.type !== "GameOver") {
    const wait = document.createElement("p");
    wait.className = "waiting";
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

function syncExchangeButtons(keepCount) {
  [...els.exchangePool.children].forEach((button, index) => {
    button.setAttribute(
      "aria-pressed",
      exchangeKeep.has(index) ? "true" : "false",
    );
  });
  els.exchangeTally.textContent = `Keep ${exchangeKeep.size} of ${keepCount}`;
  els.exchangeConfirm.disabled = exchangeKeep.size !== keepCount;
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
    if (
      latestGame.phase.type === "AwaitingExchangeSelection" &&
      latestGame.phase.playerId === latestGame.youId
    ) {
      const index = Number(key) - 1;
      const button = els.exchangePool.children[index];
      if (button) button.click();
      return;
    }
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
