const STORAGE_KEY = "coup.session";

const ROLE = {
  Duke: { band: "duke", mark: "D", action: "Tax, take 3", block: "Blocks Foreign Aid" },
  Assassin: { band: "assassin", mark: "A", action: "Assassinate, pay 3", block: "No block" },
  Captain: { band: "captain", mark: "C", action: "Steal 2 coins", block: "Blocks steal" },
  Ambassador: { band: "ambassador", mark: "M", action: "Exchange cards", block: "Blocks steal" },
  Contessa: { band: "contessa", mark: "T", action: "No action", block: "Blocks assassination" },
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
  treasuryVisual: document.getElementById("treasury-visual"),
  tableSlip: document.getElementById("table-slip"),
  yourCoins: document.getElementById("your-coins"),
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
  const names = {
    Income: "Income",
    ForeignAid: "Foreign Aid",
    Coup: "Coup",
    Tax: "Tax",
    Assassinate: "Assassinate",
    Steal: "Steal",
    Exchange: "Exchange",
  };
  const label = names[action.type] || action.type;
  if (action.targetId) return `${label} on ${playerName(action.targetId)}`;
  return label;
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

function makeCardFace(character) {
  const meta = ROLE[character] || {
    band: "duke",
    mark: "?",
    action: "",
    block: "",
  };
  const card = document.createElement("article");
  card.className = `card card-face card-${meta.band}`;
  card.innerHTML = `
    <div class="card-head">${character}</div>
    <div class="card-body"><div class="card-monogram">${meta.mark}</div></div>
    <div class="card-foot"><span>${meta.action}</span><span>${meta.block}</span></div>
  `;
  return card;
}

function makeCoin(count) {
  const wrap = document.createElement("div");
  wrap.className = "coin-readout";
  const coin = document.createElement("div");
  coin.className = "coin-stack";
  coin.innerHTML = `<span>${count}</span>`;
  const label = document.createElement("span");
  label.textContent = count === 1 ? "coin" : "coins";
  wrap.append(coin, label);
  return wrap;
}

function tableSlipText(game) {
  const phase = game.phase;
  if (phase.type === "AwaitingActionResponse") {
    const claim =
      phase.action.type === "Tax"
        ? "Duke"
        : phase.action.type === "Assassinate"
          ? "Assassin"
          : phase.action.type === "Steal"
            ? "Captain"
            : phase.action.type === "Exchange"
              ? "Ambassador"
              : null;
    const action = describeAction(phase.action);
    if (phase.window === "challenge") {
      return claim
        ? `${playerName(phase.actorId)} claims ${claim} and declares ${action}. Challenge the claim, or pass.`
        : `${playerName(phase.actorId)} declares ${action}. Challenge, or pass.`;
    }
    return `${playerName(phase.actorId)} declares ${action}. Block if you can, or pass.`;
  }
  if (phase.type === "AwaitingBlockResponse") {
    return `${playerName(phase.blockerId)} blocks with ${phase.claim}. Challenge the block, or pass.`;
  }
  if (phase.type === "AwaitingInfluenceLoss") {
    return `${playerName(phase.playerId)} must turn one influence face up.`;
  }
  if (phase.type === "GameOver") {
    return `${playerName(phase.winnerId)} holds the last influence.`;
  }
  return "";
}

function makeCardBack() {
  const card = document.createElement("article");
  card.className = "card card-back";
  card.setAttribute("aria-label", "Face-down influence");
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

  const seats = lobby.seats.map((seat) => {
    const li = document.createElement("li");
    const name = document.createElement("div");
    name.className = "seat-name";
    name.textContent = seat.name;
    const meta = document.createElement("div");
    meta.className = "seat-meta";
    const bits = [];
    if (seat.host) bits.push("host");
    if (seat.bot) bits.push("bot");
    if (!seat.connected && !seat.bot) bits.push("disconnected");
    if (seat.id === lobby.youId) bits.push("you");
    meta.textContent = bits.join(" · ") || "seated";
    li.append(name, meta);
    if (seat.bot && lobby.youId === lobby.hostId) {
      const remove = document.createElement("button");
      remove.type = "button";
      remove.className = "btn btn-small seat-remove";
      remove.textContent = "Remove";
      remove.addEventListener("click", () =>
        send({ type: "removeBot", botId: seat.id }),
      );
      li.append(remove);
    }
    return li;
  });

  if (lobby.seats.length < 6) {
    const empty = document.createElement("li");
    empty.className = "empty";
    empty.innerHTML = `<div class="seat-name">Open seat</div><div class="seat-meta">${6 - lobby.seats.length} remaining</div>`;
    seats.push(empty);
  }
  els.seatList.replaceChildren(...seats);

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
    start.className = "btn btn-ink";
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
  const acting = new Set(actingIds(game));
  els.phaseHeader.textContent = phaseText(game);
  els.meta.textContent = `Turn ${game.turn} · Court ${game.deckCount} · Treasury ${game.treasury}${
    game.seed != null ? ` · Seed ${game.seed}` : ""
  }${game.twoPlayerStartingCoinRule ? " · 2-player starting-coin rule" : ""}`;

  els.treasuryVisual.replaceChildren();
  const treasuryCoin = document.createElement("div");
  treasuryCoin.className = "coin-stack";
  treasuryCoin.innerHTML = `<span>${game.treasury}</span>`;
  const treasuryLabel = document.createElement("span");
  treasuryLabel.textContent = "in the treasury";
  els.treasuryVisual.append(treasuryCoin, treasuryLabel);

  const slip = tableSlipText(game);
  els.tableSlip.hidden = !slip;
  els.tableSlip.textContent = slip;

  const seated = game.players.filter((p) => p.id !== game.youId);
  const shown = seated.length ? seated : game.players;
  els.players.replaceChildren(
    ...shown.map((p) => {
      const li = document.createElement("li");
      li.className = "player-seat";
      if (!p.alive) li.classList.add("dead");
      if (acting.has(p.id)) li.classList.add("acting");
      const plate = document.createElement("div");
      plate.className = "seat-nameplate";
      const title = document.createElement("h4");
      title.textContent = p.name;
      plate.append(title, makeCoin(p.coins));
      const hand = document.createElement("div");
      hand.className = "mini-hand";
      for (let i = 0; i < p.faceDownCount; i++) {
        const mini = document.createElement("span");
        mini.className = "mini-card";
        hand.append(mini);
      }
      for (const character of p.revealed) {
        const mini = document.createElement("span");
        mini.className = "mini-card revealed";
        mini.textContent = (ROLE[character] || { mark: "?" }).mark;
        mini.title = character;
        hand.append(mini);
      }
      li.append(plate, hand);
      if (!p.alive) {
        const gone = document.createElement("div");
        gone.className = "seat-meta";
        gone.textContent = "eliminated";
        li.append(gone);
      }
      return li;
    }),
  );

  els.yourCards.replaceChildren();
  els.yourCoins.replaceChildren();
  if (you) {
    els.yourCoins.append(makeCoin(you.coins));
  }
  if (you?.influence?.length) {
    for (const character of you.influence) {
      els.yourCards.append(makeCardFace(character));
    }
  } else if (you?.alive) {
    els.yourCards.append(document.createTextNode("(none)"));
  } else {
    const note = document.createElement("p");
    note.className = "note-on-felt";
    note.textContent = "You are spectating. Hidden cards stay hidden.";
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
  if (choice.type === "Challenge") return "choice-challenge";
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
    els.exchangePool.replaceChildren(
      ...game.phase.pool.map((character, index) => {
        const button = document.createElement("button");
        button.type = "button";
        button.className = "card-pick";
        button.append(makeCardFace(character));
        button.addEventListener("click", () => {
          if (exchangeKeep.has(index)) exchangeKeep.delete(index);
          else if (exchangeKeep.size < game.phase.keepCount) exchangeKeep.add(index);
          button.setAttribute(
            "aria-pressed",
            exchangeKeep.has(index) ? "true" : "false",
          );
        });
        return button;
      }),
    );
    return;
  }

  game.legal.forEach((choice, index) => {
    const button = document.createElement("button");
    button.type = "button";
    button.className = choiceClass(choice);
    button.textContent = `${index + 1}. ${choice.label}`;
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
