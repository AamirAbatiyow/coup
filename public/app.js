const STORAGE_KEY = "coup.session";

const ROLE_META = {
  Duke: { blurb: "Tax the court. Block foreign aid.", mask: "/masks/duke.svg" },
  Assassin: { blurb: "Pay three. Demand a life.", mask: "/masks/assassin.svg" },
  Captain: { blurb: "Steal two. Block a theft.", mask: "/masks/captain.svg" },
  Ambassador: { blurb: "Exchange with the Court.", mask: "/masks/ambassador.svg" },
  Contessa: { blurb: "Survive assassination.", mask: "/masks/contessa.svg" },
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

function activePlayerId(game) {
  const phase = game.phase;
  if (phase.type === "AwaitingAction") return phase.playerId;
  if (phase.type === "AwaitingActionResponse") return phase.actorId;
  if (phase.type === "AwaitingBlockResponse") return phase.blockerId;
  if (phase.type === "AwaitingInfluenceLoss") return phase.playerId;
  if (phase.type === "AwaitingExchangeSelection") return phase.playerId;
  return null;
}

function isYourTurn(game) {
  const phase = game.phase;
  if (phase.type === "AwaitingAction") return phase.playerId === game.youId;
  if (phase.type === "AwaitingInfluenceLoss") return phase.playerId === game.youId;
  if (phase.type === "AwaitingExchangeSelection") return phase.playerId === game.youId;
  if (phase.type === "AwaitingActionResponse" || phase.type === "AwaitingBlockResponse") {
    return phase.waitingOn.includes(game.youId);
  }
  return false;
}

function maskFor(character) {
  return ROLE_META[character]?.mask || "/masks/hidden.svg";
}

function makeCard(character, options = {}) {
  const card = document.createElement("article");
  const kind = options.kind || "face";
  card.className = `coup-card ${kind}${character ? ` ${character}` : ""}${options.mini ? " mini" : ""}`;
  if (kind === "back") {
    card.setAttribute("aria-label", "Face-down influence");
    const img = document.createElement("img");
    img.className = "mask";
    img.src = "/masks/card-back.svg";
    img.alt = "";
    const title = document.createElement("span");
    title.className = "card-title";
    title.textContent = "Hidden";
    card.append(img, title);
    return card;
  }
  const img = document.createElement("img");
  img.className = "mask";
  img.src = maskFor(character);
  img.alt = "";
  const title = document.createElement("span");
  title.className = "card-title";
  title.textContent = character;
  card.append(img, title);
  if (!options.mini && ROLE_META[character]) {
    const blurb = document.createElement("span");
    blurb.className = "card-blurb";
    blurb.textContent = ROLE_META[character].blurb;
    card.append(blurb);
  }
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
      li.className = "seat-card";
      const mark = document.createElement("img");
      mark.src = "/masks/hidden.svg";
      mark.alt = "";
      mark.width = 54;
      mark.height = 38;
      const info = document.createElement("div");
      const name = document.createElement("div");
      name.className = "seat-name";
      name.textContent = seat.name;
      const badges = document.createElement("div");
      badges.className = "badges";
      const tags = [];
      if (seat.host) tags.push("host");
      if (seat.bot) tags.push("bot");
      if (!seat.connected && !seat.bot) tags.push("disconnected");
      if (seat.id === lobby.youId) tags.push("you");
      for (const tag of tags) {
        const badge = document.createElement("span");
        badge.className = "badge";
        badge.textContent = tag;
        badges.append(badge);
      }
      info.append(name, badges);
      li.append(mark, info);
      if (seat.bot && lobby.youId === lobby.hostId) {
        const remove = document.createElement("button");
        remove.type = "button";
        remove.className = "btn btn-small";
        remove.textContent = "Remove";
        remove.addEventListener("click", () =>
          send({ type: "removeBot", botId: seat.id }),
        );
        li.append(remove);
      } else {
        li.append(document.createElement("span"));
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

function renderGame() {
  const game = latestGame;
  const you = game.players.find((p) => p.id === game.youId);
  const turnId = activePlayerId(game);
  els.phaseHeader.textContent = phaseText(game);
  els.phaseBanner.classList.toggle("is-your-turn", isYourTurn(game));
  els.meta.textContent = `Turn ${game.turn} · Court ${game.deckCount} · Treasury ${game.treasury}${
    game.seed != null ? ` · Seed ${game.seed}` : ""
  }${game.twoPlayerStartingCoinRule ? " · 2-player starting-coin rule" : ""}`;

  els.players.replaceChildren(
    ...game.players.map((p) => {
      const li = document.createElement("li");
      li.className = "player-card";
      if (p.id === game.youId) li.classList.add("you");
      if (!p.alive) li.classList.add("dead");
      if (p.id === turnId) li.classList.add("is-turn");

      const top = document.createElement("div");
      top.className = "row";
      const name = document.createElement("div");
      name.className = "player-name";
      name.textContent = p.name;
      const coins = document.createElement("div");
      coins.className = "coins";
      coins.textContent = `${p.coins} coins`;
      top.append(name, coins);

      const badges = document.createElement("div");
      badges.className = "badges";
      if (p.id === game.youId) {
        const youBadge = document.createElement("span");
        youBadge.className = "badge";
        youBadge.textContent = "you";
        badges.append(youBadge);
      }
      if (p.id === turnId) {
        const turnBadge = document.createElement("span");
        turnBadge.className = "badge";
        turnBadge.textContent = "in the light";
        badges.append(turnBadge);
      }
      if (!p.alive) {
        const deadBadge = document.createElement("span");
        deadBadge.className = "badge";
        deadBadge.textContent = "unmasked";
        badges.append(deadBadge);
      }

      const hidden = document.createElement("div");
      hidden.className = "mini-cards";
      for (let i = 0; i < p.faceDownCount; i += 1) {
        hidden.append(makeCard(null, { kind: "back", mini: true }));
      }

      const revealed = document.createElement("div");
      revealed.className = "mini-cards";
      if (p.revealed.length === 0) {
        const none = document.createElement("span");
        none.className = "help";
        none.textContent = "No revealed influence";
        revealed.append(none);
      } else {
        for (const character of p.revealed) {
          revealed.append(makeCard(character, { kind: "revealed", mini: true }));
        }
      }

      li.append(top, badges, hidden, revealed);
      return li;
    }),
  );

  els.yourCards.replaceChildren();
  if (you?.influence?.length) {
    for (const character of you.influence) {
      els.yourCards.append(makeCard(character, { kind: "face" }));
    }
  } else {
    const empty = document.createElement("p");
    empty.className = "help";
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
      for (const role of Object.keys(ROLE_META)) {
        if (event.text.includes(role)) {
          li.classList.add(`role-${role}`);
          break;
        }
      }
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
        button.setAttribute("aria-pressed", "false");
        button.append(makeCard(character, { kind: "face" }));
        const caption = document.createElement("span");
        caption.className = "help";
        caption.textContent = `${index + 1}. ${character}`;
        button.append(caption);
        button.addEventListener("click", () => {
          if (exchangeKeep.has(index)) exchangeKeep.delete(index);
          else if (exchangeKeep.size < game.phase.keepCount) exchangeKeep.add(index);
          const kept = exchangeKeep.has(index);
          button.setAttribute("aria-pressed", kept ? "true" : "false");
          caption.textContent = `${index + 1}. ${character}${kept ? " [keep]" : ""}`;
        });
        return button;
      }),
    );
    return;
  }

  game.legal.forEach((choice, index) => {
    const button = document.createElement("button");
    button.type = "button";
    button.textContent = `${index + 1}. ${choice.label}`;
    if (choice.type === "Block") button.dataset.claim = choice.claim;
    if (choice.type === "LoseInfluence") button.dataset.claim = choice.character;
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
