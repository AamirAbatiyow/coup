const STORAGE_KEY = "coup.session";

const CARD_SRC = {
  Duke: "/cards/duke.svg",
  Assassin: "/cards/assassin.svg",
  Captain: "/cards/captain.svg",
  Ambassador: "/cards/ambassador.svg",
  Contessa: "/cards/contessa.svg",
};

const ACTION_META = {
  Income: { label: "Income", cost: "+1" },
  ForeignAid: { label: "Foreign Aid", cost: "+2" },
  Coup: { label: "Coup", cost: "7", targeted: true },
  Tax: { label: "Tax", cost: "+3" },
  Assassinate: { label: "Assassinate", cost: "3", targeted: true },
  Steal: { label: "Steal", cost: "", targeted: true },
  Exchange: { label: "Exchange", cost: "" },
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
  phaseKicker: document.getElementById("phase-kicker"),
  phaseHeader: document.getElementById("phase-header"),
  hudTurn: document.getElementById("hud-turn"),
  hudRoom: document.getElementById("hud-room"),
  leave: document.getElementById("leave"),
  logToggle: document.getElementById("log-toggle"),
  logDrawer: document.getElementById("log-drawer"),
  logClose: document.getElementById("log-close"),
  opponentArc: document.getElementById("opponent-arc"),
  courtCount: document.getElementById("court-count"),
  treasuryCount: document.getElementById("treasury-count"),
  targetHint: document.getElementById("target-hint"),
  feed: document.getElementById("feed"),
  latestEvent: document.getElementById("latest-event"),
  feedFull: document.getElementById("feed-full"),
  selfName: document.getElementById("self-name"),
  selfCoins: document.getElementById("self-coins"),
  selfRevealed: document.getElementById("self-revealed"),
  hand: document.getElementById("hand"),
  actionRail: document.getElementById("action-rail"),
  exchange: document.getElementById("exchange"),
  exchangePool: document.getElementById("exchange-pool"),
  exchangeTally: document.getElementById("exchange-tally"),
  responseStack: document.getElementById("response-stack"),
  rematch: document.getElementById("rematch"),
};

let ws;
let session = loadSession();
let latestLobby = null;
let latestGame = null;
let exchangeKeep = new Set();
let pendingTargetType = null;
let selectedTargetId = null;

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
    pendingTargetType = null;
    selectedTargetId = null;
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
    pendingTargetType = null;
    selectedTargetId = null;
    exchangeKeep = new Set();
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

function phaseKicker(game) {
  switch (game.phase.type) {
    case "AwaitingAction":
      return game.phase.playerId === game.youId ? "Your move" : "A courtier acts";
    case "AwaitingActionResponse":
      return game.phase.window === "challenge" ? "Challenge" : "Block";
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

function phaseText(game) {
  const phase = game.phase;
  switch (phase.type) {
    case "AwaitingAction":
      return phase.playerId === game.youId
        ? "Your move"
        : `${playerName(phase.playerId)} to act`;
    case "AwaitingActionResponse":
      return phase.window === "challenge"
        ? `Challenge ${describeAction(phase.action)}?`
        : `Block ${describeAction(phase.action)}?`;
    case "AwaitingBlockResponse":
      return `${playerName(phase.blockerId)} blocks with ${phase.claim}`;
    case "AwaitingInfluenceLoss":
      return phase.playerId === game.youId
        ? "Choose an influence to lose"
        : `${playerName(phase.playerId)} must lose influence`;
    case "AwaitingExchangeSelection":
      return phase.playerId === game.youId
        ? "Exchange with the Court"
        : `${playerName(phase.playerId)} is exchanging`;
    case "GameOver":
      return `${playerName(phase.winnerId)} wins`;
    default:
      return phase.type;
  }
}

function describeAction(action) {
  const name = action.type === "ForeignAid" ? "Foreign Aid" : action.type;
  if (action.targetId) return `${name} → ${playerName(action.targetId)}`;
  return name;
}

function ledgerText(text) {
  return String(text).replaceAll("ForeignAid", "Foreign Aid");
}

function render() {
  const inRoom = Boolean(latestLobby);
  const inGame = Boolean(latestGame);
  els.home.hidden = inRoom;
  els.lobby.hidden = !inRoom || inGame;
  els.game.hidden = !inGame;
  document.body.classList.toggle("in-lobby", inRoom && !inGame);
  document.body.classList.toggle("in-game", inGame);
  els.leave.hidden = !inRoom;
  els.logToggle.hidden = !inGame;
  els.hudTurn.hidden = !inGame;
  els.hudRoom.hidden = !inGame;
  if (!inGame) els.logDrawer.hidden = true;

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

function coinRow(count) {
  const wrap = document.createElement("div");
  wrap.className = "coin-row";
  const icon = document.createElement("img");
  icon.src = "/art/coin.svg";
  icon.alt = "";
  const n = document.createElement("span");
  n.className = "coin-count";
  n.textContent = String(count);
  wrap.append(icon, n);
  return wrap;
}

function cardImage(character, className) {
  const img = document.createElement("img");
  img.className = className || "card-art";
  img.draggable = false;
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

function initials(name) {
  return name
    .split(/\s+/)
    .map((part) => part[0])
    .join("")
    .slice(0, 2)
    .toUpperCase();
}

function actingId(game) {
  const phase = game.phase;
  if (phase.type === "AwaitingAction") return phase.playerId;
  if (phase.type === "AwaitingInfluenceLoss") return phase.playerId;
  if (phase.type === "AwaitingExchangeSelection") return phase.playerId;
  if (phase.type === "AwaitingActionResponse") return phase.actorId;
  if (phase.type === "AwaitingBlockResponse") return phase.blockerId;
  return null;
}

function targetedChoices(game, type) {
  return game.legal.filter(
    (choice) =>
      choice.type === "DeclareAction" &&
      choice.action.type === type &&
      choice.action.targetId,
  );
}

function renderGame() {
  const game = latestGame;
  const you = game.players.find((p) => p.id === game.youId);
  const headline = phaseText(game);
  const kicker = phaseKicker(game);
  els.phaseKicker.textContent = kicker;
  els.phaseKicker.hidden = kicker.toLowerCase() === headline.toLowerCase();
  els.phaseHeader.textContent = headline;
  els.hudTurn.textContent = `Turn ${game.turn}`;
  els.hudRoom.textContent = latestLobby?.room || "";
  els.courtCount.textContent = String(game.deckCount);
  els.treasuryCount.textContent = String(game.treasury);

  const opponents = game.players.filter((p) => p.id !== game.youId);
  const acting = actingId(game);
  const targetIds = new Set(
    pendingTargetType
      ? targetedChoices(game, pendingTargetType).map((c) => c.action.targetId)
      : [],
  );

  els.opponentArc.dataset.count = String(opponents.length);
  els.opponentArc.replaceChildren(
    ...opponents.map((p, index) => {
      const seat = document.createElement("button");
      seat.type = "button";
      seat.className = "seat";
      seat.dataset.playerId = p.id;
      if (!p.alive) seat.classList.add("dead");
      if (p.id === acting) seat.classList.add("acting");
      if (targetIds.has(p.id)) seat.classList.add("targetable");
      if (selectedTargetId === p.id) seat.classList.add("chosen");
      const arc = opponents.length > 1 ? index - (opponents.length - 1) / 2 : 0;
      seat.style.setProperty("--arc", String(Math.abs(arc)));

      const portrait = document.createElement("span");
      portrait.className = "portrait";
      portrait.textContent = initials(p.name);

      const name = document.createElement("span");
      name.className = "who-name";
      name.textContent = p.name;

      const coins = coinRow(p.coins);
      const pips = document.createElement("span");
      pips.className = "pips";
      for (let i = 0; i < p.faceDownCount; i += 1) {
        pips.append(cardImage(null, "pip-back"));
      }
      for (const character of p.revealed) {
        pips.append(cardImage(character, "pip-face"));
      }
      if (!p.alive && p.revealed.length === 0) {
        const out = document.createElement("span");
        out.className = "out-mark";
        out.textContent = "out";
        pips.append(out);
      }

      seat.append(portrait, name, coins, pips);
      seat.addEventListener("click", () => onSeatTap(p.id));
      return seat;
    }),
  );

  els.selfName.textContent = you?.alive === false ? `${you.name} · out` : you?.name || "You";
  els.selfCoins.replaceChildren(coinRow(you?.coins ?? 0));
  els.selfRevealed.replaceChildren(
    ...(you?.revealed || []).map((character) => cardImage(character, "pip-face")),
  );

  renderHand(game, you);
  renderChoices(game);
  renderFeed(game);
  els.game.classList.toggle("has-stack", els.responseStack.childElementCount > 0);
  els.game.classList.toggle("game-over", game.phase.type === "GameOver");
  els.game.classList.toggle(
    "exchanging",
    game.phase.type === "AwaitingExchangeSelection" &&
      game.phase.playerId === game.youId,
  );
  els.rematch.hidden = true;
  els.status.textContent = "Connected";

  if (pendingTargetType) {
    els.targetHint.hidden = false;
    els.targetHint.textContent = `Tap a rival to ${pendingTargetType}`;
  } else if (
    game.phase.type === "AwaitingInfluenceLoss" &&
    game.phase.playerId === game.youId
  ) {
    els.targetHint.hidden = false;
    els.targetHint.textContent = "Tap a card in hand to reveal it.";
  } else {
    els.targetHint.hidden = true;
    els.targetHint.textContent = "";
  }

  const latest = els.latestEvent.textContent || "";
  const dullLatest = /'s turn\.?$/i.test(latest) || latest === "The chamber is quiet.";
  els.latestEvent.hidden =
    !els.targetHint.hidden || game.phase.type === "GameOver" || dullLatest;
}

function renderHand(game, you) {
  els.hand.replaceChildren();
  els.hand.classList.toggle(
    "losing",
    game.phase.type === "AwaitingInfluenceLoss" && game.phase.playerId === game.youId,
  );

  if (!you?.alive) {
    const faces = you?.revealed || [];
    if (faces.length) {
      faces.forEach((character) => {
        const card = document.createElement("div");
        card.className = "hand-card revealed-card";
        card.append(cardImage(character));
        els.hand.append(card);
      });
      return;
    }
    const note = document.createElement("p");
    note.className = "help";
    note.textContent = "You are out. Watch the table.";
    els.hand.append(note);
    return;
  }

  const losing =
    game.phase.type === "AwaitingInfluenceLoss" && game.phase.playerId === game.youId;

  (you.influence || []).forEach((character, index) => {
    const card = document.createElement(losing ? "button" : "div");
    if (losing) card.type = "button";
    card.className = losing ? "hand-card losing-card" : "hand-card";
    card.append(cardImage(character));
    if (losing) {
      card.setAttribute("aria-label", `Reveal ${character}`);
      card.addEventListener("click", () => {
        const choice = game.legal.find(
          (c) => c.type === "LoseInfluence" && c.cardIndex === index,
        );
        if (choice) sendChoice(choice);
      });
    }
    els.hand.append(card);
  });
}

function renderChoices(game) {
  els.actionRail.replaceChildren();
  els.responseStack.replaceChildren();
  els.exchange.hidden = true;
  document.getElementById("self-zone")?.classList.remove("exchanging");

  if (
    game.phase.type === "AwaitingExchangeSelection" &&
    game.phase.playerId === game.youId &&
    game.phase.pool
  ) {
    els.exchange.hidden = false;
    document.getElementById("self-zone")?.classList.add("exchanging");
    els.hand.replaceChildren();
    const keepCount = game.phase.keepCount ?? 0;
    els.exchangeTally.textContent = `Keep ${exchangeKeep.size} of ${keepCount}`;
    els.exchangePool.replaceChildren(
      ...game.phase.pool.map((character, index) => {
        const button = document.createElement("button");
        button.type = "button";
        button.className = "hand-card";
        if (exchangeKeep.has(index)) button.classList.add("kept");
        button.setAttribute("aria-pressed", exchangeKeep.has(index) ? "true" : "false");
        button.append(cardImage(character));
        button.addEventListener("click", () => {
          if (exchangeKeep.has(index)) exchangeKeep.delete(index);
          else if (exchangeKeep.size < keepCount) exchangeKeep.add(index);
          renderChoices(game);
        });
        return button;
      }),
    );
    const confirm = document.createElement("button");
    confirm.type = "button";
    confirm.className = "stack-btn resolve";
    confirm.id = "exchange-confirm";
    confirm.textContent = "Resolve";
    confirm.disabled = exchangeKeep.size !== keepCount;
    confirm.addEventListener("click", confirmExchange);
    els.responseStack.append(confirm);
    els.game.classList.add("has-stack");
    return;
  }

  const responses = game.legal.filter((c) =>
    ["Challenge", "Pass", "Block"].includes(c.type),
  );
  const actions = game.legal.filter((c) => c.type === "DeclareAction");

  if (actions.length) {
    const seen = new Set();
    for (const choice of actions) {
      const type = choice.action.type;
      if (seen.has(type)) continue;
      seen.add(type);
      const meta = ACTION_META[type];
      const chip = document.createElement("button");
      chip.type = "button";
      chip.className = "action-chip";
      if (pendingTargetType === type) chip.classList.add("armed");
      chip.dataset.action = type;
      chip.append(meta.label);
      if (meta.cost) {
        const cost = document.createElement("span");
        cost.className = "cost";
        cost.textContent = meta.cost;
        chip.append(cost);
      }
      chip.addEventListener("click", () => onActionTap(choice, game));
      els.actionRail.append(chip);
    }
  }

  for (const choice of responses) {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "stack-btn";
    if (choice.type === "Challenge") {
      button.classList.add("challenge");
      button.textContent = "Challenge";
    } else if (choice.type === "Pass") {
      button.classList.add("pass");
      button.textContent = "Pass";
    } else {
      button.classList.add("block");
      button.textContent = `Block ${choice.claim}`;
    }
    button.addEventListener("click", () => sendChoice(choice));
    els.responseStack.append(button);
  }

  if (game.phase.type === "GameOver") {
    const rematch = document.createElement("button");
    rematch.type = "button";
    rematch.className = "stack-btn resolve";
    rematch.textContent = "Rematch";
    rematch.addEventListener("click", () => send({ type: "rematch" }));
    els.responseStack.append(rematch);
  }

  els.game.classList.toggle("has-stack", els.responseStack.childElementCount > 0);

  if (pendingTargetType) {
    const cancel = document.createElement("button");
    cancel.type = "button";
    cancel.className = "action-chip cancel";
    cancel.textContent = "Cancel";
    cancel.addEventListener("click", () => {
      pendingTargetType = null;
      selectedTargetId = null;
      renderGame();
    });
    els.actionRail.append(cancel);
  }
}

function renderFeed(game) {
  const items = game.events.map((event) => {
    const li = document.createElement("li");
    li.textContent = ledgerText(event.text);
    return li;
  });
  const tickerItems = items.filter((item) => !/'s turn\.?$/i.test(item.textContent || ""));
  els.feed.replaceChildren(...tickerItems.slice(-3).map((n) => n.cloneNode(true)));
  els.feedFull.replaceChildren(...items);
  const last = game.events[game.events.length - 1];
  els.latestEvent.textContent = last ? ledgerText(last.text) : "The chamber is quiet.";
  els.feed.scrollTop = els.feed.scrollHeight;
  els.feedFull.scrollTop = els.feedFull.scrollHeight;
}

function onActionTap(choice, game) {
  const type = choice.action.type;
  const meta = ACTION_META[type];
  if (!meta?.targeted) {
    sendChoice(choice);
    return;
  }
  if (selectedTargetId) {
    const match = targetedChoices(game, type).find(
      (c) => c.action.targetId === selectedTargetId,
    );
    if (match) {
      sendChoice(match);
      return;
    }
  }
  const targets = targetedChoices(game, type);
  if (targets.length === 1) {
    sendChoice(targets[0]);
    return;
  }
  pendingTargetType = type;
  renderGame();
}

function onSeatTap(playerId) {
  const game = latestGame;
  if (!game) return;
  selectedTargetId = playerId;
  if (!pendingTargetType) {
    renderGame();
    return;
  }
  const match = targetedChoices(game, pendingTargetType).find(
    (c) => c.action.targetId === playerId,
  );
  if (match) sendChoice(match);
}

function sendChoice(choice) {
  pendingTargetType = null;
  selectedTargetId = null;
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
els.leave.addEventListener("click", () => send({ type: "leave" }));
els.rematch.addEventListener("click", () => send({ type: "rematch" }));
els.logToggle.addEventListener("click", () => {
  els.logDrawer.hidden = false;
});
els.logClose.addEventListener("click", () => {
  els.logDrawer.hidden = true;
});

document.addEventListener("keydown", (event) => {
  if (event.target instanceof HTMLInputElement) return;
  if (event.key === "Escape") {
    if (!els.logDrawer.hidden) {
      els.logDrawer.hidden = true;
      return;
    }
    pendingTargetType = null;
    selectedTargetId = null;
    if (latestGame) renderGame();
    return;
  }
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
