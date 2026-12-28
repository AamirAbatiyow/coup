const STORAGE_KEY = "coup.session";

const ROLE_RULES = {
  Duke: {
    title: "Duke",
    typeLine: "Court Influence — Tax",
    action: "Tax: take 3 coins from the Treasury.",
    blocks: "Blocks Foreign Aid.",
    cannot: "Duke cannot block Steal or Assassination.",
    challenge:
      "Any living player may challenge a Duke claim. A failed claim loses 1 influence and the action fails. A true claim costs the challenger 1 influence; the proven Duke is shuffled into the Court and redrawn.",
    art: "/art/duke.svg",
  },
  Assassin: {
    title: "Assassin",
    typeLine: "Court Influence — Assassination",
    action: "Assassinate: pay 3 coins. Target loses 1 influence.",
    blocks: "Assassin has no block.",
    cannot: "Assassination is blocked only by Contessa.",
    challenge:
      "Any living player may challenge an Assassin claim. If the challenge succeeds, the 3 coins are refunded and the assassin loses 1 influence. If it fails, the challenger loses 1 influence and the assassination continues.",
    art: "/art/assassin.svg",
  },
  Captain: {
    title: "Captain",
    typeLine: "Court Influence — Theft",
    action: "Steal: take 2 coins from a target, or all remaining coins if they have fewer than 2.",
    blocks: "Blocks Steal.",
    cannot: "Captain cannot block Foreign Aid or Assassination.",
    challenge:
      "Any living player may challenge a Captain claim. Steal may also be blocked by Ambassador. A successful block challenge stops the steal; a failed block challenge lets the steal resolve.",
    art: "/art/captain.svg",
  },
  Ambassador: {
    title: "Ambassador",
    typeLine: "Court Influence — Exchange",
    action: "Exchange: draw 2 cards from the Court, then return 2, keeping the same number of face-down cards.",
    blocks: "Blocks Steal.",
    cannot: "Ambassador cannot block Foreign Aid or Assassination.",
    challenge:
      "Any living player may challenge an Ambassador claim. Exchange itself cannot be blocked. Steal may be blocked by Captain or Ambassador.",
    art: "/art/ambassador.svg",
  },
  Contessa: {
    title: "Contessa",
    typeLine: "Court Influence — Defense",
    action: "Contessa has no action.",
    blocks: "Blocks Assassination.",
    cannot: "Contessa cannot block Steal or Foreign Aid.",
    challenge:
      "A Contessa block may be challenged by any living player. If the block is false, the assassination resolves and the blocker loses 1 influence. If the block is true, the challenger loses 1 influence and the assassination fails. Assassination coins are not refunded when a Contessa block succeeds.",
    art: "/art/contessa.svg",
  },
};

const ACTION_RULES = {
  Income: {
    title: "Income",
    typeLine: "General Action",
    action: "Take 1 coin from the Treasury.",
    blocks: "Cannot be blocked.",
    cannot: "Cannot be challenged.",
    challenge: "Income resolves immediately.",
  },
  ForeignAid: {
    title: "Foreign Aid",
    typeLine: "General Action",
    action: "Take 2 coins from the Treasury.",
    blocks: "Any living player may block by claiming Duke.",
    cannot: "Foreign Aid has no character claim, so it cannot be challenged.",
    challenge: "If every eligible player passes the block window, Foreign Aid resolves.",
  },
  Coup: {
    title: "Coup",
    typeLine: "General Action",
    action: "Pay 7 coins. Target loses 1 influence.",
    blocks: "Cannot be blocked.",
    cannot: "Cannot be challenged.",
    challenge: "A player who starts their turn with 10 or more coins must Coup.",
  },
  Tax: {
    title: "Tax",
    typeLine: "Duke Action",
    action: "Claim Duke and take 3 coins from the Treasury.",
    blocks: "Tax cannot be blocked.",
    cannot: "Any living player may challenge the Duke claim.",
    challenge: ROLE_RULES.Duke.challenge,
    claim: "Duke",
  },
  Assassinate: {
    title: "Assassinate",
    typeLine: "Assassin Action",
    action: "Claim Assassin, pay 3 coins, and force the target to lose 1 influence.",
    blocks: "Only the target may block by claiming Contessa.",
    cannot: "Any living player may challenge the Assassin claim before blocks.",
    challenge: ROLE_RULES.Assassin.challenge,
    claim: "Assassin",
  },
  Steal: {
    title: "Steal",
    typeLine: "Captain Action",
    action: "Claim Captain and take up to 2 coins from the target.",
    blocks: "Only the target may block by claiming Captain or Ambassador.",
    cannot: "Any living player may challenge the Captain claim before blocks.",
    challenge: ROLE_RULES.Captain.challenge,
    claim: "Captain",
  },
  Exchange: {
    title: "Exchange",
    typeLine: "Ambassador Action",
    action: "Claim Ambassador, draw 2 Court cards, keep the same number of face-down cards, and return the rest.",
    blocks: "Exchange cannot be blocked.",
    cannot: "Any living player may challenge the Ambassador claim.",
    challenge: ROLE_RULES.Ambassador.challenge,
    claim: "Ambassador",
  },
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
  opponents: document.getElementById("opponents"),
  hand: document.getElementById("hand"),
  stack: document.getElementById("stack"),
  inPlay: document.getElementById("in-play"),
  preview: document.getElementById("card-preview"),
  previewInner: document.getElementById("card-preview-inner"),
  selfCoins: document.getElementById("self-coins"),
  selfCoinCount: document.getElementById("self-coin-count"),
  selfRevealed: document.getElementById("self-revealed"),
  treasuryCoins: document.getElementById("treasury-coins"),
  treasuryCount: document.getElementById("treasury-count"),
  courtCount: document.getElementById("court-count"),
  priorityRail: document.getElementById("priority-rail"),
  handCaption: document.getElementById("hand-caption"),
};

let ws;
let session = loadSession();
let latestLobby = null;
let latestGame = null;
let exchangeKeep = new Set();
let pendingTargetAction = null;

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

function render() {
  const inRoom = Boolean(latestLobby);
  const inGame = Boolean(latestGame);
  els.home.hidden = inRoom;
  els.lobby.hidden = !inRoom || inGame;
  els.game.hidden = !inGame;
  document.body.classList.toggle("scene-table", inGame);
  document.body.classList.toggle("scene-hall", !inGame);
  els.phaseHeader.hidden = !inGame;
  els.meta.hidden = !inGame;

  if (!inRoom) {
    els.status.textContent = ws?.readyState === WebSocket.OPEN ? "Connected" : els.status.textContent;
    hidePreview();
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
      if (seat.bot) bits.push("bot");
      if (!seat.connected && !seat.bot) bits.push("disconnected");
      if (seat.id === lobby.youId) bits.push("you");
      const label = document.createElement("span");
      label.textContent = bits.join(" · ");
      li.append(label);
      if (seat.bot && lobby.youId === lobby.hostId) {
        const remove = document.createElement("button");
        remove.type = "button";
        remove.className = "plaque plaque-small";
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
    addBot.className = "plaque";
    addBot.textContent = "Add Bot";
    addBot.addEventListener("click", () => send({ type: "addBot" }));
    els.lobbyActions.append(addBot);

    const start = document.createElement("button");
    start.type = "button";
    start.id = "start-game";
    start.className = "plaque plaque-gold";
    start.textContent = "Start game";
    start.disabled = !lobby.canStart;
    start.addEventListener("click", () => send({ type: "start" }));
    els.lobbyActions.append(start);
  }
  const leave = document.createElement("button");
  leave.type = "button";
  leave.className = "plaque";
  leave.textContent = "Leave";
  leave.addEventListener("click", () => send({ type: "leave" }));
  els.lobbyActions.append(leave);
  els.status.textContent = "Connected";
}

function renderGame() {
  const game = latestGame;
  const you = game.players.find((p) => p.id === game.youId);
  els.phaseHeader.textContent = phaseText(game);
  els.meta.textContent = `Turn ${game.turn} · Court ${game.deckCount} · Treasury ${game.treasury}${
    game.seed != null ? ` · Seed ${game.seed}` : ""
  }${game.twoPlayerStartingCoinRule ? " · 2-player starting-coin rule" : ""}`;

  els.players.replaceChildren(
    ...game.players.map((p) => {
      const li = document.createElement("li");
      if (p.id === game.youId) li.classList.add("you");
      if (!p.alive) li.classList.add("dead");
      const revealed = p.revealed.length ? p.revealed.join(", ") : "none";
      li.textContent = `${p.name}: ${p.coins} coins · face-down ${p.faceDownCount} · revealed ${revealed}${
        p.alive ? "" : " · eliminated/spectator"
      }`;
      return li;
    }),
  );

  els.yourCards.textContent = you?.influence?.length
    ? you.influence.join(", ")
    : you?.alive
      ? "(none)"
      : "You are spectating. Hidden cards stay hidden.";

  renderBattlefield(game, you);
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

function renderBattlefield(game, you) {
  const opponents = game.players.filter((p) => p.id !== game.youId);
  els.opponents.replaceChildren(...opponents.map((p) => renderSeat(game, p)));
  els.courtCount.textContent = String(game.deckCount);
  els.treasuryCount.textContent = String(game.treasury);
  renderCoinStack(els.treasuryCoins, game.treasury, 12);
  renderCoinStack(els.selfCoins, you?.coins ?? 0, 12);
  els.selfCoinCount.textContent = String(you?.coins ?? 0);
  renderHand(game, you);
  renderRevealed(els.selfRevealed, you?.revealed ?? []);
  renderInPlay(game);
  renderStack(game);
}

function renderSeat(game, player) {
  const seat = document.createElement("article");
  seat.className = "seat";
  if (!player.alive) seat.classList.add("is-dead");
  if (isActiveSeat(game, player.id)) seat.classList.add("is-active");
  seat.dataset.playerId = player.id;

  const plate = document.createElement("div");
  plate.className = "seat-plate seat-name";
  plate.textContent = player.name;
  seat.append(plate);

  const meta = document.createElement("p");
  meta.className = "seat-meta";
  meta.textContent = player.alive
    ? `${player.faceDownCount} influence`
    : "Eliminated";
  seat.append(meta);

  const coins = document.createElement("div");
  coins.className = "coin-stack";
  renderCoinStack(coins, player.coins, 8);
  seat.append(coins);

  const cards = document.createElement("div");
  cards.className = "opp-cards";
  for (let i = 0; i < player.faceDownCount; i++) {
    cards.append(faceDownCard("mini-card"));
  }
  seat.append(cards);

  const revealed = document.createElement("div");
  revealed.className = "revealed-row";
  renderRevealed(revealed, player.revealed);
  seat.append(revealed);

  if (pendingTargetAction) {
    const match = latestGame.legal.find(
      (choice) =>
        choice.type === "DeclareAction" &&
        choice.action.type === pendingTargetAction &&
        choice.action.targetId === player.id,
    );
    if (match) {
      seat.style.cursor = "pointer";
      seat.addEventListener("click", () => {
        pendingTargetAction = null;
        sendChoice(match);
      });
    }
  }
  return seat;
}

function isActiveSeat(game, playerId) {
  const phase = game.phase;
  if (phase.type === "AwaitingAction") return phase.playerId === playerId;
  if (phase.type === "AwaitingActionResponse") return phase.actorId === playerId;
  if (phase.type === "AwaitingBlockResponse") return phase.blockerId === playerId;
  if (phase.type === "AwaitingInfluenceLoss") return phase.playerId === playerId;
  if (phase.type === "AwaitingExchangeSelection") return phase.playerId === playerId;
  return false;
}

function renderHand(game, you) {
  const exchanging =
    game.phase.type === "AwaitingExchangeSelection" &&
    game.phase.playerId === game.youId &&
    Array.isArray(game.phase.pool);
  const losing =
    game.phase.type === "AwaitingInfluenceLoss" &&
    game.phase.playerId === game.youId;

  let cards = [];
  if (exchanging) {
    cards = game.phase.pool.map((character, index) => ({
      character,
      index,
      kind: "exchange",
    }));
    els.handCaption.textContent = `Exchange · keep ${game.phase.keepCount}`;
  } else if (you?.influence?.length) {
    cards = you.influence.map((character, index) => ({
      character,
      index,
      kind: losing ? "lose" : "hand",
    }));
    els.handCaption.textContent = losing
      ? "Choose influence to reveal"
      : "Your influence";
  } else {
    els.handCaption.textContent = you?.alive
      ? "Your influence"
      : "Spectating — hidden cards stay hidden";
  }

  const mid = (cards.length - 1) / 2;
  els.hand.replaceChildren(
    ...cards.map((card, i) => {
      const offset = i - mid;
      const wrap = document.createElement("button");
      wrap.type = "button";
      wrap.className = "hand-card";
      wrap.style.setProperty("--x", `${offset * 142}px`);
      wrap.style.setProperty("--y", `${Math.abs(offset) * 10}px`);
      wrap.style.setProperty("--r", `${offset * 8}deg`);
      wrap.style.zIndex = String(10 + i);
      wrap.append(faceUpCard(card.character, "compact"));
      markPreview(wrap, { kind: "role", character: card.character });

      if (card.kind === "lose") {
        wrap.classList.add("is-selectable");
        wrap.addEventListener("click", () => {
          const choice = game.legal.find(
            (c) => c.type === "LoseInfluence" && c.cardIndex === card.index,
          );
          if (choice) sendChoice(choice);
        });
      }
      if (card.kind === "exchange") {
        if (exchangeKeep.has(card.index)) wrap.classList.add("is-selectable", "is-lifted");
        wrap.addEventListener("click", () => {
          if (exchangeKeep.has(card.index)) exchangeKeep.delete(card.index);
          else if (exchangeKeep.size < game.phase.keepCount) exchangeKeep.add(card.index);
          renderGame();
        });
      }
      return wrap;
    }),
  );
}

function renderRevealed(container, revealed) {
  container.replaceChildren(
    ...revealed.map((character) => {
      const mini = document.createElement("button");
      mini.type = "button";
      mini.className = "mini-card";
      mini.append(faceUpCard(character, "mini"));
      markPreview(mini, { kind: "role", character });
      return mini;
    }),
  );
}

function renderInPlay(game) {
  const phase = game.phase;
  els.inPlay.replaceChildren();
  let action = null;
  let caption = "";
  if (phase.type === "AwaitingActionResponse" || phase.type === "AwaitingBlockResponse") {
    action = phase.action;
    caption = `${playerName(phase.actorId)} · ${ACTION_RULES[action.type].title}`;
  } else if (phase.type === "AwaitingAction") {
    caption = `${playerName(phase.playerId)} holds priority`;
  } else if (phase.type === "GameOver") {
    caption = `${playerName(phase.winnerId)} holds the court`;
  }
  if (action) {
    const claim = ACTION_RULES[action.type].claim;
    const node = claim
      ? faceUpCard(claim, "play")
      : actionPlaque(action);
    markPreview(node, claim ? { kind: "role", character: claim } : { kind: "action", action: action.type });
    els.inPlay.append(node);
  } else if (caption) {
    const p = document.createElement("p");
    p.className = "pile-label";
    p.textContent = caption;
    els.inPlay.append(p);
  }
}

function actionPlaque(action) {
  const rules = ACTION_RULES[action.type];
  const card = document.createElement("article");
  card.className = "court-card";
  card.tabIndex = 0;
  card.innerHTML = `
    <div class="card-title"><span>${rules.title}</span><span>${action.type === "Coup" ? "7" : action.type === "ForeignAid" ? "+2" : "+1"}</span></div>
    <div class="card-art" style="display:grid;place-items:center;background:#123526;color:#ecd48a;font-family:Cinzel,serif;">${rules.title}</div>
    <div class="card-type">${rules.typeLine}</div>
    <div class="card-rules"><p>${rules.action}</p><p>${rules.blocks}</p></div>
  `;
  return card;
}

function renderStack(game) {
  const items = buildStack(game);
  els.stack.replaceChildren(
    ...items.map((item, index) => {
      const li = document.createElement("li");
      li.className = "stack-item" + (index === 0 ? " is-current" : "");
      const num = document.createElement("div");
      num.className = "stack-num";
      num.textContent = String(items.length - index);
      const body = document.createElement("div");
      const title = document.createElement("h3");
      title.textContent = item.title;
      const detail = document.createElement("p");
      detail.textContent = item.detail;
      body.append(title, detail);
      li.append(num, body);
      if (item.preview) markPreview(li, item.preview);
      return li;
    }),
  );
}

function buildStack(game) {
  const phase = game.phase;
  const items = [];
  if (phase.type === "GameOver") {
    items.push({
      title: "Game over",
      detail: `${playerName(phase.winnerId)} wins. Seed ${game.seed}.`,
    });
    return items;
  }
  if (phase.type === "AwaitingInfluenceLoss") {
    items.push({
      title: "Lose influence",
      detail: `${playerName(phase.playerId)} must reveal ${phase.remaining} · ${phase.reason}`,
    });
  }
  if (phase.type === "AwaitingExchangeSelection") {
    items.push({
      title: "Exchange resolving",
      detail: `${playerName(phase.playerId)} draws 2 and returns 2.`,
      preview: { kind: "role", character: "Ambassador" },
    });
  }
  if (phase.type === "AwaitingBlockResponse") {
    items.push({
      title: "Challenge block",
      detail: `${playerName(phase.blockerId)} claims ${phase.claim}. Waiting: ${names(phase.waitingOn)}. Passed: ${names(phase.passed) || "none"}.`,
      preview: { kind: "role", character: phase.claim },
    });
    items.push({
      title: `Block · ${phase.claim}`,
      detail: `${playerName(phase.blockerId)} blocks ${phase.action.type}. ${ROLE_RULES[phase.claim].blocks}`,
      preview: { kind: "role", character: phase.claim },
    });
    items.push(actionStackItem(phase.actorId, phase.action));
  }
  if (phase.type === "AwaitingActionResponse") {
    if (phase.window === "challenge") {
      const claim = ACTION_RULES[phase.action.type].claim;
      items.push({
        title: "Challenge window",
        detail: `${claim} claim by ${playerName(phase.actorId)}. Waiting: ${names(phase.waitingOn)}. Passed: ${names(phase.passed) || "none"}.`,
        preview: claim ? { kind: "role", character: claim } : { kind: "action", action: phase.action.type },
      });
    } else {
      items.push({
        title: "Block window",
        detail: `${ACTION_RULES[phase.action.type].blocks} Waiting: ${names(phase.waitingOn)}. Passed: ${names(phase.passed) || "none"}.`,
        preview: { kind: "action", action: phase.action.type },
      });
    }
    items.push(actionStackItem(phase.actorId, phase.action));
  }
  if (phase.type === "AwaitingAction") {
    items.push({
      title: "Priority",
      detail: `${playerName(phase.playerId)} must declare an action.`,
    });
  }
  items.push({
    title: `Turn ${game.turn}`,
    detail: `Court ${game.deckCount} · Treasury ${game.treasury}`,
  });
  return items;
}

function actionStackItem(actorId, action) {
  const rules = ACTION_RULES[action.type];
  const target = action.targetId ? ` → ${playerName(action.targetId)}` : "";
  return {
    title: `${rules.title}${target}`,
    detail: `${playerName(actorId)} · ${rules.action} ${rules.blocks}`,
    preview: rules.claim
      ? { kind: "role", character: rules.claim }
      : { kind: "action", action: action.type },
  };
}

function names(ids) {
  return ids.map(playerName).join(", ");
}

function faceUpCard(character, size) {
  const rules = ROLE_RULES[character];
  const card = document.createElement("article");
  card.className = `court-card ${character.toLowerCase()}${size === "compact" || size === "mini" ? " is-compact" : ""}`;
  card.innerHTML = `
    <div class="card-title"><span>${rules.title}</span><span>${character === "Duke" ? "3" : character === "Assassin" ? "3" : ""}</span></div>
    <div class="card-art"><img src="${rules.art}" alt="" /></div>
    <div class="card-type">${rules.typeLine}</div>
    <div class="card-rules">
      <p>${rules.action}</p>
      <p>${rules.blocks}</p>
    </div>
  `;
  return card;
}

function faceDownCard(extraClass) {
  const wrap = document.createElement("button");
  wrap.type = "button";
  wrap.className = extraClass;
  wrap.setAttribute("aria-label", "Face-down influence");
  const img = document.createElement("img");
  img.src = "/art/card-back.svg";
  img.alt = "";
  img.className = "card-back-img";
  wrap.append(img);
  markPreview(wrap, { kind: "hidden" });
  return wrap;
}

function renderCoinStack(container, count, visibleMax) {
  container.replaceChildren();
  const visible = count <= 0 ? 0 : Math.max(1, Math.min(count, visibleMax));
  for (let i = 0; i < visible; i++) {
    const coin = document.createElement("span");
    coin.className = "coin";
    coin.style.bottom = `${i * 6}px`;
    coin.style.left = `calc(50% + ${((i % 3) - 1) * 1.5}px)`;
    container.append(coin);
  }
  const badge = document.createElement("span");
  badge.className = "coin-count-badge";
  badge.textContent = String(count);
  container.append(badge);
  container.style.height = `${28 + Math.max(visible, 1) * 6}px`;
}

function markPreview(node, spec) {
  node.dataset.preview = JSON.stringify(spec);
  node.tabIndex = node.tabIndex >= 0 ? node.tabIndex : 0;
}

function previewFromEvent(event) {
  const node = event.target instanceof Element ? event.target.closest("[data-preview]") : null;
  if (!node) {
    hidePreview();
    return;
  }
  try {
    showPreview(JSON.parse(node.dataset.preview), node);
  } catch {
    hidePreview();
  }
}

function placePreview(anchor) {
  const box = els.preview;
  const width = 276;
  const height = Math.min(box.getBoundingClientRect().height || 460, window.innerHeight - 84);
  if (!(anchor instanceof Element)) {
    box.style.left = "18px";
    box.style.top = "96px";
    return;
  }
  const rect = anchor.getBoundingClientRect();
  let left = rect.left - width - 16;
  let top = rect.top - 12;
  if (rect.top < 240) {
    left = 16;
    top = Math.max(250, rect.bottom + 10);
  } else {
    if (left < 12) left = Math.min(rect.right + 16, window.innerWidth - width - 12);
    if (left + width > window.innerWidth - 12) left = 12;
  }
  if (top + height > window.innerHeight - 12) top = window.innerHeight - height - 12;
  if (top < 72) top = 72;
  box.style.left = `${left}px`;
  box.style.top = `${top}px`;
}

function showPreview(spec, anchor) {
  els.preview.hidden = false;
  els.previewInner.replaceChildren();
  placePreview(anchor);
  if (spec.kind === "hidden") {
    const card = document.createElement("article");
    card.className = "court-card";
    card.innerHTML = `
      <div class="card-title"><span>Hidden influence</span><span></span></div>
      <div class="card-art"><img src="/art/card-back.svg" alt="" /></div>
      <div class="card-type">Face-down · role unknown</div>
      <div class="card-rules">
        <p>This card stays hidden until its owner loses influence or the game ends.</p>
        <p>You may still challenge a claim, but you cannot see this role.</p>
      </div>
    `;
    els.previewInner.append(card);
    placePreview(anchor);
    return;
  }
  const rules = spec.kind === "role" ? ROLE_RULES[spec.character] : ACTION_RULES[spec.action];
  const card = document.createElement("article");
  card.className = `court-card ${spec.kind === "role" ? spec.character.toLowerCase() : ""}`;
  const art = spec.kind === "role"
    ? `<img src="${ROLE_RULES[spec.character].art}" alt="" />`
    : `<div style="display:grid;place-items:center;height:100%;background:#123526;color:#ecd48a;font-family:Cinzel,serif;">${rules.title}</div>`;
  card.innerHTML = `
    <div class="card-title"><span>${rules.title}</span><span></span></div>
    <div class="card-art">${art}</div>
    <div class="card-type">${rules.typeLine}</div>
    <div class="card-rules">
      <p><strong>Ability.</strong> ${rules.action}</p>
      <p><strong>Block rules.</strong> ${rules.blocks} ${rules.cannot}</p>
      <p><strong>Challenge.</strong> ${rules.challenge}</p>
    </div>
  `;
  els.previewInner.append(card);
  placePreview(anchor);
}

function hidePreview() {
  els.preview.hidden = true;
}

function renderChoices(game) {
  els.choices.replaceChildren();
  els.priorityRail.replaceChildren();
  els.exchange.hidden = true;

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
        button.className = "plaque";
        button.textContent = `${index + 1}. ${character}${exchangeKeep.has(index) ? " [keep]" : ""}`;
        button.setAttribute("aria-pressed", exchangeKeep.has(index) ? "true" : "false");
        button.addEventListener("click", () => {
          if (exchangeKeep.has(index)) exchangeKeep.delete(index);
          else if (exchangeKeep.size < game.phase.keepCount) exchangeKeep.add(index);
          renderGame();
        });
        return button;
      }),
    );
    return;
  }

  exchangeKeep = new Set();

  const targeted = new Set(["Coup", "Assassinate", "Steal"]);
  const seenTargeted = new Set();

  game.legal.forEach((choice, index) => {
    if (choice.type === "DeclareAction" && targeted.has(choice.action.type)) {
      if (seenTargeted.has(choice.action.type)) return;
      seenTargeted.add(choice.action.type);
      const button = plaqueButton(choice.action.type, () => {
        pendingTargetAction = choice.action.type;
        renderGame();
      });
      if (choice.action.type === "Coup") button.classList.add("plaque-danger");
      els.choices.append(button);
      return;
    }
    const button = plaqueButton(choice.label, () => sendChoice(choice));
    if (choice.type === "Challenge") button.classList.add("plaque-danger");
    if (choice.type === "Pass" || choice.type === "Challenge" || choice.type === "Block") {
      els.priorityRail.append(button);
    } else {
      els.choices.append(button);
    }
  });

  if (pendingTargetAction) {
    const row = document.createElement("div");
    row.className = "target-row";
    const hint = document.createElement("span");
    hint.className = "help";
    hint.textContent = `Choose a target for ${pendingTargetAction}`;
    row.append(hint);
    game.legal
      .filter(
        (choice) =>
          choice.type === "DeclareAction" &&
          choice.action.type === pendingTargetAction,
      )
      .forEach((choice) => {
        row.append(
          plaqueButton(playerName(choice.action.targetId), () => {
            pendingTargetAction = null;
            sendChoice(choice);
          }),
        );
      });
    const cancel = plaqueButton("Cancel", () => {
      pendingTargetAction = null;
      renderGame();
    });
    row.append(cancel);
    els.choices.append(row);
  }

  if (game.legal.length === 0 && game.phase.type !== "GameOver") {
    const wait = document.createElement("p");
    wait.className = "help";
    wait.textContent = "Waiting for other players.";
    els.choices.append(wait);
  }
}

function plaqueButton(label, onClick) {
  const button = document.createElement("button");
  button.type = "button";
  button.className = "plaque";
  button.textContent = label;
  button.addEventListener("click", onClick);
  return button;
}

function sendChoice(choice) {
  pendingTargetAction = null;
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

document.getElementById("battlefield")?.addEventListener("pointerover", previewFromEvent);
document.getElementById("battlefield")?.addEventListener("focusin", previewFromEvent);
document.getElementById("battlefield")?.addEventListener("pointerleave", hidePreview);
document.getElementById("battlefield")?.addEventListener("focusout", (event) => {
  if (!event.currentTarget.contains(event.relatedTarget)) hidePreview();
});

connect();
render();
