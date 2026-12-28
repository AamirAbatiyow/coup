const STORAGE_KEY = "coup.session";

const CHARACTERS = {
  Duke: {
    rule: "Tax 3 coins. Blocks Foreign Aid.",
  },
  Assassin: {
    rule: "Pay 3. Target loses influence.",
  },
  Captain: {
    rule: "Steal 2 coins. Blocks Steal.",
  },
  Ambassador: {
    rule: "Exchange with the Court. Blocks Steal.",
  },
  Contessa: {
    rule: "Blocks Assassination.",
  },
};

const CRESTS = {
  Duke: `<svg class="card-crest" viewBox="0 0 80 80" aria-hidden="true"><path fill="#6d2430" d="M12 50h56v8H12zm6-6 8-22 10 14 8-24 8 24 10-14 8 22z"/><rect fill="#6d2430" x="18" y="60" width="44" height="4"/></svg>`,
  Assassin: `<svg class="card-crest" viewBox="0 0 80 80" aria-hidden="true"><path fill="#2a2a2c" d="M37 8h6v42h-6z"/><path fill="#2a2a2c" d="M28 48h24l-5 10H33z"/><rect fill="#2a2a2c" x="35" y="60" width="10" height="12"/></svg>`,
  Captain: `<svg class="card-crest" viewBox="0 0 80 80" aria-hidden="true"><path fill="#1d3550" d="M40 8 48 32h24L54 46l8 24-22-14-22 14 8-24L8 32h24z"/></svg>`,
  Ambassador: `<svg class="card-crest" viewBox="0 0 80 80" aria-hidden="true"><circle cx="40" cy="40" r="22" fill="none" stroke="#234433" stroke-width="5"/><circle cx="40" cy="40" r="8" fill="#234433"/><path stroke="#234433" stroke-width="4" d="M40 12v12M40 56v12M12 40h12M56 40h12"/></svg>`,
  Contessa: `<svg class="card-crest" viewBox="0 0 80 80" aria-hidden="true"><path fill="#5a2438" d="M40 10c14 10 22 20 22 32a22 22 0 1 1-44 0c0-12 8-22 22-32zm0 18a12 12 0 0 0-10 20 14 14 0 0 1 20 0 12 12 0 0 0-10-20z"/></svg>`,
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
  feltSeats: document.getElementById("felt-seats"),
  yourCards: document.getElementById("your-cards"),
  yourChips: document.getElementById("your-chips"),
  yourCoins: document.getElementById("your-coins"),
  yourRevealed: document.getElementById("your-revealed"),
  treasuryChips: document.getElementById("treasury-chips"),
  treasuryCount: document.getElementById("treasury-count"),
  courtCount: document.getElementById("court-count"),
  choices: document.getElementById("choices"),
  prompt: document.getElementById("prompt"),
  exchange: document.getElementById("exchange"),
  exchangePool: document.getElementById("exchange-pool"),
  exchangeConfirm: document.getElementById("exchange-confirm"),
  feed: document.getElementById("feed"),
  ledgerToggle: document.getElementById("ledger-toggle"),
  rematch: document.getElementById("rematch"),
  hand: document.getElementById("hand"),
  chain: document.getElementById("chain"),
  chainTitle: document.getElementById("chain-title"),
  chainCard: document.getElementById("chain-card"),
  chainLinks: document.getElementById("chain-links"),
  chainActions: document.getElementById("chain-actions"),
  spot: document.getElementById("spot"),
  felt: document.querySelector(".felt"),
};

let ws;
let session = loadSession();
let latestLobby = null;
let latestGame = null;
let exchangeKeep = new Set();
let targetingType = null;
let ledgerOpen = false;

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
    els.status.textContent = "Disconnected. Retrying";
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
    targetingType = null;
    history.replaceState(null, "", "/");
    document.body.classList.remove("chain-open");
    document.body.classList.remove("ledger-open");
    render();
    return;
  }
  if (message.type === "lobby") {
    latestLobby = message.lobby;
    latestGame = null;
    targetingType = null;
    document.body.classList.remove("chain-open");
    document.body.classList.remove("ledger-open");
    render();
    return;
  }
  if (message.type === "state") {
    latestLobby = message.lobby;
    latestGame = message.game;
    if (
      latestGame.phase.type !== "AwaitingAction" ||
      latestGame.phase.playerId !== latestGame.youId
    ) {
      targetingType = null;
    }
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
      return `${playerName(phase.playerId)} must lose influence`;
    case "AwaitingExchangeSelection":
      return `${playerName(phase.playerId)} is exchanging with the Court`;
    case "GameOver":
      return `${playerName(phase.winnerId)} wins`;
    default:
      return phase.type;
  }
}

function describeAction(action) {
  if (action.targetId) return `${prettyAction(action.type)} on ${playerName(action.targetId)}`;
  return prettyAction(action.type);
}

function prettyAction(type) {
  if (type === "ForeignAid") return "Foreign Aid";
  return type;
}

function coinLabel(count) {
  return `${count} coin${count === 1 ? "" : "s"}`;
}

function ledgerText(text) {
  return String(text).replaceAll("ForeignAid", "Foreign Aid");
}

function actionClaim(action) {
  if (action.type === "Tax") return "Duke";
  if (action.type === "Assassinate") return "Assassin";
  if (action.type === "Steal") return "Captain";
  if (action.type === "Exchange") return "Ambassador";
  return null;
}

function render() {
  const inRoom = Boolean(latestLobby);
  const inGame = Boolean(latestGame);
  els.home.hidden = inRoom;
  els.lobby.hidden = !inRoom || inGame;
  els.game.hidden = !inGame;
  document.body.classList.toggle("in-game", inGame);
  if (!inGame) {
    document.body.classList.remove("chain-open");
    document.body.classList.remove("ledger-open");
  }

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
      const bits = [seat.name];
      if (seat.host) bits.push("host");
      if (seat.bot) bits.push("house");
      if (!seat.connected && !seat.bot) bits.push("away");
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
    addBot.textContent = "Seat a house player";
    addBot.addEventListener("click", () => send({ type: "addBot" }));
    els.lobbyActions.append(addBot);

    const start = document.createElement("button");
    start.type = "button";
    start.id = "start-game";
    start.textContent = "Deal";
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

function orderedPlayers(game) {
  const index = game.players.findIndex((p) => p.id === game.youId);
  if (index < 0) return game.players;
  return [...game.players.slice(index), ...game.players.slice(0, index)];
}

function opponentFeltPoint(index, opponentCount) {
  const t = opponentCount === 1 ? 0.5 : index / (opponentCount - 1);
  const mobile = window.matchMedia("(max-width: 820px)").matches;
  return { x: 14 + t * 72, y: mobile ? 21 : 23 };
}

function renderChips(container, coins, { cap = 10 } = {}) {
  container.replaceChildren();
  const shown = Math.max(0, Math.min(coins, cap));
  for (let i = 0; i < shown; i += 1) {
    const chip = document.createElement("span");
    chip.className = "chip";
    chip.style.bottom = `${i * 6}px`;
    container.append(chip);
  }
  container.style.height = `${18 + Math.max(shown, 1) * 6}px`;
  const count = document.createElement("span");
  count.className = "chip-count";
  count.textContent = String(coins);
  container.append(count);
}

function activePlayerId(game) {
  const phase = game.phase;
  if (phase.type === "AwaitingAction") return phase.playerId;
  if (phase.type === "AwaitingActionResponse") return phase.actorId;
  if (phase.type === "AwaitingBlockResponse") return phase.blockerId;
  if (phase.type === "AwaitingInfluenceLoss") return phase.playerId;
  if (phase.type === "AwaitingExchangeSelection") return phase.playerId;
  if (phase.type === "GameOver") return phase.winnerId;
  return null;
}

function renderGame() {
  const game = latestGame;
  const you = game.players.find((p) => p.id === game.youId);
  els.phaseHeader.textContent = phaseText(game);
  els.meta.textContent = `Turn ${game.turn}  ·  Court ${game.deckCount}  ·  Treasury ${game.treasury}${
    game.seed != null ? `  ·  Seed ${game.seed}` : ""
  }${game.twoPlayerStartingCoinRule ? "  ·  Two-player opening coins" : ""}`;
  els.courtCount.textContent = String(game.deckCount);
  els.treasuryCount.textContent = String(game.treasury);
  const treasuryCap = window.matchMedia("(max-width: 820px)").matches ? 8 : 12;
  renderChips(els.treasuryChips, game.treasury, { cap: treasuryCap });
  renderChips(els.yourChips, you?.coins ?? 0);
  els.yourCoins.textContent = you ? coinLabel(you.coins) : "";
  els.yourRevealed.replaceChildren(
    ...(you?.revealed ?? []).map((character) => {
      const card = document.createElement("span");
      card.className = "table-card face";
      card.textContent = character.slice(0, 3);
      card.title = character;
      return card;
    }),
  );

  const ordered = orderedPlayers(game);
  const opponents = ordered.filter((player) => player.id !== game.youId);
  const activeId = activePlayerId(game);
  els.players.replaceChildren();
  els.feltSeats.replaceChildren();

  opponents.forEach((player, index) => {
    const point = opponentFeltPoint(index, opponents.length);
    const felt = document.createElement("div");
    felt.className = "felt-seat";
    felt.dataset.playerId = player.id;
    felt.style.left = `${point.x}%`;
    felt.style.top = `${point.y}%`;
    const cards = document.createElement("div");
    cards.className = "table-cards";
    for (let i = 0; i < player.faceDownCount; i += 1) {
      const card = document.createElement("span");
      card.className = "table-card";
      cards.append(card);
    }
    for (const character of player.revealed) {
      const card = document.createElement("span");
      card.className = "table-card face";
      card.textContent = character.slice(0, 3);
      card.title = character;
      cards.append(card);
    }
    const chips = document.createElement("div");
    chips.className = "chip-stack";
    renderChips(chips, player.coins, { cap: 8 });
    felt.append(cards, chips);
    els.feltSeats.append(felt);

    const item = document.createElement("li");
    const seat = document.createElement("button");
    seat.type = "button";
    seat.className = "seat";
    seat.dataset.playerId = player.id;
    if (!player.alive) seat.classList.add("is-dead");
    if (player.id === activeId) seat.classList.add("is-active");
    const canTarget =
      targetingType &&
      game.legal.some(
        (choice) =>
          choice.type === "DeclareAction" &&
          choice.action.type === targetingType &&
          choice.action.targetId === player.id,
      );
    if (canTarget) seat.classList.add("is-targetable");

    const plate = document.createElement("span");
    plate.className = "seat-plate";
    const name = document.createElement("span");
    name.className = "seat-name";
    name.textContent = player.name;
    const meta = document.createElement("span");
    meta.className = "seat-meta";
    meta.textContent = player.alive
      ? `${coinLabel(player.coins)} · ${player.faceDownCount} hidden`
      : "Eliminated";
    plate.append(name, meta);
    seat.append(plate);
    if (canTarget) {
      seat.addEventListener("click", () => {
        const choice = game.legal.find(
          (entry) =>
            entry.type === "DeclareAction" &&
            entry.action.type === targetingType &&
            entry.action.targetId === player.id,
        );
        if (choice) sendChoice(choice);
      });
    }
    item.append(seat);
    els.players.append(item);
  });

  placeSpotlight(activeId);
  renderHand(game, you);
  renderChoices(game);
  renderChain(game);

  els.feed.replaceChildren(
    ...game.events.map((event) => {
      const li = document.createElement("li");
      li.textContent = ledgerText(event.text);
      return li;
    }),
  );
  els.feed.hidden = !ledgerOpen;
  document.body.classList.toggle("ledger-open", ledgerOpen);
  els.feed.scrollTop = els.feed.scrollHeight;
  els.rematch.hidden = game.phase.type !== "GameOver";
  els.status.textContent = "Connected";
}

function placeSpotlight(activeId) {
  if (!activeId || !els.felt) {
    els.spot.hidden = true;
    return;
  }
  const feltBox = els.felt.getBoundingClientRect();
  const target =
    document.querySelector(`.felt-seat[data-player-id="${activeId}"]`) ||
    document.getElementById("your-stack");
  if (!target) {
    els.spot.hidden = true;
    return;
  }
  const box = target.getBoundingClientRect();
  els.spot.hidden = false;
  els.spot.style.left = `${box.left - feltBox.left + box.width / 2}px`;
  els.spot.style.top = `${box.top - feltBox.top + box.height / 2}px`;
}

function cardFace(character) {
  const face = document.createElement("span");
  face.className = "card-face";
  face.dataset.character = character;
  face.innerHTML = `<span class="card-band">${character}</span>${CRESTS[character] || ""}<span class="card-rule">${CHARACTERS[character]?.rule || ""}</span>`;
  return face;
}

function bindTilt(card) {
  card.addEventListener("pointermove", (event) => {
    const rect = card.getBoundingClientRect();
    const x = (event.clientX - rect.left) / rect.width - 0.5;
    const y = (event.clientY - rect.top) / rect.height - 0.5;
    card.style.setProperty("--tilt-x", `${(-y * 14).toFixed(2)}deg`);
    card.style.setProperty("--tilt-y", `${(x * 18).toFixed(2)}deg`);
  });
  card.addEventListener("pointerleave", () => {
    card.style.setProperty("--tilt-x", "0deg");
    card.style.setProperty("--tilt-y", "0deg");
  });
}

function fanAngle(index, total) {
  if (total <= 1) return 0;
  const mobile = window.matchMedia("(max-width: 820px)").matches;
  const spread = Math.min(mobile ? 16 : 28, 8 + total * 3);
  return -spread / 2 + (spread * index) / (total - 1);
}

function renderHand(game, you) {
  els.hand.replaceChildren();
  const influence = you?.influence ?? [];
  els.yourCards.textContent = influence.length
    ? influence.join(", ")
    : you?.alive
      ? "(none)"
      : "You are spectating. Hidden cards stay hidden.";

  const exchanging =
    game.phase.type === "AwaitingExchangeSelection" &&
    game.phase.playerId === game.youId &&
    Array.isArray(game.phase.pool);
  const losing =
    game.phase.type === "AwaitingInfluenceLoss" &&
    game.phase.playerId === game.youId;

  const cards = exchanging ? game.phase.pool : influence;
  cards.forEach((character, index) => {
    const card = document.createElement("button");
    card.type = "button";
    card.className = "hand-card";
    card.style.setProperty("--fan", `${fanAngle(index, cards.length)}deg`);
    card.append(cardFace(character));
    bindTilt(card);

    if (exchanging) {
      card.classList.add("is-selectable");
      if (exchangeKeep.has(index)) card.classList.add("is-kept");
      card.setAttribute("aria-pressed", exchangeKeep.has(index) ? "true" : "false");
      card.addEventListener("click", () => {
        if (exchangeKeep.has(index)) exchangeKeep.delete(index);
        else if (exchangeKeep.size < (game.phase.keepCount ?? 0)) exchangeKeep.add(index);
        renderGame();
      });
    } else if (losing) {
      card.classList.add("is-playable");
      card.addEventListener("click", () => {
        const choice = game.legal.find(
          (entry) => entry.type === "LoseInfluence" && entry.cardIndex === index,
        );
        if (choice) sendChoice(choice);
      });
    }

    els.hand.append(card);
  });
}

function plaque(label, onClick, extraClass) {
  const button = document.createElement("button");
  button.type = "button";
  button.textContent = label;
  if (extraClass) button.classList.add(extraClass);
  button.addEventListener("click", onClick);
  return button;
}

function renderChoices(game) {
  els.choices.replaceChildren();
  els.exchange.hidden = true;
  els.prompt.textContent = "";

  const phase = game.phase;
  const chainOpen =
    phase.type === "AwaitingActionResponse" || phase.type === "AwaitingBlockResponse";

  if (
    phase.type === "AwaitingExchangeSelection" &&
    phase.playerId === game.youId &&
    phase.pool
  ) {
    els.exchange.hidden = false;
    els.prompt.textContent = `Keep ${phase.keepCount} card${phase.keepCount === 1 ? "" : "s"}.`;
    return;
  }

  exchangeKeep = new Set();

  if (phase.type === "AwaitingInfluenceLoss" && phase.playerId === game.youId) {
    els.prompt.textContent = "Choose an influence to reveal.";
    return;
  }

  if (chainOpen) {
    els.prompt.textContent = game.legal.length
      ? "The chain is open. Answer in the center of the table."
      : "Waiting on the other seats.";
    return;
  }

  if (phase.type === "GameOver") {
    els.prompt.textContent = `${playerName(phase.winnerId)} takes the table.`;
    return;
  }

  if (targetingType) {
    els.prompt.textContent = `Choose a seat for ${prettyAction(targetingType)}.`;
    els.choices.append(
      plaque("Cancel", () => {
        targetingType = null;
        renderGame();
      }),
    );
    return;
  }

  if (phase.type === "AwaitingAction" && phase.playerId === game.youId) {
    const groups = new Map();
    for (const choice of game.legal) {
      if (choice.type !== "DeclareAction") continue;
      const key = choice.action.type;
      if (!groups.has(key)) groups.set(key, []);
      groups.get(key).push(choice);
    }
    for (const [type, choices] of groups) {
      const needsTarget = choices.some((choice) => choice.action.targetId);
      const label =
        type === "Income"
          ? "Income"
          : type === "ForeignAid"
            ? "Foreign Aid"
            : type === "Tax"
              ? "Tax"
              : type === "Exchange"
                ? "Exchange"
                : type === "Coup"
                  ? "Coup  7"
                  : type === "Assassinate"
                    ? "Assassinate  3"
                    : "Steal";
      els.choices.append(
        plaque(label, () => {
          if (needsTarget) {
            targetingType = type;
            renderGame();
            return;
          }
          sendChoice(choices[0]);
        }),
      );
    }
    els.prompt.textContent = "Your action.";
    return;
  }

  if (game.legal.length === 0) {
    els.prompt.textContent = "Waiting for the other seats.";
  }
}

function renderChain(game) {
  const phase = game.phase;
  const open =
    phase.type === "AwaitingActionResponse" || phase.type === "AwaitingBlockResponse";
  els.chain.hidden = !open;
  document.body.classList.toggle("chain-open", open);
  if (!open) return;

  const links = [];
  const claim = actionClaim(phase.action);
  const shownClaim =
    phase.type === "AwaitingBlockResponse" ? phase.claim : claim;
  els.chainCard.replaceChildren();
  if (shownClaim && CHARACTERS[shownClaim]) {
    els.chainCard.hidden = false;
    els.chainCard.append(cardFace(shownClaim));
  } else {
    els.chainCard.hidden = true;
  }
  links.push({
    title: `${playerName(phase.actorId)} declares ${describeAction(phase.action)}`,
    detail: claim ? `Claiming ${claim}` : "No character claim",
  });

  if (phase.type === "AwaitingActionResponse" && phase.window === "challenge") {
    links.push({
      title: "Challenge the claim",
      detail: waitingText(phase.waitingOn),
      open: true,
    });
    els.chainTitle.textContent = "Challenge or allow the claim";
  } else if (phase.type === "AwaitingActionResponse" && phase.window === "block") {
    links.push({
      title: "Claim stands",
      detail: "No successful challenge",
    });
    links.push({
      title: "Block window",
      detail: waitingText(phase.waitingOn),
      open: true,
    });
    els.chainTitle.textContent = "Block or pass";
  } else if (phase.type === "AwaitingBlockResponse") {
    links.push({
      title: `${playerName(phase.blockerId)} blocks with ${phase.claim}`,
      detail: "The block is itself a claim",
    });
    links.push({
      title: "Challenge the block",
      detail: waitingText(phase.waitingOn),
      open: true,
    });
    els.chainTitle.textContent = "Challenge the block or pass";
  }

  els.chainLinks.replaceChildren(
    ...links.map((link, index) => {
      const li = document.createElement("li");
      if (link.open) li.classList.add("is-open");
      const num = document.createElement("span");
      num.className = "chain-index";
      num.textContent = String(index + 1);
      const copy = document.createElement("span");
      copy.className = "chain-copy";
      const title = document.createElement("strong");
      title.textContent = link.title;
      const detail = document.createElement("span");
      detail.textContent = link.detail;
      copy.append(title, detail);
      li.append(num, copy);
      return li;
    }),
  );

  els.chainActions.replaceChildren();
  if (game.legal.length === 0) {
    const wait = document.createElement("p");
    wait.className = "prompt";
    wait.textContent = "Waiting on the other seats.";
    els.chainActions.append(wait);
    return;
  }
  for (const choice of game.legal) {
    const extra = choice.type === "Challenge" ? "is-challenge" : "";
    els.chainActions.append(plaque(choice.label, () => sendChoice(choice), extra));
  }
}

function waitingText(ids) {
  if (!ids?.length) return "Resolving";
  return `Waiting on ${ids.map(playerName).join(", ")}`;
}

function sendChoice(choice) {
  targetingType = null;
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
  exchangeKeep = new Set();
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
els.ledgerToggle.addEventListener("click", () => {
  ledgerOpen = !ledgerOpen;
  els.ledgerToggle.setAttribute("aria-expanded", ledgerOpen ? "true" : "false");
  els.feed.hidden = !ledgerOpen;
  document.body.classList.toggle("ledger-open", ledgerOpen);
  if (ledgerOpen) els.feed.scrollTop = els.feed.scrollHeight;
});

document.addEventListener("keydown", (event) => {
  if (event.target instanceof HTMLInputElement) return;
  if (!latestGame) return;
  const key = event.key.toLowerCase();
  if (key >= "1" && key <= "9") {
    const index = Number(key) - 1;
    if (
      latestGame.phase.type === "AwaitingExchangeSelection" &&
      latestGame.phase.playerId === latestGame.youId
    ) {
      const card = els.hand.children[index];
      if (card) card.click();
      return;
    }
    if (
      latestGame.phase.type === "AwaitingInfluenceLoss" &&
      latestGame.phase.playerId === latestGame.youId
    ) {
      const card = els.hand.children[index];
      if (card) card.click();
      return;
    }
    const choice = latestGame.legal[index];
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
  if (latestGame) renderGame();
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
