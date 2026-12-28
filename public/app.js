const STORAGE_KEY = "coup.session";

const ROLE_MARKS = {
  Duke: "D",
  Assassin: "As",
  Captain: "Cp",
  Ambassador: "Am",
  Contessa: "Ct",
};

const ROLE_ICONS = {
  Duke: `<svg class="role-icon" viewBox="0 0 64 64" aria-hidden="true"><path fill="#5b3488" d="M11 43 15 21l8 12 9-20 9 20 8-12 4 22z"/><rect x="10" y="42" width="44" height="9" rx="1.5" fill="#6b3fa0"/><circle cx="15" cy="21" r="2.6" fill="#f0d9a0"/><circle cx="32" cy="13" r="2.8" fill="#f0d9a0"/><circle cx="49" cy="21" r="2.6" fill="#f0d9a0"/></svg>`,
  Assassin: `<svg class="role-icon" viewBox="0 0 64 64" aria-hidden="true"><path fill="#8e1b2c" d="M32 5 39 35l-7 5-7-5z"/><path d="M32 11v22" stroke="#f0d9a0" stroke-width="1.6"/><path d="M18 40h28" stroke="#6b1422" stroke-width="3.4" stroke-linecap="round"/><rect x="28" y="41" width="8" height="13" rx="1.4" fill="#8e1b2c"/><circle cx="32" cy="56" r="3.2" fill="#8e1b2c"/></svg>`,
  Captain: `<svg class="role-icon" viewBox="0 0 64 64" aria-hidden="true"><circle cx="32" cy="12" r="4.4" fill="none" stroke="#1f4e79" stroke-width="2.6"/><path d="M32 16.5v28" stroke="#1f4e79" stroke-width="3.1" stroke-linecap="round"/><path d="M18 24h28" stroke="#1f4e79" stroke-width="3.1" stroke-linecap="round"/><path d="M32 45c-10 0-17-6.4-17-13.2" fill="none" stroke="#1f4e79" stroke-width="3.1" stroke-linecap="round"/><path d="M32 45c10 0 17-6.4 17-13.2" fill="none" stroke="#1f4e79" stroke-width="3.1" stroke-linecap="round"/><path fill="#1f4e79" d="M14 32 9 28l8-1zM50 32l5-4-8-1z"/></svg>`,
  Ambassador: `<svg class="role-icon" viewBox="0 0 64 64" aria-hidden="true"><rect x="16" y="12" width="32" height="40" rx="2" fill="#1f6b4a"/><path fill="#f4ead7" d="M22 22h20v2H22zm0 8h20v2H22zm0 8h14v2H22z"/><circle cx="44" cy="44" r="7" fill="#8b2433"/><path d="M44 40v8M40 44h8" stroke="#f0d9a0" stroke-width="1.6"/></svg>`,
  Contessa: `<svg class="role-icon" viewBox="0 0 64 64" aria-hidden="true"><path fill="#9a3b5c" fill-rule="evenodd" d="M10 28c0-10 8-15 22-15s22 5 22 15c0 12-9 20-22 20S10 40 10 28zm8.4.2c0-3 2.4-4.8 5.4-4.8s5.4 1.8 5.4 4.8-2.4 4.8-5.4 4.8-5.4-1.8-5.4-4.8zm16.2 0c0-3 2.4-4.8 5.4-4.8s5.4 1.8 5.4 4.8-2.4 4.8-5.4 4.8-5.4-1.8-5.4-4.8z"/><path d="M16 24c4-3.6 10-4.2 16-2.2 6-2 12-1.4 16 2.2" fill="none" stroke="#f0d9a0" stroke-width="1.7"/></svg>`,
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
  potKicker: document.getElementById("pot-kicker"),
  potTitle: document.getElementById("pot-title"),
  potChips: document.getElementById("pot-chips"),
  potMeta: document.getElementById("pot-meta"),
};

let ws;
let session = loadSession();
let latestLobby = null;
let latestGame = null;
let exchangeKeep = new Set();
let exchangeRenderKey = null;
let influenceSendLock = false;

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
    influenceSendLock = false;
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

function hashHue(text) {
  let h = 0;
  for (const ch of text) h = (h * 31 + ch.charCodeAt(0)) >>> 0;
  return h % 360;
}

function initials(name) {
  const parts = name.trim().split(/\s+/);
  return ((parts[0]?.[0] || "?") + (parts[1]?.[0] || "")).toUpperCase();
}

function seatPoint(index, total) {
  const angle = Math.PI / 2 + (index * 2 * Math.PI) / total;
  const narrow = window.innerWidth <= 760;
  const short = window.innerHeight <= 520;
  const rx = narrow ? (total >= 5 ? 34 : 32) : total >= 6 ? 42 : 40;
  const ryYou = short ? 38 : narrow ? 42 : 42;
  const ryOther = short ? 36 : total === 2 ? 40 : narrow ? (total >= 5 ? 42 : 38) : total >= 6 ? 42 : 38;
  const ry = index === 0 ? ryYou : ryOther;
  return {
    left: `${50 + rx * Math.cos(angle)}%`,
    top: `${50 + ry * Math.sin(angle)}%`,
  };
}

function orderedAroundYou(items, youId) {
  if (!items.length) return [];
  const start = Math.max(
    0,
    items.findIndex((item) => item.id === youId),
  );
  return items.slice(start).concat(items.slice(0, start));
}

function chipBreakdown(coins, keepEmpty = false) {
  const value = Math.max(0, Math.floor(coins));
  const tens = Math.floor(value / 10);
  const fives = Math.floor((value % 10) / 5);
  const ones = value % 5;
  const stacks = [
    { kind: "c10", value: "10", count: tens },
    { kind: "c5", value: "5", count: fives },
    { kind: "c1", value: "1", count: ones },
  ];
  return keepEmpty ? stacks : stacks.filter((stack) => stack.count > 0);
}

function renderChipStacks(coins, compact, options = {}) {
  const wrap = document.createElement("div");
  wrap.className = compact ? "chips compact" : "chips";
  if (coins >= 10 && !options.treasury) wrap.classList.add("must-coup");
  wrap.setAttribute("aria-label", `${coins} coins`);
  const stacks = chipBreakdown(coins, Boolean(options.treasury));
  const rise = compact ? 5 : 7;
  if (Math.max(0, Math.floor(coins)) === 0) {
    const col = document.createElement("div");
    col.className = "chip-stack";
    const ghost = document.createElement("span");
    ghost.className = "chip ghost";
    ghost.setAttribute("aria-hidden", "true");
    col.append(ghost);
    wrap.append(col);
  } else {
    for (const stack of stacks) {
      const col = document.createElement("div");
      col.className = "chip-stack";
      if (stack.count === 0) {
        const ghost = document.createElement("span");
        ghost.className = "chip ghost";
        ghost.setAttribute("aria-hidden", "true");
        col.append(ghost);
      } else {
        const visible = Math.min(stack.count, compact ? 5 : 7);
        for (let i = 0; i < visible; i++) {
          const chip = document.createElement("span");
          chip.className = `chip ${stack.kind}`;
          chip.style.bottom = `${i * rise}px`;
          chip.setAttribute("aria-hidden", "true");
          if (i === visible - 1) chip.dataset.value = stack.value;
          col.append(chip);
        }
      }
      wrap.append(col);
    }
  }
  const count = document.createElement("span");
  count.className = "coin-count";
  count.textContent = String(coins);
  wrap.append(count);
  if (coins >= 10 && !options.treasury) {
    const badge = document.createElement("span");
    badge.className = "coup-badge";
    badge.textContent = "Coup";
    wrap.append(badge);
  }
  return wrap;
}

function roleMark(character) {
  return ROLE_MARKS[character] || character.slice(0, 2);
}

function activePlayerIds(game) {
  const phase = game.phase;
  switch (phase.type) {
    case "AwaitingAction":
    case "AwaitingInfluenceLoss":
    case "AwaitingExchangeSelection":
      return [phase.playerId];
    case "AwaitingActionResponse":
    case "AwaitingBlockResponse":
      return [...phase.waitingOn];
    case "GameOver":
      return [phase.winnerId];
    default:
      return [];
  }
}

function roleCard(character, options = {}) {
  const card = document.createElement(options.button ? "button" : "div");
  if (options.button) card.type = "button";
  card.className = `play-card role-${character}${options.selectable ? " selectable" : ""}`;
  card.style.setProperty("--fan", `${options.fan ?? 0}deg`);
  card.innerHTML = `
    <span class="corner">${roleMark(character)}</span>
    ${ROLE_ICONS[character] || ""}
    <span class="role-name">${character}</span>
  `;
  card.setAttribute("aria-label", character);
  return card;
}

function fanAngles(count) {
  if (count <= 1) return [0];
  const spread = Math.min(18, 8 + count * 3);
  const start = -spread;
  const step = (spread * 2) / (count - 1);
  return Array.from({ length: count }, (_, i) => start + step * i);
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

function placeSeat(node, index, total) {
  const point = seatPoint(index, total);
  node.style.left = point.left;
  node.style.top = point.top;
}

function markTableSeats(listEl, total) {
  const table = listEl.closest(".poker-table");
  if (table) table.dataset.seats = String(total);
}

function seatHue(name, index) {
  return (hashHue(name) + index * 53) % 360;
}

function renderLobby() {
  const lobby = latestLobby;
  els.lobbyCode.textContent = lobby.room;
  const inviteUrl = `${location.origin}${lobby.invitePath}`;
  els.invite.href = inviteUrl;
  els.invite.textContent = inviteUrl;
  els.lobbyNote.textContent = lobby.twoPlayerNote;

  const seats = orderedAroundYou(lobby.seats, lobby.youId);
  markTableSeats(els.seatList, Math.max(seats.length, 2));
  els.seatList.replaceChildren(
    ...seats.map((seat, index) => {
      const li = document.createElement("li");
      li.className = "seat";
      if (seat.id === lobby.youId) li.classList.add("you");
      placeSeat(li, index, Math.max(seats.length, 2));
      const card = document.createElement("div");
      card.className = "seat-card";
      const avatar = document.createElement("div");
      avatar.className = "avatar";
      avatar.style.setProperty("--hue", String(seatHue(seat.name, index)));
      avatar.textContent = initials(seat.name);
      const name = document.createElement("div");
      name.className = "seat-name";
      name.textContent = seat.name;
      const tags = document.createElement("div");
      tags.className = "seat-tags";
      const bits = [];
      if (seat.host) bits.push("host");
      if (seat.bot) bits.push("bot");
      if (!seat.connected && !seat.bot) bits.push("disconnected");
      if (seat.id === lobby.youId) bits.push("you");
      tags.textContent = bits.join(" · ");
      card.append(avatar, name, tags);
      if (seat.bot && lobby.youId === lobby.hostId) {
        const remove = document.createElement("button");
        remove.type = "button";
        remove.className = "remove-bot";
        remove.textContent = "Remove";
        remove.addEventListener("click", () =>
          send({ type: "removeBot", botId: seat.id }),
        );
        card.append(remove);
      }
      li.append(card);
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
  const glowing = new Set(activePlayerIds(game));
  els.phaseHeader.textContent = phaseText(game);
  els.meta.textContent = `Turn ${game.turn} · Court ${game.deckCount} · Treasury ${game.treasury}${
    game.seed != null ? ` · Seed ${game.seed}` : ""
  }${game.twoPlayerStartingCoinRule ? " · 2-player starting-coin rule" : ""}`;

  els.potKicker.textContent =
    game.phase.type === "GameOver" ? "Hand over" : "On the felt";
  els.potTitle.textContent = phaseText(game);
  els.potMeta.textContent = `Turn ${game.turn} · Court ${game.deckCount} · Treasury ${game.treasury}`;
  els.potMeta.title = game.twoPlayerStartingCoinRule
    ? "2-player starting-coin rule"
    : "";
  els.potChips.replaceChildren(renderChipStacks(game.treasury, true, { treasury: true }));

  const seated = orderedAroundYou(game.players, game.youId);
  markTableSeats(els.players, seated.length);
  els.players.replaceChildren(
    ...seated.map((p, index) => {
      const li = document.createElement("li");
      li.className = "seat";
      if (p.id === game.youId) li.classList.add("you");
      if (!p.alive) li.classList.add("dead");
      if (glowing.has(p.id) && game.phase.type !== "GameOver") {
        li.classList.add("active");
        li.setAttribute("aria-current", "true");
      }
      if (game.phase.type === "GameOver" && p.id === game.phase.winnerId) {
        li.classList.add("winner");
      }
      placeSeat(li, index, seated.length);
      li.setAttribute(
        "aria-label",
        `${p.name}, ${p.coins} coins, ${p.faceDownCount} face-down${p.alive ? "" : ", eliminated"}`,
      );

      const card = document.createElement("div");
      card.className = "seat-card";
      const avatar = document.createElement("div");
      avatar.className = "avatar";
      avatar.style.setProperty("--hue", String(seatHue(p.name, index)));
      avatar.textContent = initials(p.name);
      const name = document.createElement("div");
      name.className = "seat-name";
      name.textContent = p.name;
      const influence = document.createElement("div");
      influence.className = "influence-row";
      if (p.id !== game.youId) {
        for (let i = 0; i < p.faceDownCount; i++) {
          const pip = document.createElement("span");
          pip.className = "pip";
          pip.title = "Face-down influence";
          influence.append(pip);
        }
      }
      for (const role of p.revealed) {
        const mini = document.createElement("span");
        mini.className = "mini-card revealed";
        mini.textContent = roleMark(role);
        mini.title = role;
        influence.append(mini);
      }
      card.append(avatar, name);
      if (!p.alive) {
        const out = document.createElement("div");
        out.className = "tag";
        out.textContent = "out";
        card.append(out);
      }
      card.append(influence, renderChipStacks(p.coins, true));
      li.append(card);
      return li;
    }),
  );

  renderHand(game, you);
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

function renderHand(game, you) {
  els.yourCards.replaceChildren();
  const exchanging =
    game.phase.type === "AwaitingExchangeSelection" &&
    game.phase.playerId === game.youId;
  els.yourCards.hidden = exchanging;
  if (exchanging) return;
  if (!you?.alive) {
    const note = document.createElement("p");
    note.textContent = "You are spectating. Hidden cards stay hidden.";
    els.yourCards.append(note);
    return;
  }
  const cards = you.influence ?? [];
  if (!cards.length) {
    const note = document.createElement("p");
    note.textContent = "(none)";
    els.yourCards.append(note);
    return;
  }
  const losing =
    game.phase.type === "AwaitingInfluenceLoss" &&
    game.phase.playerId === game.youId;
  const angles = fanAngles(cards.length);
  cards.forEach((character, index) => {
    const choice = losing
      ? game.legal.find(
          (item) => item.type === "LoseInfluence" && item.cardIndex === index,
        )
      : null;
    const card = roleCard(character, {
      fan: angles[index],
      button: Boolean(choice),
      selectable: Boolean(choice),
    });
    if (choice) {
      card.setAttribute("aria-label", `${index + 1}. Reveal ${character}`);
      const label = card.querySelector(".role-name");
      if (label) label.textContent = `${index + 1}. ${character}`;
      card.addEventListener("click", () => {
        if (influenceSendLock) return;
        influenceSendLock = true;
        sendChoice(choice);
      });
    }
    els.yourCards.append(card);
  });
}

function toggleExchangeKeep(index, keepCount) {
  if (exchangeKeep.has(index)) exchangeKeep.delete(index);
  else if (exchangeKeep.size < keepCount) exchangeKeep.add(index);
  [...els.exchangePool.children].forEach((button, buttonIndex) => {
    const kept = exchangeKeep.has(buttonIndex);
    button.setAttribute("aria-pressed", kept ? "true" : "false");
    const label = button.querySelector(".role-name");
    const character = button.getAttribute("data-character") || "";
    if (label) label.textContent = character;
  });
}

function renderChoices(game) {
  els.choices.replaceChildren();
  const exchanging =
    game.phase.type === "AwaitingExchangeSelection" &&
    game.phase.playerId === game.youId &&
    game.phase.pool;
  if (!exchanging) {
    els.exchange.hidden = true;
    exchangeKeep = new Set();
    exchangeRenderKey = null;
    els.exchangePool.replaceChildren();
  }

  els.yourCards.hidden = Boolean(exchanging);

  if (exchanging) {
    const key = `${game.turn}:${game.phase.pool.join(",")}:${game.phase.keepCount}`;
    if (exchangeRenderKey !== key) {
      exchangeKeep = new Set();
      exchangeRenderKey = key;
    }
    els.exchange.hidden = false;
    const prompt = els.exchange.querySelector("p");
    if (prompt) {
      prompt.textContent = `Choose ${game.phase.keepCount} card(s) to keep. Court draws are included.`;
    }
    const angles = fanAngles(game.phase.pool.length);
    els.exchangePool.replaceChildren(
      ...game.phase.pool.map((character, index) => {
        const button = roleCard(character, {
          fan: angles[index],
          button: true,
          selectable: true,
        });
        button.setAttribute("data-character", character);
        button.setAttribute("aria-pressed", exchangeKeep.has(index) ? "true" : "false");
        button.setAttribute(
          "aria-label",
          `${index + 1}. ${character}${exchangeKeep.has(index) ? ", keep" : ""}`,
        );
        const label = button.querySelector(".role-name");
        if (label) {
          label.textContent = character;
        }
        button.addEventListener("click", () =>
          toggleExchangeKeep(index, game.phase.keepCount ?? 0),
        );
        return button;
      }),
    );
    return;
  }

  if (
    game.phase.type === "AwaitingInfluenceLoss" &&
    game.phase.playerId === game.youId
  ) {
    const prompt = document.createElement("p");
    prompt.textContent = "Click a card to lose influence.";
    els.choices.append(prompt);
  }

  game.legal.forEach((choice, index) => {
    const button = document.createElement("button");
    button.type = "button";
    button.textContent = `${index + 1}. ${choice.label}`;
    button.addEventListener("click", () => sendChoice(choice));
    els.choices.append(button);
  });

  if (game.legal.length === 0 && game.phase.type !== "GameOver") {
    const wait = document.createElement("p");
    const you = game.players.find((p) => p.id === game.youId);
    wait.textContent = you && !you.alive
      ? "You are spectating. Hidden cards stay hidden."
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
  if (latestGame.phase.playerId !== latestGame.youId) return;
  const keepCount = latestGame.phase.keepCount;
  if (keepCount == null) return;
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
      latestGame.phase.playerId === latestGame.youId &&
      latestGame.phase.pool
    ) {
      const index = Number(key) - 1;
      if (index < latestGame.phase.pool.length) {
        toggleExchangeKeep(index, latestGame.phase.keepCount ?? 0);
      }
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
  if (key === "enter") {
    if (event.target instanceof HTMLButtonElement) return;
    confirmExchange();
  }
});

const params = new URLSearchParams(location.search);
if (params.get("room")) {
  els.room.value = params.get("room").toUpperCase();
}
if (session?.name) {
  els.name.value = session.name;
}

let resizeTimer = 0;
window.addEventListener("resize", () => {
  window.clearTimeout(resizeTimer);
  resizeTimer = window.setTimeout(() => {
    if (latestLobby || latestGame) render();
  }, 80);
});

connect();
render();
