const STORAGE_KEY = "coup.session";

const CHARACTER_MARK = {
  Duke: "D",
  Assassin: "X",
  Captain: "K",
  Ambassador: "A",
  Contessa: "C",
};

const ACTION_COPY = {
  Income: { title: "Income", cost: "+1 coin" },
  ForeignAid: { title: "Foreign Aid", cost: "+2 coins" },
  Tax: { title: "Tax", cost: "Claim Duke · +3" },
  Exchange: { title: "Exchange", cost: "Claim Ambassador" },
  Steal: { title: "Steal", cost: "Claim Captain" },
  Assassinate: { title: "Assassinate", cost: "Claim Assassin · 3" },
  Coup: { title: "Coup", cost: "Pay 7" },
};

const els = {
  status: document.getElementById("status"),
  home: document.getElementById("home"),
  lobby: document.getElementById("lobby"),
  game: document.getElementById("game"),
  unmask: document.getElementById("unmask"),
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
  roomChip: document.getElementById("room-chip"),
  courtCount: document.getElementById("court-count"),
  treasuryCount: document.getElementById("treasury-count"),
  opponents: document.getElementById("opponents"),
  treasuryCoins: document.getElementById("treasury-coins"),
  youName: document.getElementById("you-name"),
  youCoins: document.getElementById("you-coins"),
  players: document.getElementById("players"),
  yourCards: document.getElementById("your-cards"),
  promptCopy: document.getElementById("prompt-copy"),
  choices: document.getElementById("choices"),
  exchange: document.getElementById("exchange"),
  exchangePool: document.getElementById("exchange-pool"),
  exchangeConfirm: document.getElementById("exchange-confirm"),
  feed: document.getElementById("feed"),
  rematch: document.getElementById("rematch"),
  rematchBottom: document.getElementById("rematch-bottom"),
  unmaskWinner: document.getElementById("unmask-winner"),
  unmaskSeed: document.getElementById("unmask-seed"),
  unmaskSeats: document.getElementById("unmask-seats"),
  unmaskBluffs: document.getElementById("unmask-bluffs"),
  toast: document.getElementById("toast"),
};

let ws;
let session = loadSession();
let latestLobby = null;
let latestGame = null;
let exchangeKeep = new Set();
let pendingAction = null;
let toastTimer = 0;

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
  if (message && latestGame) {
    els.toast.hidden = false;
    els.toast.textContent = message;
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => {
      els.toast.hidden = true;
    }, 2800);
  }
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
    pendingAction = null;
    history.replaceState(null, "", "/");
    render();
    return;
  }
  if (message.type === "lobby") {
    latestLobby = message.lobby;
    latestGame = null;
    pendingAction = null;
    render();
    return;
  }
  if (message.type === "state") {
    latestLobby = message.lobby;
    latestGame = message.game;
    pendingAction = null;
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

function setScreen(name) {
  document.body.dataset.screen = name;
}

function render() {
  const inRoom = Boolean(latestLobby);
  const inGame = Boolean(latestGame);
  const gameOver = latestGame?.phase.type === "GameOver";
  els.home.hidden = inRoom;
  els.lobby.hidden = !inRoom || inGame;
  els.game.hidden = !inGame || gameOver;
  els.unmask.hidden = !gameOver;

  if (!inRoom) {
    setScreen("home");
    els.status.textContent =
      ws?.readyState === WebSocket.OPEN ? "Connected" : els.status.textContent;
    return;
  }

  if (!inGame) {
    setScreen("lobby");
    renderLobby();
    return;
  }

  if (gameOver) {
    setScreen("unmask");
    renderUnmask();
    window.scrollTo(0, 0);
    return;
  }

  setScreen("game");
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
      const bits = [seat.name];
      if (seat.host) bits.push("host");
      if (seat.bot) bits.push("bot");
      if (!seat.connected && !seat.bot) bits.push("disconnected");
      if (seat.id === lobby.youId) bits.push("you");
      const label = document.createElement("span");
      label.textContent = bits.join(" · ");
      li.append(label);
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
    start.className = "btn btn-brass";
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

function cardEl(character, options = {}) {
  const card = document.createElement(options.button ? "button" : "div");
  if (options.button) card.type = "button";
  card.className = "card";
  if (!character) {
    card.classList.add("back");
    card.innerHTML = `<span class="card-role">Court</span><span class="card-mark">◆</span><span class="card-back-label">Hidden</span>`;
    return card;
  }
  card.classList.add(character.toLowerCase());
  if (options.lost) card.classList.add("lost");
  if (options.button) card.classList.add("selectable");
  card.innerHTML = `<span class="card-role">${character}</span><span class="card-mark">${
    CHARACTER_MARK[character] || "?"
  }</span><span>${options.caption || (options.lost ? "Revealed" : "Held")}</span>`;
  return card;
}

function coinsEl(count) {
  const wrap = document.createElement("div");
  wrap.className = "coin-row";
  const shown = Math.min(count, 8);
  for (let i = 0; i < shown; i += 1) {
    const coin = document.createElement("span");
    coin.className = "coin";
    wrap.append(coin);
  }
  const label = document.createElement("span");
  label.className = "seat-meta";
  label.textContent = `${count} coin${count === 1 ? "" : "s"}`;
  wrap.append(label);
  return wrap;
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

function targetableIds(game) {
  if (!pendingAction) return new Set();
  return new Set(
    game.legal
      .filter(
        (choice) =>
          choice.type === "DeclareAction" &&
          choice.action.type === pendingAction &&
          choice.action.targetId,
      )
      .map((choice) => choice.action.targetId),
  );
}

function renderGame() {
  const game = latestGame;
  const you = game.players.find((p) => p.id === game.youId);
  const turnId = activePlayerId(game);
  const targets = targetableIds(game);

  els.phaseHeader.textContent = phaseText(game);
  els.promptCopy.textContent = pendingAction
    ? `Choose a target for ${ACTION_COPY[pendingAction]?.title || pendingAction}.`
    : phaseText(game);
  els.roomChip.textContent = latestLobby ? `Table ${latestLobby.room}` : "Table";
  els.meta.textContent = `Turn ${game.turn}${
    game.twoPlayerStartingCoinRule ? " · 2-player starting-coin rule" : ""
  }`;
  els.courtCount.textContent = String(game.deckCount);
  els.treasuryCount.textContent = String(game.treasury);
  els.treasuryCoins.replaceChildren(...coinsEl(Math.min(game.treasury, 10)).childNodes);

  const opponents = game.players.filter((p) => p.id !== game.youId);
  els.opponents.replaceChildren(
    ...opponents.map((p) => {
      const seat = document.createElement("article");
      seat.className = "seat";
      seat.dataset.playerId = p.id;
      if (p.id === turnId) seat.classList.add("is-turn");
      if (!p.alive) seat.classList.add("is-dead");
      if (targets.has(p.id)) {
        seat.classList.add("is-targetable");
        seat.addEventListener("click", () => chooseTarget(p.id));
      }
      const name = document.createElement("div");
      name.className = "seat-name";
      const nameText = document.createElement("span");
      nameText.textContent = p.name;
      const statusText = document.createElement("span");
      statusText.textContent = p.alive ? "" : "Out";
      name.append(nameText, statusText);
      const cards = document.createElement("div");
      cards.className = "card-row";
      for (let i = 0; i < p.faceDownCount; i += 1) {
        const back = cardEl(null);
        back.classList.add("mini");
        cards.append(back);
      }
      for (const lost of p.revealed) {
        const revealed = cardEl(lost, { lost: true, caption: "Lost" });
        revealed.classList.add("mini");
        cards.append(revealed);
      }
      seat.append(name, coinsEl(p.coins), cards);
      return seat;
    }),
  );

  els.youName.textContent = you?.name || "You";
  els.youCoins.textContent = you
    ? `${you.coins} coin${you.coins === 1 ? "" : "s"}`
    : "";

  const losing =
    game.phase.type === "AwaitingInfluenceLoss" &&
    game.phase.playerId === game.youId;
  els.yourCards.replaceChildren();
  if (you?.influence?.length) {
    you.influence.forEach((character, index) => {
      const loseChoice = game.legal.find(
        (choice) => choice.type === "LoseInfluence" && choice.cardIndex === index,
      );
      const card = cardEl(character, {
        button: Boolean(losing && loseChoice),
        caption: losing ? "Reveal this" : "Held",
      });
      if (losing && loseChoice) {
        card.addEventListener("click", () => sendChoice(loseChoice));
      }
      els.yourCards.append(card);
    });
  } else if (you && !you.alive) {
    const note = document.createElement("p");
    note.className = "note";
    note.textContent = "You are spectating. Hidden cards stay hidden.";
    els.yourCards.append(note);
  }

  if (you?.revealed?.length) {
    you.revealed.forEach((character) => {
      els.yourCards.append(cardEl(character, { lost: true }));
    });
  }

  els.players.replaceChildren(
    ...game.players.map((p) => {
      const li = document.createElement("li");
      li.textContent = `${p.name}: ${p.coins}`;
      return li;
    }),
  );

  renderChoices(game);
  els.feed.replaceChildren(
    ...game.events.map((event) => {
      const li = document.createElement("li");
      li.textContent = event.text;
      return li;
    }),
  );
  els.feed.scrollTop = els.feed.scrollHeight;
  els.status.textContent = "Connected";
}

function groupedActions(game) {
  const groups = new Map();
  for (const choice of game.legal) {
    if (choice.type !== "DeclareAction") continue;
    const key = choice.action.type;
    if (!groups.has(key)) groups.set(key, []);
    groups.get(key).push(choice);
  }
  return groups;
}

function renderExchange(game) {
  els.exchange.hidden = false;
  els.exchangePool.replaceChildren(
    ...game.phase.pool.map((character, index) => {
      const kept = exchangeKeep.has(index);
      const card = cardEl(character, {
        button: true,
        caption: kept ? "Keep" : "Return",
      });
      if (kept) card.classList.add("kept");
      card.addEventListener("click", () => {
        if (exchangeKeep.has(index)) exchangeKeep.delete(index);
        else if (exchangeKeep.size < game.phase.keepCount) exchangeKeep.add(index);
        renderExchange(latestGame);
      });
      return card;
    }),
  );
}

function renderChoices(game) {
  els.choices.replaceChildren();
  els.exchange.hidden = true;

  if (
    game.phase.type === "AwaitingExchangeSelection" &&
    game.phase.playerId === game.youId &&
    game.phase.pool
  ) {
    renderExchange(game);
    return;
  }

  exchangeKeep = new Set();

  if (pendingAction) {
    const cancel = document.createElement("button");
    cancel.type = "button";
    cancel.textContent = "Cancel target";
    cancel.addEventListener("click", () => {
      pendingAction = null;
      renderGame();
    });
    els.choices.append(cancel);
    return;
  }

  const actionGroups = groupedActions(game);
  if (actionGroups.size > 0) {
    for (const [type, choices] of actionGroups) {
      const copy = ACTION_COPY[type] || { title: type, cost: "" };
      const button = document.createElement("button");
      button.type = "button";
      button.className = "action-plaque";
      button.dataset.action = type;
      button.innerHTML = `${copy.title}<span class="cost">${copy.cost}</span>`;
      button.addEventListener("click", () => {
        if (choices.length === 1 && !choices[0].action.targetId) {
          sendChoice(choices[0]);
          return;
        }
        pendingAction = type;
        renderGame();
      });
      els.choices.append(button);
    }
  }

  game.legal.forEach((choice, index) => {
    if (choice.type === "DeclareAction" || choice.type === "LoseInfluence") return;
    const button = document.createElement("button");
    button.type = "button";
    button.textContent = choice.label;
    if (choice.type === "Challenge") button.classList.add("challenge");
    if (choice.type === "Pass") button.classList.add("pass");
    button.addEventListener("click", () => sendChoice(choice));
    els.choices.append(button);
  });

  if (game.legal.length === 0) {
    const wait = document.createElement("p");
    wait.className = "note";
    wait.textContent = "Waiting for other players.";
    els.choices.append(wait);
  }
}

function chooseTarget(targetId) {
  if (!latestGame || !pendingAction) return;
  const choice = latestGame.legal.find(
    (entry) =>
      entry.type === "DeclareAction" &&
      entry.action.type === pendingAction &&
      entry.action.targetId === targetId,
  );
  if (choice) sendChoice(choice);
}

function renderUnmask() {
  const game = latestGame;
  const reveal = game.postGame;
  els.unmaskWinner.textContent = `${reveal?.winnerName || playerName(game.phase.winnerId)} holds the Court.`;
  els.unmaskSeed.textContent = game.seed != null ? `Seed ${game.seed}` : "";

  const seats = reveal?.seats || game.players.map((p) => ({
    id: p.id,
    name: p.name,
    alive: p.alive,
    coins: p.coins,
    remaining: p.influence || [],
    lost: p.revealed,
  }));

  els.unmaskSeats.replaceChildren(
    ...seats.map((seat) => {
      const article = document.createElement("article");
      article.className = "unmask-seat";
      if (seat.id === (reveal?.winnerId || game.phase.winnerId)) {
        article.classList.add("is-winner");
      }
      const title = document.createElement("h4");
      title.textContent = `${seat.name}${seat.id === game.youId ? " · you" : ""}${
        seat.alive ? "" : " · eliminated"
      }`;
      const remainingLabel = document.createElement("p");
      remainingLabel.className = "eyebrow";
      remainingLabel.textContent = seat.remaining.length
        ? "Remaining influence"
        : "No influence left";
      const remaining = document.createElement("div");
      remaining.className = "card-row";
      if (seat.remaining.length) {
        seat.remaining.forEach((character) => remaining.append(cardEl(character)));
      }
      const lostLabel = document.createElement("p");
      lostLabel.className = "eyebrow";
      lostLabel.textContent = "Lost during the game";
      const lost = document.createElement("div");
      lost.className = "card-row";
      if (seat.lost.length) {
        seat.lost.forEach((character) =>
          lost.append(cardEl(character, { lost: true, caption: "Lost" })),
        );
      } else {
        const none = document.createElement("p");
        none.className = "note";
        none.textContent = "None";
        lost.append(none);
      }
      article.append(title, remainingLabel, remaining, lostLabel, lost);
      return article;
    }),
  );

  const bluffs = reveal?.bluffs || [];
  if (bluffs.length === 0) {
    const empty = document.createElement("li");
    empty.textContent = "No challenged claims and no unchallenged lies in this game.";
    els.unmaskBluffs.replaceChildren(empty);
  } else {
    els.unmaskBluffs.replaceChildren(
      ...bluffs.map((bluff) => {
        const li = document.createElement("li");
        li.classList.add(bluff.outcome);
        const kicker = document.createElement("span");
        kicker.className = "bluff-kicker";
        const verdict =
          bluff.outcome === "caught"
            ? "Caught bluff"
            : bluff.outcome === "stood" && !bluff.heldClaim
              ? "Bluff stood"
              : bluff.outcome === "proved"
                ? "Honest claim proved"
                : "Claim";
        kicker.textContent = `Turn ${bluff.turn} · ${verdict} · ${bluff.claim}`;
        const text = document.createElement("span");
        text.textContent = bluff.headline;
        li.append(kicker, text);
        return li;
      }),
    );
  }
  els.status.textContent = "Connected";
}

function sendChoice(choice) {
  pendingAction = null;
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
document.getElementById("unmask-leave").addEventListener("click", () => send({ type: "leave" }));
document.getElementById("unmask-leave-bottom").addEventListener("click", () => send({ type: "leave" }));
els.rematch.addEventListener("click", () => send({ type: "rematch" }));
els.rematchBottom.addEventListener("click", () => send({ type: "rematch" }));
els.exchangeConfirm.addEventListener("click", confirmExchange);

document.addEventListener("keydown", (event) => {
  if (event.target instanceof HTMLInputElement) return;
  if (!latestGame || latestGame.phase.type === "GameOver") return;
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
  if (key === "escape") {
    pendingAction = null;
    render();
  }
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
