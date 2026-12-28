const STORAGE_KEY = "coup.session";
const TARGETED = new Set(["Coup", "Assassinate", "Steal"]);

const CRESTS = {
  Duke: `
    <svg viewBox="0 0 80 80" aria-hidden="true">
      <polygon points="40,5 75,40 40,75 5,40" fill="#120e0c" stroke="#b8923a" stroke-width="2"/>
      <polygon points="40,16 64,40 40,64 16,40" fill="none" stroke="#8a6a28" stroke-width="1.3"/>
      <rect x="26" y="28" width="28" height="4.5" fill="#d4b46a"/>
      <rect x="22" y="36.5" width="36" height="4.5" fill="#b8923a"/>
      <rect x="18" y="45" width="44" height="4.5" fill="#8a6a28"/>
      <polygon points="40,10 47,21 33,21" fill="#9b1c1c"/>
      <rect x="37" y="54" width="6" height="8" fill="#d4b46a"/>
    </svg>`,
  Assassin: `
    <svg viewBox="0 0 80 80" aria-hidden="true">
      <polygon points="40,6 72,70 8,70" fill="#120e0c" stroke="#9b1c1c" stroke-width="2"/>
      <polygon points="40,20 60,62 20,62" fill="none" stroke="#b8923a" stroke-width="1.3"/>
      <rect x="37.5" y="16" width="5" height="38" fill="#d4b46a"/>
      <polygon points="40,10 46,20 34,20" fill="#c4332a"/>
      <rect x="28" y="54" width="24" height="4" fill="#6e5a2c"/>
      <path d="M24 40 H34 M46 40 H56" stroke="#9b1c1c" stroke-width="1.4"/>
    </svg>`,
  Captain: `
    <svg viewBox="0 0 80 80" aria-hidden="true">
      <rect x="10" y="10" width="60" height="60" fill="#120e0c" stroke="#b8923a" stroke-width="2"/>
      <path d="M18 52 L40 18 L62 52" fill="none" stroke="#d4b46a" stroke-width="2.1"/>
      <path d="M26 52 H54" stroke="#9b1c1c" stroke-width="2.2"/>
      <circle cx="40" cy="40" r="6" fill="none" stroke="#b8923a" stroke-width="1.6"/>
      <path d="M40 14 v8 M40 58 v8 M14 40 h8 M58 40 h8" stroke="#6e5a2c" stroke-width="1.5"/>
    </svg>`,
  Ambassador: `
    <svg viewBox="0 0 80 80" aria-hidden="true">
      <rect x="8" y="20" width="38" height="38" fill="#120e0c" stroke="#b8923a" stroke-width="2"/>
      <rect x="34" y="20" width="38" height="38" fill="none" stroke="#9b1c1c" stroke-width="2"/>
      <rect x="27" y="31" width="26" height="16" fill="#1a1410" stroke="#d4b46a" stroke-width="1.3"/>
      <path d="M16 14 H64 M16 66 H64" stroke="#6e5a2c" stroke-width="1.5"/>
      <circle cx="40" cy="39" r="3" fill="#9b1c1c"/>
    </svg>`,
  Contessa: `
    <svg viewBox="0 0 80 80" aria-hidden="true">
      <path d="M40 6 L70 20 V46 C70 62 40 74 40 74 C40 74 10 62 10 46 V20 Z" fill="#120e0c" stroke="#b8923a" stroke-width="2"/>
      <path d="M40 16 L60 27 V44 C60 55 40 64 40 64 C40 64 20 55 20 44 V27 Z" fill="none" stroke="#9b1c1c" stroke-width="1.4"/>
      <rect x="36.5" y="26" width="7" height="26" fill="#d4b46a"/>
      <rect x="28" y="37" width="24" height="5" fill="#8a6a28"/>
    </svg>`,
};

const CARD_RULES = {
  Duke: "Tax +3. Blocks Foreign Aid.",
  Assassin: "Pay 3. Force a loss of influence.",
  Captain: "Steal 2. Blocks Steal.",
  Ambassador: "Exchange with the Court. Blocks Steal.",
  Contessa: "Blocks assassination.",
};

const ACTION_META = {
  Income: { title: "Income", note: "+1 coin" },
  ForeignAid: { title: "Foreign Aid", note: "+2 coins" },
  Coup: { title: "Coup", note: "7 coins · pick a seat" },
  Tax: { title: "Tax", note: "Claim Duke · +3" },
  Assassinate: { title: "Assassinate", note: "3 coins · claim Assassin" },
  Steal: { title: "Steal", note: "Claim Captain" },
  Exchange: { title: "Exchange", note: "Claim Ambassador" },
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
  exchangeConfirm: document.getElementById("exchange-confirm"),
  feed: document.getElementById("feed"),
  rematch: document.getElementById("rematch"),
  leave: document.getElementById("leave"),
  hand: document.getElementById("hand"),
  chainRail: document.getElementById("chain-rail"),
  chainLinks: document.getElementById("chain-links"),
  chainCaption: document.getElementById("chain-caption"),
  arcs: document.getElementById("target-arcs"),
  arena: document.getElementById("arena"),
  courtCount: document.getElementById("court-count"),
  treasuryCount: document.getElementById("treasury-count"),
  homeCrests: document.getElementById("home-crests"),
  lobbyCrests: document.getElementById("lobby-crests"),
  selfName: document.getElementById("self-name"),
  selfCoins: document.getElementById("self-coins"),
  selfRevealed: document.getElementById("self-revealed"),
};

let ws;
let session = loadSession();
let latestLobby = null;
let latestGame = null;
let exchangeKeep = new Set();
let targeting = null;
let hoverTargetId = null;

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
    targeting = null;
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
    if (targeting && !stillLegalTargeting(message.game, targeting)) {
      targeting = null;
    }
    render();
  }
}

function stillLegalTargeting(game, current) {
  return game.legal.some(
    (choice) =>
      choice.type === "DeclareAction" &&
      choice.action.type === current.actionType,
  );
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

function crestMarkup(character) {
  return CRESTS[character] || CRESTS.Duke;
}

function coinIcon() {
  return `<svg class="coin-icon" viewBox="0 0 16 16" width="14" height="14" aria-hidden="true">
    <polygon points="8,1 15,8 8,15 1,8" fill="#1a100c" stroke="#b8923a" stroke-width="1.2"/>
    <polygon points="8,4 12,8 8,12 4,8" fill="#9b1c1c"/>
  </svg>`;
}

function makeFaceCard(character, options = {}) {
  const card = document.createElement(options.mini ? "div" : "article");
  card.className = options.mini ? "reveal-card" : "hand-card";
  card.dataset.character = character;
  if (options.mini) {
    card.innerHTML = `${crestMarkup(character)}<div>${character}</div>`;
    return card;
  }
  card.innerHTML = `
    <p class="card-kicker">Influence</p>
    <h3 class="card-name">${character}</h3>
    <div class="card-crest">${crestMarkup(character)}</div>
    <p class="card-rule">${CARD_RULES[character] || ""}</p>
  `;
  return card;
}

function makeBackCard() {
  const card = document.createElement("div");
  card.className = "mini-card";
  card.setAttribute("aria-label", "Face-down influence");
  card.innerHTML = `<svg viewBox="0 0 40 58" aria-hidden="true">
    <rect x="1" y="1" width="38" height="56" fill="#140c0b" stroke="#b8923a" stroke-width="1.2"/>
    <rect x="4" y="4" width="32" height="50" fill="none" stroke="#6e5a2c" stroke-width="0.7"/>
    <polygon points="20,10 32,29 20,48 8,29" fill="none" stroke="#9b1c1c" stroke-width="1.1"/>
    <polygon points="20,16 27,29 20,42 13,29" fill="none" stroke="#d4b46a" stroke-width="0.9"/>
    <rect x="17.2" y="26.2" width="5.6" height="5.6" transform="rotate(45 20 29)" fill="#9b1c1c"/>
  </svg>`;
  return card;
}

function chainFromGame(game) {
  const phase = game.phase;
  const links = [];
  if (phase.type === "AwaitingActionResponse") {
    links.push({
      n: 1,
      actor: playerName(phase.actorId),
      text: describeAction(phase.action),
    });
  } else if (phase.type === "AwaitingBlockResponse") {
    links.push({
      n: 1,
      actor: playerName(phase.actorId),
      text: describeAction(phase.action),
    });
    links.push({
      n: 2,
      actor: playerName(phase.blockerId),
      text: `Block with ${phase.claim}`,
    });
  }
  return links;
}

function pendingTarget(game) {
  const phase = game.phase;
  if (
    (phase.type === "AwaitingActionResponse" ||
      phase.type === "AwaitingBlockResponse") &&
    phase.action?.targetId
  ) {
    return {
      actorId: phase.actorId,
      targetId: phase.action.targetId,
      actionType: phase.action.type,
    };
  }
  return null;
}

function render() {
  const inRoom = Boolean(latestLobby);
  const inGame = Boolean(latestGame);
  els.home.hidden = inRoom;
  els.lobby.hidden = !inRoom || inGame;
  els.game.hidden = !inGame;
  els.leave.hidden = !inGame;
  document.body.classList.toggle("in-game", inGame);

  if (!inRoom) {
    els.status.textContent =
      ws?.readyState === WebSocket.OPEN ? "Connected" : els.status.textContent;
    clearArcs();
    return;
  }

  if (!inGame) {
    renderLobby();
    clearArcs();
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
    ...lobby.seats.map((seat, index) => {
      const li = document.createElement("li");
      const name = document.createElement("span");
      name.className = "seat-name";
      name.textContent = `${index + 1}. ${seat.name}`;
      const tags = document.createElement("span");
      tags.className = "seat-tags";
      const bits = [];
      if (seat.host) bits.push("host");
      if (seat.bot) bits.push("bot");
      if (!seat.connected && !seat.bot) bits.push("disconnected");
      if (seat.id === lobby.youId) bits.push("you");
      tags.textContent = bits.join(" · ");
      li.append(name, tags);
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
  els.phaseHeader.textContent = targeting
    ? `Targeting ${targeting.actionType}`
    : phaseText(game);
  els.meta.textContent = `Turn ${game.turn} · Court ${game.deckCount} · Treasury ${game.treasury}${
    game.seed != null ? ` · Replay seed ${game.seed}` : ""
  }${game.twoPlayerStartingCoinRule ? " · 2-player starting-coin rule" : ""}`;
  els.courtCount.textContent = String(game.deckCount);
  els.treasuryCount.textContent = String(game.treasury);

  renderSeats(game);
  renderSelf(game, you);
  renderHand(game, you);
  renderChoices(game);
  renderChain(game);
  renderFeed(game);
  els.rematch.hidden = game.phase.type !== "GameOver";
  els.status.textContent = "Connected";
  requestAnimationFrame(() => drawArcs(game));
}

function renderSeats(game) {
  const pending = pendingTarget(game);
  els.players.replaceChildren(
    ...game.players.map((p) => {
      const seat = document.createElement("article");
      seat.className = "seat";
      seat.dataset.playerId = p.id;
      seat.id = `seat-${p.id}`;
      if (p.id === game.youId) seat.classList.add("is-you");
      if (!p.alive) seat.classList.add("is-dead");
      const acting =
        (game.phase.type === "AwaitingAction" && game.phase.playerId === p.id) ||
        (game.phase.actorId && game.phase.actorId === p.id);
      if (acting) seat.classList.add("is-turn");
      const canTarget =
        targeting &&
        game.legal.some(
          (choice) =>
            choice.type === "DeclareAction" &&
            choice.action.type === targeting.actionType &&
            choice.action.targetId === p.id,
        );
      if (canTarget) seat.classList.add("is-targetable");
      if (
        hoverTargetId === p.id ||
        pending?.targetId === p.id ||
        targeting?.targetId === p.id
      ) {
        seat.classList.add("is-targeted");
      }

      const head = document.createElement("div");
      head.className = "seat-head";
      const name = document.createElement("strong");
      name.textContent = p.name;
      const coins = document.createElement("span");
      coins.className = "coin-row";
      coins.innerHTML = `${coinIcon()} ${p.coins}`;
      head.append(name, coins);

      const mini = document.createElement("div");
      mini.className = "mini-hand";
      for (let i = 0; i < p.faceDownCount; i += 1) mini.append(makeBackCard());

      const revealed = document.createElement("div");
      revealed.className = "revealed-row";
      p.revealed.forEach((character) =>
        revealed.append(makeFaceCard(character, { mini: true })),
      );

      const cards = document.createElement("div");
      cards.className = "seat-cards";
      cards.append(mini, revealed);

      const status = document.createElement("p");
      status.className = "seat-status";
      status.textContent = p.alive ? "" : "Eliminated";
      seat.append(head, cards, status);
      if (canTarget) {
        seat.addEventListener("click", () => confirmTarget(p.id));
        seat.addEventListener("mouseenter", () => {
          hoverTargetId = p.id;
          drawArcs(game);
        });
        seat.addEventListener("mouseleave", () => {
          hoverTargetId = null;
          drawArcs(game);
        });
      }
      return seat;
    }),
  );
}

function renderSelf(game, you) {
  els.selfName.textContent = you ? you.name : "Spectator";
  els.selfCoins.innerHTML = you
    ? `${coinIcon()} ${you.coins} coins · face-down ${you.faceDownCount}`
    : "Watching the Court";
  els.selfRevealed.replaceChildren(
    ...(you?.revealed || []).map((character) =>
      makeFaceCard(character, { mini: true }),
    ),
  );
}

function renderHand(game, you) {
  const pickingLoss =
    game.phase.type === "AwaitingInfluenceLoss" &&
    game.phase.playerId === game.youId;
  const exchanging =
    game.phase.type === "AwaitingExchangeSelection" &&
    game.phase.playerId === game.youId;
  els.hand.classList.toggle("is-picking", pickingLoss || exchanging);
  els.hand.replaceChildren();

  if (exchanging && game.phase.pool) {
    els.yourCards.textContent = game.phase.pool.join(", ");
    return;
  }

  const cards = you?.influence || [];
  els.yourCards.textContent = cards.length
    ? cards.join(", ")
    : you?.alive
      ? "(none)"
      : "You are spectating. Hidden cards stay hidden.";

  cards.forEach((character, index) => {
    const card = makeFaceCard(character);
    if (pickingLoss) {
      card.classList.add("is-clickable");
      card.addEventListener("click", () => {
        const choice = game.legal.find(
          (item) => item.type === "LoseInfluence" && item.cardIndex === index,
        );
        if (choice) sendChoice(choice);
      });
    }
    els.hand.append(card);
  });
}

function groupedActions(game) {
  const groups = new Map();
  game.legal.forEach((choice, index) => {
    if (choice.type !== "DeclareAction") return;
    const type = choice.action.type;
    if (!groups.has(type)) groups.set(type, []);
    groups.get(type).push({ choice, index });
  });
  return groups;
}

function renderChoices(game) {
  els.choices.replaceChildren();
  els.choices.classList.toggle("is-targeting", Boolean(targeting));
  els.exchange.hidden = true;

  if (
    game.phase.type === "AwaitingExchangeSelection" &&
    game.phase.playerId === game.youId &&
    game.phase.pool
  ) {
    els.exchange.hidden = false;
    renderExchangeHand();
    return;
  }

  if (targeting) {
    const hint = document.createElement("p");
    hint.className = "targeting-hint";
    hint.textContent = `Targeting ${targeting.actionType}. Choose a seat, or cancel.`;
    const cancel = document.createElement("button");
    cancel.type = "button";
    cancel.textContent = "Cancel targeting";
    cancel.addEventListener("click", () => {
      targeting = null;
      hoverTargetId = null;
      renderGame();
    });
    els.choices.append(hint, cancel);
    return;
  }

  const groups = groupedActions(game);
  if (groups.size) {
    for (const [type, entries] of groups) {
      const meta = ACTION_META[type] || { title: type, note: "" };
      const button = document.createElement("button");
      button.type = "button";
      button.className = "action-plate";
      button.dataset.action = type;
      button.innerHTML = `${meta.title}<small>${meta.note}</small>`;
      button.addEventListener("click", () => {
        if (TARGETED.has(type)) {
          targeting = { actionType: type };
          renderGame();
          return;
        }
        sendChoice(entries[0].choice);
      });
      els.choices.append(button);
    }
  }

  game.legal.forEach((choice, index) => {
    if (choice.type === "DeclareAction") return;
    const button = document.createElement("button");
    button.type = "button";
    button.textContent = `${index + 1}. ${choice.label}`;
    button.addEventListener("click", () => sendChoice(choice));
    els.choices.append(button);
  });

  if (game.legal.length === 0 && game.phase.type !== "GameOver") {
    const wait = document.createElement("p");
    wait.className = "help";
    wait.textContent = "Waiting for other players.";
    els.choices.append(wait);
  }
}

function renderExchangeHand() {
  if (!latestGame?.phase?.pool) return;
  els.hand.replaceChildren(
    ...latestGame.phase.pool.map((character, index) => {
      const card = makeFaceCard(character);
      card.classList.add("is-clickable");
      if (exchangeKeep.has(index)) card.classList.add("is-kept");
      card.addEventListener("click", () => {
        if (exchangeKeep.has(index)) exchangeKeep.delete(index);
        else if (exchangeKeep.size < (latestGame.phase.keepCount ?? 0)) {
          exchangeKeep.add(index);
        }
        renderChoices(latestGame);
      });
      return card;
    }),
  );
}

function renderChain(game) {
  const links = chainFromGame(game);
  els.chainRail.hidden = links.length === 0;
  els.chainLinks.replaceChildren();
  links.forEach((link, index) => {
    const item = document.createElement("li");
    if (index > 0) {
      const bar = document.createElement("div");
      bar.className = "chain-link-bar";
      item.append(bar);
    }
    if (index === links.length - 1) item.classList.add("is-current");
    const badge = document.createElement("div");
    badge.className = "chain-badge";
    badge.textContent = String(link.n);
    const copy = document.createElement("div");
    copy.className = "chain-copy";
    const title = document.createElement("strong");
    title.textContent = `Chain ${link.n}`;
    const detail = document.createElement("span");
    detail.textContent = `${link.actor}: ${link.text}`;
    copy.append(title, detail);
    item.append(badge, copy);
    els.chainLinks.append(item);
  });
  if (links.length >= 2) {
    els.chainCaption.textContent = links.map((link) => `Chain ${link.n}`).join(" -> ");
  } else if (links.length === 1) {
    els.chainCaption.textContent = "Chain 1";
  } else {
    els.chainCaption.textContent = "";
  }
}

function renderFeed(game) {
  els.feed.replaceChildren(
    ...game.events.map((event) => {
      const li = document.createElement("li");
      li.textContent = event.text;
      return li;
    }),
  );
  els.feed.scrollTop = els.feed.scrollHeight;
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

function confirmTarget(targetId) {
  if (!latestGame || !targeting) return;
  const choice = latestGame.legal.find(
    (item) =>
      item.type === "DeclareAction" &&
      item.action.type === targeting.actionType &&
      item.action.targetId === targetId,
  );
  if (choice) sendChoice(choice);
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
  exchangeKeep = new Set();
}

function clearArcs() {
  els.arcs.replaceChildren();
}

function seatPoint(playerId, arenaBox) {
  const isSelf = playerId === latestGame?.youId;
  const node = isSelf ? els.hand : document.getElementById(`seat-${playerId}`);
  if (!node) return null;
  const box = node.getBoundingClientRect();
  if (box.width === 0 && box.height === 0) {
    const hand = els.hand.getBoundingClientRect();
    return {
      x: hand.left + hand.width / 2 - arenaBox.left,
      y: hand.top + 8 - arenaBox.top,
    };
  }
  if (isSelf) {
    const near = document.querySelector(".near-field")?.getBoundingClientRect();
    return {
      x: box.left + box.width / 2 - arenaBox.left,
      y: (near ? near.top : box.top) - arenaBox.top,
    };
  }
  return {
    x: box.left + box.width / 2 - arenaBox.left,
    y: box.bottom - 1 - arenaBox.top,
  };
}

function arcPath(from, to) {
  const dx = to.x - from.x;
  const midX = (from.x + to.x) / 2 + Math.sign(dx || 1) * Math.min(72, Math.abs(dx) * 0.18);
  const sameBand = Math.abs(from.y - to.y) < 90;
  const midY = sameBand
    ? Math.max(from.y, to.y) + 54
    : Math.min(from.y, to.y) - Math.max(56, Math.abs(dx) * 0.16);
  return `M ${from.x} ${from.y} Q ${midX} ${midY} ${to.x} ${to.y}`;
}

function strokeFor(actionType) {
  if (actionType === "Coup") return "#c4332a";
  if (actionType === "Assassinate") return "#9b1c1c";
  return "#d4b46a";
}

function drawArcs(game) {
  const svg = els.arcs;
  const arenaBox = els.arena.getBoundingClientRect();
  svg.setAttribute("viewBox", `0 0 ${arenaBox.width} ${arenaBox.height}`);
  svg.replaceChildren();

  const preview = targeting
    ? {
        actorId: game.youId,
        actionType: targeting.actionType,
        targets: game.legal
          .filter(
            (choice) =>
              choice.type === "DeclareAction" &&
              choice.action.type === targeting.actionType &&
              choice.action.targetId,
          )
          .map((choice) => choice.action.targetId),
      }
    : null;
  const locked = pendingTarget(game);
  const jobs = [];
  if (preview) {
    preview.targets.forEach((targetId) => {
      jobs.push({
        actorId: preview.actorId,
        targetId,
        actionType: preview.actionType,
        live: hoverTargetId === targetId,
      });
    });
  } else if (locked) {
    jobs.push({ ...locked, live: true });
  }

  jobs.forEach((job, index) => {
    const from = seatPoint(job.actorId, arenaBox);
    const to = seatPoint(job.targetId, arenaBox);
    if (!from || !to) return;
    const path = document.createElementNS("http://www.w3.org/2000/svg", "path");
    path.setAttribute("d", arcPath(from, to));
    path.setAttribute("fill", "none");
    path.setAttribute("stroke", strokeFor(job.actionType));
    path.setAttribute("stroke-width", job.live ? "4.4" : "3.1");
    path.setAttribute("stroke-linecap", "butt");
    path.setAttribute("stroke-dasharray", "12 7");
    path.style.animation = `arc-run 0.9s linear infinite`;
    path.style.animationDelay = `${index * 0.08}s`;
    svg.append(path);

    const head = document.createElementNS("http://www.w3.org/2000/svg", "polygon");
    const angle = Math.atan2(to.y - from.y, to.x - from.x);
    const size = 13;
    const p1 = `${to.x},${to.y}`;
    const p2 = `${to.x - size * Math.cos(angle - 0.4)},${to.y - size * Math.sin(angle - 0.4)}`;
    const p3 = `${to.x - size * Math.cos(angle + 0.4)},${to.y - size * Math.sin(angle + 0.4)}`;
    head.setAttribute("points", `${p1} ${p2} ${p3}`);
    head.setAttribute("fill", strokeFor(job.actionType));
    svg.append(head);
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
els.exchangeConfirm.addEventListener("click", confirmExchange);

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

window.addEventListener("resize", () => {
  if (!latestGame) return;
  requestAnimationFrame(() => drawArcs(latestGame));
});

const crestRowMarkup = ["Duke", "Assassin", "Captain", "Ambassador", "Contessa"]
  .map((character) => `<figure>${crestMarkup(character)}<figcaption>${character}</figcaption></figure>`)
  .join("");
if (els.homeCrests) els.homeCrests.innerHTML = crestRowMarkup;
if (els.lobbyCrests) els.lobbyCrests.innerHTML = crestRowMarkup;

const params = new URLSearchParams(location.search);
if (params.get("room")) {
  els.room.value = params.get("room").toUpperCase();
}
if (session?.name) {
  els.name.value = session.name;
}

connect();
render();
