const STORAGE_KEY = "coup.session";

const CARD_SRC = {
  Duke: "/cards/duke.svg",
  Assassin: "/cards/assassin.svg",
  Captain: "/cards/captain.svg",
  Ambassador: "/cards/ambassador.svg",
  Contessa: "/cards/contessa.svg",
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
  phaseBanner: document.getElementById("phase-banner"),
  phaseKicker: document.getElementById("phase-kicker"),
  phaseHeader: document.getElementById("phase-header"),
  meta: document.getElementById("meta"),
  players: document.getElementById("players"),
  yourCards: document.getElementById("your-cards"),
  choices: document.getElementById("choices"),
  exchange: document.getElementById("exchange"),
  exchangePool: document.getElementById("exchange-pool"),
  exchangeConfirm: document.getElementById("exchange-confirm"),
  exchangeTally: document.getElementById("exchange-tally"),
  feed: document.getElementById("feed"),
  rematch: document.getElementById("rematch"),
  courtCount: document.getElementById("court-count"),
  treasuryCount: document.getElementById("treasury-count"),
  actionPrompt: document.getElementById("action-prompt"),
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

function phaseKicker(game) {
  switch (game.phase.type) {
    case "AwaitingAction":
      return game.phase.playerId === game.youId ? "Your move" : "A courtier acts";
    case "AwaitingActionResponse":
      return game.phase.window === "challenge" ? "Challenge proclamation" : "Block proclamation";
    case "AwaitingBlockResponse":
      return "The block is claimed";
    case "AwaitingInfluenceLoss":
      return "Influence falls";
    case "AwaitingExchangeSelection":
      return "Ambassador audience";
    case "GameOver":
      return "The last influence stands";
    default:
      return "The table awaits";
  }
}

function bannerClass(game) {
  switch (game.phase.type) {
    case "AwaitingActionResponse":
      return game.phase.window === "challenge" ? "banner banner-challenge" : "banner banner-block";
    case "AwaitingBlockResponse":
      return "banner banner-block";
    case "AwaitingInfluenceLoss":
      return "banner banner-loss";
    case "GameOver":
      return "banner banner-win";
    default:
      return "banner banner-turn";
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

function coinLabel(count) {
  return `${count} coin${count === 1 ? "" : "s"}`;
}

function ledgerText(text) {
  return String(text).replaceAll("ForeignAid", "Foreign Aid");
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

function cardImage(character, className) {
  const img = document.createElement("img");
  img.className = className || "card";
  if (character && CARD_SRC[character]) {
    img.src = CARD_SRC[character];
    img.alt = character;
  } else {
    img.src = "/cards/back.svg";
    img.alt = "Face-down influence";
    img.classList.add("back");
  }
  return img;
}

function render() {
  const inRoom = Boolean(latestLobby);
  const inGame = Boolean(latestGame);
  els.home.hidden = inRoom;
  els.lobby.hidden = !inRoom || inGame;
  els.game.hidden = !inGame;
  document.body.classList.toggle("in-lobby", inRoom && !inGame);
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
      if (seat.id === lobby.youId) li.classList.add("you");
      const name = document.createElement("p");
      name.className = "seat-name";
      name.textContent = seat.name;
      li.append(name);
      const tags = [];
      if (seat.host) tags.push("host");
      if (seat.bot) tags.push("bot");
      if (!seat.connected && !seat.bot) tags.push("disconnected");
      if (seat.id === lobby.youId) tags.push("you");
      if (tags.length) {
        const meta = document.createElement("p");
        meta.className = "note";
        meta.textContent = tags.join(" · ");
        li.append(meta);
      }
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
    start.className = "btn-brass";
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
  const activeId = activePlayerId(game);
  els.phaseBanner.className = bannerClass(game);
  els.phaseKicker.textContent = phaseKicker(game);
  els.phaseHeader.textContent = phaseText(game);
  els.actionPrompt.textContent = phaseText(game);
  els.meta.textContent = `Turn ${game.turn} · Court ${game.deckCount} · Treasury ${game.treasury}${
    game.seed != null ? ` · Seed ${game.seed}` : ""
  }${game.twoPlayerStartingCoinRule ? " · 2-player starting-coin rule" : ""}`;
  els.courtCount.textContent = String(game.deckCount);
  els.treasuryCount.textContent = String(game.treasury);

  els.players.replaceChildren(
    ...game.players.map((p) => {
      const li = document.createElement("li");
      li.className = "seat";
      if (p.id === game.youId) li.classList.add("you");
      if (!p.alive) li.classList.add("dead");
      if (p.id === activeId) li.classList.add("active");

      const name = document.createElement("p");
      name.className = "seat-name";
      name.textContent = p.name;
      if (p.id === game.youId) {
        const tag = document.createElement("span");
        tag.className = "seat-tag";
        tag.textContent = "you";
        name.append(tag);
      }
      if (!p.alive) {
        const tag = document.createElement("span");
        tag.className = "seat-tag";
        tag.textContent = "eliminated";
        name.append(tag);
      }
      li.append(name);

      const coins = document.createElement("p");
      coins.className = "seat-coins";
      const coinIcon = document.createElement("img");
      coinIcon.src = "/art/coin.svg";
      coinIcon.alt = "";
      coins.append(coinIcon, document.createTextNode(coinLabel(p.coins)));
      li.append(coins);

      const influence = document.createElement("div");
      influence.className = "seat-influence";
      influence.setAttribute(
        "aria-label",
        `${p.faceDownCount} face-down influence`,
      );
      for (let i = 0; i < p.faceDownCount; i += 1) {
        const seal = document.createElement("img");
        seal.className = "seal";
        seal.src = "/art/seal-intact.svg";
        seal.alt = "";
        influence.append(seal);
      }
      if (p.faceDownCount === 0) {
        const broken = document.createElement("img");
        broken.className = "seal";
        broken.src = "/art/seal-broken.svg";
        broken.alt = "";
        influence.append(broken);
      }
      li.append(influence);

      if (p.id !== game.youId) {
        const cards = document.createElement("div");
        cards.className = "seat-cards";
        for (let i = 0; i < p.faceDownCount; i += 1) {
          cards.append(cardImage(null, "card back"));
        }
        li.append(cards);
      }

      const revealed = document.createElement("div");
      revealed.className = "revealed-row";
      if (p.revealed.length) {
        p.revealed.forEach((character) => {
          revealed.append(cardImage(character, "card mini"));
        });
      } else {
        const none = document.createElement("p");
        none.className = "note";
        none.textContent = "revealed none";
        revealed.append(none);
      }
      li.append(revealed);
      return li;
    }),
  );

  els.yourCards.replaceChildren();
  if (you?.influence?.length) {
    you.influence.forEach((character) => {
      els.yourCards.append(cardImage(character, "card"));
    });
  } else {
    const empty = document.createElement("p");
    empty.className = "waiting";
    empty.textContent = you?.alive
      ? "(none)"
      : "You are spectating. Hidden cards stay hidden.";
    els.yourCards.append(empty);
  }

  renderChoices(game);
  els.feed.replaceChildren(
    ...game.events.map((event) => {
      const li = document.createElement("li");
      li.textContent = ledgerText(event.text);
      return li;
    }),
  );
  els.feed.scrollTop = els.feed.scrollHeight;
  els.rematch.hidden = game.phase.type !== "GameOver";
  els.status.textContent = "Connected";
}

function choiceClass(choice) {
  if (choice.type === "Challenge") return "choice-challenge";
  if (choice.type === "DeclareAction" && choice.action.type === "Coup") return "choice-coup";
  if (choice.type === "Pass") return "choice-pass";
  if (choice.type === "Block") return "choice-block";
  return "";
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
    const keepCount = game.phase.keepCount ?? 0;
    els.exchangeTally.textContent = `Keep 0 of ${keepCount}`;
    els.exchangeConfirm.disabled = true;
    els.exchangePool.replaceChildren(
      ...game.phase.pool.map((character, index) => {
        const button = document.createElement("button");
        button.type = "button";
        button.className = "exchange-card";
        button.append(cardImage(character, "card"));
        const caption = document.createElement("span");
        caption.textContent = `${index + 1}. ${character}`;
        button.append(caption);
        button.addEventListener("click", () => {
          if (exchangeKeep.has(index)) exchangeKeep.delete(index);
          else if (exchangeKeep.size < keepCount) exchangeKeep.add(index);
          syncExchangeButtons(keepCount);
        });
        return button;
      }),
    );
    syncExchangeButtons(keepCount);
    return;
  }

  game.legal.forEach((choice, index) => {
    const button = document.createElement("button");
    button.type = "button";
    const extra = choiceClass(choice);
    if (extra) button.classList.add(extra);
    const badge = document.createElement("span");
    badge.className = "choice-index";
    badge.textContent = String(index + 1);
    button.append(badge, document.createTextNode(choice.label));
    button.addEventListener("click", () => sendChoice(choice));
    els.choices.append(button);
  });

  if (game.legal.length === 0) {
    const wait = document.createElement("p");
    wait.className = "waiting";
    wait.textContent =
      game.phase.type === "GameOver"
        ? `${playerName(game.phase.winnerId)} wins.`
        : "Waiting for other players.";
    els.choices.append(wait);
  }
}

function syncExchangeButtons(keepCount) {
  [...els.exchangePool.children].forEach((button, index) => {
    const kept = exchangeKeep.has(index);
    button.setAttribute("aria-pressed", kept ? "true" : "false");
    const caption = button.querySelector("span");
    const character = caption?.textContent?.replace(/^\d+\.\s*/, "") || "";
    if (caption) caption.textContent = `${index + 1}. ${character}`;
  });
  els.exchangeTally.textContent = `Keep ${exchangeKeep.size} of ${keepCount}`;
  els.exchangeConfirm.disabled = exchangeKeep.size !== keepCount;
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
