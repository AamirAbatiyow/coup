const STORAGE_KEY = "coup.session";

const CARD_SRC = {
  Duke: "/cards/duke.svg",
  Assassin: "/cards/assassin.svg",
  Captain: "/cards/captain.svg",
  Ambassador: "/cards/ambassador.svg",
  Contessa: "/cards/contessa.svg",
};

const TARGETED = new Set(["Coup", "Assassinate", "Steal"]);

const ACTION_COST = {
  Income: "+1",
  ForeignAid: "+2",
  Coup: "7",
  Tax: "+3",
  Assassinate: "3",
  Steal: "take 2",
  Exchange: "draw 2",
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
  board: document.getElementById("board"),
  opponents: document.getElementById("opponents"),
  youSeat: document.getElementById("you-seat"),
  hand: document.getElementById("hand"),
  banner: document.getElementById("banner"),
  bannerKicker: document.getElementById("banner-kicker"),
  bannerTitle: document.getElementById("banner-title"),
  bannerSub: document.getElementById("banner-sub"),
  actionTray: document.getElementById("action-tray"),
  responseTray: document.getElementById("response-tray"),
  actionPrompt: document.getElementById("action-prompt"),
  exchange: document.getElementById("exchange"),
  exchangePool: document.getElementById("exchange-pool"),
  exchangeConfirm: document.getElementById("exchange-confirm"),
  exchangeTally: document.getElementById("exchange-tally"),
  feed: document.getElementById("feed"),
  rematch: document.getElementById("rematch"),
  courtCount: document.getElementById("court-count"),
  treasuryCount: document.getElementById("treasury-count"),
  treasuryStack: document.getElementById("treasury-stack"),
  meta: document.getElementById("meta"),
  chronicle: document.getElementById("chronicle"),
  targetingSvg: document.getElementById("targeting-svg"),
  targetingPath: document.getElementById("targeting-path"),
};

let ws;
let session = loadSession();
let latestLobby = null;
let latestGame = null;
let exchangeKeep = new Set();
let targeting = null;
let hoverTargetId = null;
let chronicleOpen = false;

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
    targeting = null;
    hoverTargetId = null;
    history.replaceState(null, "", "/");
    render();
    return;
  }
  if (message.type === "lobby") {
    latestLobby = message.lobby;
    latestGame = null;
    targeting = null;
    render();
    return;
  }
  if (message.type === "state") {
    latestLobby = message.lobby;
    latestGame = message.game;
    if (!stillTargeting(message.game)) {
      targeting = null;
      hoverTargetId = null;
    }
    render();
  }
}

function stillTargeting(game) {
  if (!targeting) return false;
  return game.legal.some(
    (choice) =>
      choice.type === "DeclareAction" && choice.action.type === targeting,
  );
}

function playerName(id) {
  return (
    latestGame?.players.find((p) => p.id === id)?.name ||
    latestLobby?.seats.find((s) => s.id === id)?.name ||
    id
  );
}

function actionName(type) {
  return type === "ForeignAid" ? "Foreign Aid" : type;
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

function cardImage(character, className) {
  const img = document.createElement("img");
  img.className = className || "play-card";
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

function coinStack(count, options = {}) {
  const wrap = document.createElement("div");
  wrap.className = options.className || "coin-stack";
  wrap.setAttribute("aria-label", coinLabel(count));
  const visible = Math.max(count === 0 ? 0 : 1, Math.min(count, options.max || 5));
  for (let i = 0; i < visible; i += 1) {
    const coin = document.createElement("img");
    coin.className = "coin";
    coin.src = "/art/coin.svg";
    coin.alt = "";
    coin.style.setProperty("--i", String(i));
    wrap.append(coin);
  }
  if (count === 0) wrap.classList.add("empty");
  return wrap;
}

function bannerCopy(game) {
  const phase = game.phase;
  const you = game.youId;
  switch (phase.type) {
    case "AwaitingAction":
      if (phase.playerId === you) {
        return {
          tone: "turn",
          kicker: "Your move",
          title: targeting ? `Aim ${actionName(targeting)}` : "Choose an action",
          sub: targeting
            ? "Hover a rival, then strike."
            : "Income, tax, steal, or coup.",
        };
      }
      return {
        tone: "wait",
        kicker: "The table waits",
        title: `${playerName(phase.playerId)} to act`,
        sub: "Watch the felt.",
      };
    case "AwaitingActionResponse":
      return {
        tone: phase.window === "challenge" ? "challenge" : "block",
        kicker: phase.window === "challenge" ? "Challenge window" : "Block window",
        title: `${playerName(phase.actorId)}: ${describeAction(phase.action)}`,
        sub:
          phase.window === "challenge"
            ? "Call the bluff, or let it stand."
            : "Stop the action, or pass.",
      };
    case "AwaitingBlockResponse":
      return {
        tone: "block",
        kicker: "Block claimed",
        title: `${playerName(phase.blockerId)} blocks with ${phase.claim}`,
        sub: "Challenge the block, or pass.",
      };
    case "AwaitingInfluenceLoss":
      return {
        tone: "loss",
        kicker: "Influence falls",
        title:
          phase.playerId === you
            ? "Choose a card to lose"
            : `${playerName(phase.playerId)} must lose influence`,
        sub: phase.reason,
      };
    case "AwaitingExchangeSelection":
      return {
        tone: "turn",
        kicker: "Ambassador audience",
        title:
          phase.playerId === you
            ? "Keep your influence"
            : `${playerName(phase.playerId)} is exchanging`,
        sub: "Court draws stay private.",
      };
    case "GameOver":
      return {
        tone: "win",
        kicker: phase.winnerId === you ? "The table is yours" : "The duel ends",
        title: `${playerName(phase.winnerId)} wins`,
        sub: game.seed != null ? `Seed ${game.seed}` : "Last influence standing.",
      };
    default:
      return { tone: "wait", kicker: "Coup", title: phase.type, sub: "" };
  }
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
  const copy = bannerCopy(game);
  els.banner.className = `banner ${copy.tone}`;
  els.bannerKicker.textContent = copy.kicker;
  els.bannerTitle.textContent = copy.title;
  els.bannerSub.textContent = copy.sub;
  els.meta.textContent = `Turn ${game.turn} · Court ${game.deckCount} · Treasury ${game.treasury}${
    game.twoPlayerStartingCoinRule ? " · 2-player coins" : ""
  }`;
  els.courtCount.textContent = String(game.deckCount);
  els.treasuryCount.textContent = String(game.treasury);
  els.treasuryStack.replaceChildren(...coinStack(game.treasury, { max: 9, className: "coin-stack treasury-stack" }).childNodes);

  const rivals = game.players.filter((p) => p.id !== game.youId);
  els.opponents.replaceChildren(...rivals.map((p) => renderRival(game, p)));
  els.opponents.dataset.count = String(rivals.length);
  renderYou(game, you);
  renderHand(game, you);
  renderTrays(game);
  renderExchange(game);

  els.feed.replaceChildren(
    ...game.events.map((event) => {
      const li = document.createElement("li");
      li.textContent = ledgerText(event.text);
      return li;
    }),
  );
  els.feed.scrollTop = els.feed.scrollHeight;
  els.chronicle.hidden = !chronicleOpen;
  els.rematch.hidden = game.phase.type !== "GameOver";
  els.status.textContent = "Connected";
  requestAnimationFrame(drawTargetingArrow);
}

function renderRival(game, player) {
  const seat = document.createElement("article");
  seat.className = "rival";
  seat.dataset.playerId = player.id;
  if (!player.alive) seat.classList.add("dead");
  if (isActive(game, player.id)) seat.classList.add("active");
  const targetChoice = targetingChoice(game, player.id);
  if (targeting && targetChoice) {
    seat.classList.add("targetable");
    seat.tabIndex = 0;
    seat.setAttribute("role", "button");
    seat.setAttribute("aria-label", `Target ${player.name}`);
  }
  if (hoverTargetId === player.id) seat.classList.add("aimed");

  const name = document.createElement("p");
  name.className = "rival-name";
  name.textContent = player.name;
  if (!player.alive) {
    const out = document.createElement("span");
    out.textContent = "Out";
    name.append(out);
  }
  seat.append(name);

  const row = document.createElement("div");
  row.className = "rival-row";
  const cards = document.createElement("div");
  cards.className = "rival-cards";
  for (let i = 0; i < player.faceDownCount; i += 1) {
    cards.append(cardImage(null, "mini-card"));
  }
  row.append(cards, coinStack(player.coins));
  seat.append(row);

  const coins = document.createElement("p");
  coins.className = "coin-count";
  coins.textContent = String(player.coins);
  seat.append(coins);

  if (player.revealed.length) {
    const revealed = document.createElement("div");
    revealed.className = "revealed-row";
    player.revealed.forEach((character) => {
      const card = cardImage(character, "mini-card revealed");
      card.title = character;
      revealed.append(card);
    });
    seat.append(revealed);
  }

  if (targeting && targetChoice) {
    const aim = () => {
      hoverTargetId = player.id;
      seat.classList.add("aimed");
      drawTargetingArrow();
    };
    seat.addEventListener("pointerenter", aim);
    seat.addEventListener("focus", aim);
    seat.addEventListener("click", () => sendChoice(targetChoice));
    seat.addEventListener("keydown", (event) => {
      if (event.key === "Enter" || event.key === " ") {
        event.preventDefault();
        sendChoice(targetChoice);
      }
    });
  }
  return seat;
}

function renderYou(game, you) {
  els.youSeat.replaceChildren();
  if (!you) return;
  const name = document.createElement("p");
  name.className = "you-name";
  name.textContent = `${you.name} · You`;
  els.youSeat.append(name, coinStack(you.coins));
  const count = document.createElement("p");
  count.className = "coin-count";
  count.textContent = String(you.coins);
  els.youSeat.append(count);
  if (you.revealed.length && you.influence?.length) {
    const revealed = document.createElement("div");
    revealed.className = "revealed-row";
    you.revealed.forEach((character) => {
      revealed.append(cardImage(character, "mini-card revealed"));
    });
    els.youSeat.append(revealed);
  }
}

function renderHand(game, you) {
  els.hand.replaceChildren();
  const influence = you?.influence || [];
  if (!influence.length) {
    if (you?.revealed?.length) {
      you.revealed.forEach((character, index) => {
        const card = document.createElement("div");
        card.className = "play-card spent";
        card.append(cardImage(character, "play-card-art"));
        const mid = (you.revealed.length - 1) / 2;
        const offset = index - mid;
        card.style.setProperty("--fan", `${offset * 10}deg`);
        card.style.setProperty("--shift", `${offset * 0.4}rem`);
        card.style.setProperty("--lift", `${Math.abs(offset) * 0.6}rem`);
        els.hand.append(card);
      });
      return;
    }
    const empty = document.createElement("p");
    empty.className = "hand-empty";
    empty.textContent = you?.alive ? "No influence" : "Spectating";
    els.hand.append(empty);
    return;
  }
  const losing =
    game.phase.type === "AwaitingInfluenceLoss" && game.phase.playerId === game.youId;
  const total = influence.length;
  influence.forEach((character, index) => {
    const card = document.createElement("button");
    card.type = "button";
    card.className = "play-card";
    card.append(cardImage(character, "play-card-art"));
    const mid = (total - 1) / 2;
    const offset = index - mid;
    const spread = total === 1 ? 0 : total === 2 ? 13 : 9;
    card.style.setProperty("--fan", `${offset * spread}deg`);
    card.style.setProperty("--shift", `${offset * 0.55}rem`);
    card.style.setProperty("--lift", `${Math.abs(offset) * 0.85}rem`);
    card.title = character;
    if (losing) {
      const choice = game.legal.find(
        (item) => item.type === "LoseInfluence" && item.cardIndex === index,
      );
      if (choice) {
        card.classList.add("selectable");
        card.addEventListener("click", () => sendChoice(choice));
      }
    } else {
      card.tabIndex = -1;
      card.setAttribute("aria-disabled", "true");
    }
    els.hand.append(card);
  });
}

function isActive(game, playerId) {
  const phase = game.phase;
  if (phase.type === "AwaitingAction") return phase.playerId === playerId;
  if (phase.type === "AwaitingInfluenceLoss") return phase.playerId === playerId;
  if (phase.type === "AwaitingExchangeSelection") return phase.playerId === playerId;
  if (phase.type === "AwaitingBlockResponse") return phase.blockerId === playerId;
  if (phase.type === "AwaitingActionResponse") return phase.actorId === playerId;
  return false;
}

function targetingChoice(game, playerId) {
  if (!targeting) return null;
  return (
    game.legal.find(
      (choice) =>
        choice.type === "DeclareAction" &&
        choice.action.type === targeting &&
        choice.action.targetId === playerId,
    ) || null
  );
}

function stampButton(label, cost, onClick, extraClass) {
  const button = document.createElement("button");
  button.type = "button";
  button.className = extraClass ? `stamp ${extraClass}` : "stamp";
  const name = document.createElement("span");
  name.className = "stamp-name";
  name.textContent = label;
  button.append(name);
  if (cost) {
    const meta = document.createElement("span");
    meta.className = "stamp-cost";
    meta.textContent = cost;
    button.append(meta);
  }
  button.addEventListener("click", onClick);
  return button;
}

function renderTrays(game) {
  els.actionTray.replaceChildren();
  els.responseTray.replaceChildren();
  els.actionPrompt.textContent = "";

  if (game.phase.type === "AwaitingExchangeSelection" && game.phase.playerId === game.youId) {
    return;
  }

  if (targeting) {
    els.actionTray.append(
      stampButton(`Cancel ${actionName(targeting)}`, "Esc", () => {
        targeting = null;
        hoverTargetId = null;
        renderGame();
      }, "stamp-quiet"),
    );
    els.actionPrompt.textContent = "Choose a rival on the far side of the table.";
    return;
  }

  const actions = game.legal.filter((choice) => choice.type === "DeclareAction");
  if (actions.length) {
    const seen = new Set();
    actions.forEach((choice) => {
      const type = choice.action.type;
      if (TARGETED.has(type)) {
        if (seen.has(type)) return;
        seen.add(type);
        els.actionTray.append(
          stampButton(actionName(type), ACTION_COST[type], () => {
            targeting = type;
            hoverTargetId = null;
            renderGame();
          }, type === "Coup" ? "stamp-coup" : ""),
        );
        return;
      }
      els.actionTray.append(
        stampButton(actionName(type), ACTION_COST[type], () => sendChoice(choice)),
      );
    });
    return;
  }

  const responses = game.legal.filter((choice) => choice.type !== "LoseInfluence");
  responses.forEach((choice) => {
    const extra =
      choice.type === "Challenge"
        ? "stamp-challenge"
        : choice.type === "Pass"
          ? "stamp-quiet"
          : choice.type === "Block"
            ? "stamp-block"
            : "";
    els.responseTray.append(stampButton(choice.label, "", () => sendChoice(choice), extra));
  });

  if (game.legal.some((choice) => choice.type === "LoseInfluence")) {
    els.actionPrompt.textContent = "Tap a card in your hand to lose it.";
    return;
  }

  if (game.legal.length === 0 && game.phase.type !== "GameOver") {
    els.actionPrompt.textContent = "Waiting for the table.";
  }
}

function renderExchange(game) {
  els.exchange.hidden = true;
  if (
    game.phase.type !== "AwaitingExchangeSelection" ||
    game.phase.playerId !== game.youId ||
    !game.phase.pool
  ) {
    exchangeKeep = new Set();
    return;
  }
  els.exchange.hidden = false;
  const keepCount = game.phase.keepCount ?? 0;
  els.exchangeTally.textContent = `Keep 0 of ${keepCount}`;
  els.exchangeConfirm.disabled = true;
  els.exchangePool.replaceChildren(
    ...game.phase.pool.map((character, index) => {
      const button = document.createElement("button");
      button.type = "button";
      button.className = "exchange-card";
      button.append(cardImage(character, "play-card-art"));
      const caption = document.createElement("span");
      caption.textContent = character;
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
}

function syncExchangeButtons(keepCount) {
  [...els.exchangePool.children].forEach((button, index) => {
    button.setAttribute("aria-pressed", exchangeKeep.has(index) ? "true" : "false");
  });
  els.exchangeTally.textContent = `Keep ${exchangeKeep.size} of ${keepCount}`;
  els.exchangeConfirm.disabled = exchangeKeep.size !== keepCount;
}

function sendChoice(choice) {
  targeting = null;
  hoverTargetId = null;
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

function drawTargetingArrow() {
  const path = els.targetingPath;
  const svg = els.targetingSvg;
  svg.classList.remove("steal", "assassinate", "coup");
  if (!targeting || !hoverTargetId) {
    path.setAttribute("d", "");
    return;
  }
  svg.classList.add(targeting.toLowerCase());
  const fromEl = els.hand;
  const toEl = els.opponents.querySelector(`[data-player-id="${hoverTargetId}"]`);
  if (!fromEl || !toEl) {
    path.setAttribute("d", "");
    return;
  }
  const board = els.board.getBoundingClientRect();
  const fromBox = fromEl.getBoundingClientRect();
  const toBox = toEl.getBoundingClientRect();
  const from = {
    x: fromBox.left + fromBox.width / 2 - board.left,
    y: fromBox.top - board.top + 8,
  };
  const to = {
    x: toBox.left + toBox.width / 2 - board.left,
    y: toBox.bottom - board.top - 6,
  };
  const dx = to.x - from.x;
  const dy = to.y - from.y;
  const len = Math.hypot(dx, dy) || 1;
  let nx = -dy / len;
  let ny = dx / len;
  if (ny > 0) {
    nx = -nx;
    ny = -ny;
  }
  const bow = Math.min(160, Math.max(78, len * 0.28));
  const midX = (from.x + to.x) / 2 + nx * bow;
  const midY = (from.y + to.y) / 2 + ny * bow;
  path.setAttribute("d", `M ${from.x} ${from.y} Q ${midX} ${midY} ${to.x} ${to.y}`);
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
document.getElementById("chronicle-toggle").addEventListener("click", () => {
  chronicleOpen = !chronicleOpen;
  els.chronicle.hidden = !chronicleOpen;
});
document.getElementById("chronicle-close").addEventListener("click", () => {
  chronicleOpen = false;
  els.chronicle.hidden = true;
});
els.rematch.addEventListener("click", () => send({ type: "rematch" }));
els.exchangeConfirm.addEventListener("click", confirmExchange);
window.addEventListener("resize", drawTargetingArrow);

document.addEventListener("keydown", (event) => {
  if (event.target instanceof HTMLInputElement) return;
  if (event.key === "Escape" && targeting) {
    targeting = null;
    hoverTargetId = null;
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
      const button = els.exchangePool.children[Number(key) - 1];
      if (button) button.click();
      return;
    }
    if (targeting) {
      const rivals = [...els.opponents.querySelectorAll(".rival.targetable")];
      const seat = rivals[Number(key) - 1];
      if (seat) seat.click();
      return;
    }
    const stamps = [
      ...els.actionTray.querySelectorAll("button"),
      ...els.responseTray.querySelectorAll("button"),
    ];
    const stamp = stamps[Number(key) - 1];
    if (stamp) stamp.click();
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
