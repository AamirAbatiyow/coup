const STORAGE_KEY = "coup.session";
const MUTE_KEY = "coup.muted";

const ROLE_INFO = {
  Duke: "Tax +3 · blocks Foreign Aid",
  Assassin: "Kill, cost 3",
  Captain: "Steal 2 · blocks Steal",
  Ambassador: "Exchange · blocks Steal",
  Contessa: "Blocks Assassinate",
};

const ACTION_META = {
  Income: { key: "I", title: "Income", sub: "+1 coin", cls: "income" },
  ForeignAid: { key: "F", title: "Foreign Aid", sub: "+2 coins", cls: "foreignaid" },
  Coup: { key: "U", title: "Coup", sub: "7 coins", cls: "coup" },
  Tax: { key: "T", title: "Tax", sub: "Duke +3", cls: "tax" },
  Assassinate: { key: "A", title: "Assassinate", sub: "Assassin · 3", cls: "assassinate" },
  Steal: { key: "S", title: "Steal", sub: "Captain · 2", cls: "steal" },
  Exchange: { key: "X", title: "Exchange", sub: "Ambassador", cls: "exchange" },
};

const els = {
  status: document.getElementById("status"),
  topMeta: document.getElementById("top-meta"),
  banner: document.getElementById("banner"),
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
  opponents: document.getElementById("opponents"),
  courtStrip: document.getElementById("court-strip"),
  youPanel: document.getElementById("you-panel"),
  prompt: document.getElementById("prompt"),
  choices: document.getElementById("choices"),
  exchange: document.getElementById("exchange"),
  exchangePool: document.getElementById("exchange-pool"),
  exchangeConfirm: document.getElementById("exchange-confirm"),
  exchangeHelp: document.getElementById("exchange-help"),
  feed: document.getElementById("feed"),
  rematch: document.getElementById("rematch"),
  mute: document.getElementById("mute"),
  leaveTop: document.getElementById("leave-top"),
};

let ws;
let session = loadSession();
let latestLobby = null;
let latestGame = null;
let exchangeKeep = new Set();
let pendingTargetAction = null;
let muted = localStorage.getItem(MUTE_KEY) === "1";
let audioCtx = null;
let lastExchangeKey = "";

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

function setMuted(next) {
  muted = next;
  localStorage.setItem(MUTE_KEY, muted ? "1" : "0");
  els.mute.textContent = muted ? "Sound off" : "Sound on";
}

function clickSound() {
  if (muted) return;
  try {
    audioCtx = audioCtx || new AudioContext();
    const t = audioCtx.currentTime;
    const osc = audioCtx.createOscillator();
    const gain = audioCtx.createGain();
    osc.type = "square";
    osc.frequency.setValueAtTime(190, t);
    gain.gain.setValueAtTime(0.025, t);
    gain.gain.exponentialRampToValueAtTime(0.0001, t + 0.03);
    osc.connect(gain);
    gain.connect(audioCtx.destination);
    osc.start(t);
    osc.stop(t + 0.035);
  } catch {
    // Audio is optional.
  }
}

function showError(message) {
  els.homeError.hidden = !message;
  els.homeError.textContent = message || "";
  els.banner.hidden = !message;
  els.banner.textContent = message || "";
}

function setStatus(text, kind) {
  els.status.textContent = text;
  els.status.className = `status-line${kind ? ` ${kind}` : ""}`;
}

function connect() {
  const proto = location.protocol === "https:" ? "wss" : "ws";
  ws = new WebSocket(`${proto}://${location.host}/ws`);
  ws.addEventListener("open", () => {
    setStatus("Connected", "ok");
    if (session?.room && session?.token) {
      send({ type: "reconnect", room: session.room, token: session.token });
    }
  });
  ws.addEventListener("message", (event) => {
    const message = JSON.parse(event.data);
    onMessage(message);
  });
  ws.addEventListener("close", () => {
    setStatus("Disconnected. Retrying…", "bad");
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
    els.banner.hidden = true;
    history.replaceState(null, "", `/?room=${message.room}`);
    return;
  }
  if (message.type === "left") {
    saveSession(null);
    latestLobby = null;
    latestGame = null;
    pendingTargetAction = null;
    history.replaceState(null, "", "/");
    render();
    return;
  }
  if (message.type === "lobby") {
    latestLobby = message.lobby;
    latestGame = null;
    pendingTargetAction = null;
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

function seatInfo(id) {
  return latestLobby?.seats.find((s) => s.id === id) || null;
}

function phaseText(game) {
  const phase = game.phase;
  switch (phase.type) {
    case "AwaitingAction":
      return `${playerName(phase.playerId)} to act`;
    case "AwaitingActionResponse":
      return phase.window === "challenge"
        ? `Challenge: ${describeAction(phase.action)} by ${playerName(phase.actorId)}`
        : `Block: ${describeAction(phase.action)} by ${playerName(phase.actorId)}`;
    case "AwaitingBlockResponse":
      return `${playerName(phase.blockerId)} blocks with ${phase.claim}`;
    case "AwaitingInfluenceLoss":
      return `${playerName(phase.playerId)} loses influence`;
    case "AwaitingExchangeSelection":
      return `${playerName(phase.playerId)} exchanging`;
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

function render() {
  const inRoom = Boolean(latestLobby);
  const inGame = Boolean(latestGame);
  els.home.hidden = inRoom;
  els.lobby.hidden = !inRoom || inGame;
  els.game.hidden = !inGame;
  els.leaveTop.hidden = !inRoom;

  if (!inRoom) {
    els.topMeta.replaceChildren(els.status);
    if (ws?.readyState === WebSocket.OPEN) setStatus("Connected", "ok");
    return;
  }

  if (!inGame) {
    renderLobby();
    return;
  }
  renderGame();
}

function renderTopGame(game) {
  const bits = [
    el("span", { className: "mono", text: latestLobby?.room || "" }),
    el("span", { text: `Turn ${game.turn}` }),
    el("span", { text: `Court ${game.deckCount}` }),
    el("span", { text: `Treasury ${game.treasury}` }),
  ];
  if (game.seed != null) bits.push(el("span", { className: "mono", text: `Seed ${game.seed}` }));
  els.topMeta.replaceChildren(els.status, ...bits);
}

function renderLobby() {
  const lobby = latestLobby;
  els.lobbyCode.textContent = lobby.room;
  const inviteUrl = `${location.origin}${lobby.invitePath}`;
  els.invite.href = inviteUrl;
  els.invite.textContent = inviteUrl;
  els.lobbyNote.textContent = lobby.twoPlayerNote;
  els.topMeta.replaceChildren(
    els.status,
    el("span", { className: "mono", text: lobby.room }),
    el("span", { text: `${lobby.seats.length} seated` }),
  );

  els.seatList.replaceChildren(
    ...lobby.seats.map((seat, index) => {
      const tr = document.createElement("tr");
      const tags = [];
      if (seat.host) tags.push("host");
      if (seat.bot) tags.push("bot");
      if (!seat.connected && !seat.bot) tags.push("disconnected");
      if (seat.id === lobby.youId) tags.push("you");
      tr.append(
        td(String(index + 1)),
        td(seat.name),
        td(tags.join(" · ") || "player"),
      );
      const action = document.createElement("td");
      if (seat.bot && lobby.youId === lobby.hostId) {
        const remove = document.createElement("button");
        remove.type = "button";
        remove.textContent = "Remove";
        remove.addEventListener("click", () => {
          clickSound();
          send({ type: "removeBot", botId: seat.id });
        });
        action.append(remove);
      }
      tr.append(action);
      return tr;
    }),
  );

  els.lobbyActions.replaceChildren();
  if (lobby.youId === lobby.hostId) {
    const addBot = document.createElement("button");
    addBot.type = "button";
    addBot.id = "add-bot";
    addBot.textContent = "Add Bot";
    addBot.addEventListener("click", () => {
      clickSound();
      send({ type: "addBot" });
    });
    els.lobbyActions.append(addBot);

    const start = document.createElement("button");
    start.type = "button";
    start.id = "start-game";
    start.className = "primary";
    start.textContent = "Start game";
    start.disabled = !lobby.canStart;
    start.addEventListener("click", () => {
      clickSound();
      send({ type: "start" });
    });
    els.lobbyActions.append(start);
  }
  const leave = document.createElement("button");
  leave.type = "button";
  leave.textContent = "Leave";
  leave.addEventListener("click", () => send({ type: "leave" }));
  els.lobbyActions.append(leave);
  setStatus("Connected", "ok");
}

function renderGame() {
  const game = latestGame;
  const you = game.players.find((p) => p.id === game.youId);
  const acting = new Set(actingIds(game));
  renderTopGame(game);
  els.phaseHeader.textContent = phaseText(game);
  if (game.twoPlayerStartingCoinRule) {
    els.meta.hidden = false;
    els.meta.textContent = "2-player starting-coin rule";
  } else {
    els.meta.hidden = true;
    els.meta.textContent = "";
  }

  const opponents = game.players.filter((p) => p.id !== game.youId);
  els.opponents.replaceChildren(
    ...opponents.map((p) => renderSeat(p, game, acting, false)),
  );

  els.courtStrip.replaceChildren(
    metaBit("Court", String(game.deckCount)),
    metaBit("Treasury", String(game.treasury)),
    metaBit("Turn", String(game.turn)),
  );

  els.youPanel.replaceChildren();
  els.youPanel.className = "you-panel";
  if (you) {
    els.youPanel.append(renderSeat(you, game, acting, true));
  } else {
    els.youPanel.append(el("p", { text: "Spectating. Hidden cards stay hidden." }));
  }

  renderChoices(game);
  els.feed.replaceChildren(
    ...game.events.map((event) => {
      const li = document.createElement("li");
      li.append(
        el("span", { className: "n", text: String(event.t + 1) }),
        el("span", { text: event.text }),
      );
      return li;
    }),
  );
  els.feed.scrollTop = els.feed.scrollHeight;
  els.rematch.hidden = game.phase.type !== "GameOver";
  setStatus("Connected", "ok");
}

function renderSeat(player, game, acting, isYou) {
  const seat = document.createElement("div");
  seat.className = isYou ? "seat you-seat" : "seat";
  seat.dataset.playerId = player.id;
  const yourDecision = acting.has(player.id) && player.id === game.youId;
  const theirTurn =
    game.phase.type === "AwaitingAction" && game.phase.playerId === player.id;
  if (yourDecision || theirTurn) seat.classList.add("acting");
  else if (acting.has(player.id)) seat.classList.add("waiting");
  if (!player.alive) seat.classList.add("dead");
  const targetChoice = !isYou ? pendingTargetChoice(game, player.id) : null;
  if (targetChoice) {
    seat.classList.add("targetable");
    seat.addEventListener("click", () => {
      clickSound();
      sendChoice(targetChoice);
    });
  }
  const head = el("div", { className: "seat-head" });
  head.append(pip(), whoBlock(player, game, isYou), coinBlock(player));
  seat.append(head, isYou ? youCards(player, game) : opponentCards(player));
  return seat;
}

function pendingTargetChoice(game, playerId) {
  if (!pendingTargetAction) return null;
  return game.legal.find(
    (choice) =>
      choice.type === "DeclareAction" &&
      choice.action.type === pendingTargetAction &&
      choice.action.targetId === playerId,
  );
}

function pip() {
  return el("span", { className: "turn-pip" });
}

function whoBlock(player, game, isYou) {
  const wrap = el("div", { className: "who" });
  wrap.append(el("div", { className: "name", text: player.name }));
  const tags = [];
  if (isYou) tags.push("you");
  const seat = seatInfo(player.id);
  if (seat?.bot) tags.push("bot");
  if (seat && !seat.connected && !seat.bot) tags.push("disconnected");
  if (!player.alive) tags.push(isYou ? "out · spectating" : "out");
  if (game.phase.type === "AwaitingActionResponse" && game.phase.passed?.includes(player.id)) {
    tags.push("passed");
  }
  if (game.phase.type === "AwaitingBlockResponse" && game.phase.passed?.includes(player.id)) {
    tags.push("passed");
  }
  if (
    (game.phase.type === "AwaitingActionResponse" ||
      game.phase.type === "AwaitingBlockResponse") &&
    game.phase.waitingOn?.includes(player.id)
  ) {
    tags.push("to respond");
  }
  wrap.append(el("div", { className: "tags", text: tags.join(" · ") || " " }));
  return wrap;
}

function coinBlock(player) {
  const wrap = el("div", { className: "coins" });
  wrap.append(document.createTextNode(String(player.coins)));
  wrap.append(el("span", { text: " coins" }));
  return wrap;
}

function opponentCards(player) {
  const wrap = el("div", { className: "cards" });
  for (let i = 0; i < player.faceDownCount; i++) {
    wrap.append(cardBack());
  }
  for (const character of player.revealed) {
    wrap.append(faceCard(character, { lost: true, compact: true }));
  }
  return wrap;
}

function youCards(you, game) {
  const wrap = el("div", { className: "cards" });
  const loseChoices = game.legal.filter((c) => c.type === "LoseInfluence");
  if (you.influence?.length) {
    you.influence.forEach((character, index) => {
      const lose = loseChoices.find((c) => c.cardIndex === index);
      const card = faceCard(character, { selectable: Boolean(lose) });
      if (lose) {
        card.querySelector(".card-ability").textContent = "Click to reveal";
        card.addEventListener("click", () => {
          clickSound();
          sendChoice(lose);
        });
      }
      wrap.append(card);
    });
  }
  for (const character of you.revealed) {
    wrap.append(faceCard(character, { lost: true }));
  }
  return wrap;
}

function cardBack() {
  const card = el("div", { className: "card back" });
  card.setAttribute("aria-label", "Face-down influence");
  card.append(el("span", { className: "card-back-label", text: "COUP" }));
  return card;
}

function faceCard(character, opts = {}) {
  const card = document.createElement(opts.selectable || opts.keepable ? "button" : "div");
  if (card.tagName === "BUTTON") card.type = "button";
  card.className = `card ${character.toLowerCase()}${opts.lost ? " lost" : ""}${
    opts.selectable ? " selectable" : ""
  }${opts.keepable ? " keepable" : ""}${opts.kept ? " kept" : ""}`;
  card.append(el("span", { className: "card-bar" }));
  card.append(el("span", { className: "card-role", text: character }));
  card.append(
    el("span", {
      className: "card-ability",
      text: opts.lost ? "Revealed" : ROLE_INFO[character],
    }),
  );
  return card;
}

function renderChoices(game) {
  els.choices.replaceChildren();
  els.exchange.hidden = true;

  const exchangeKey =
    game.phase.type === "AwaitingExchangeSelection"
      ? `${game.phase.playerId}:${(game.phase.pool || []).join(",")}`
      : "";
  if (exchangeKey !== lastExchangeKey) {
    exchangeKeep = new Set();
    lastExchangeKey = exchangeKey;
  }

  if (
    game.phase.type === "AwaitingExchangeSelection" &&
    game.phase.playerId === game.youId &&
    game.phase.pool
  ) {
    pendingTargetAction = null;
    els.prompt.textContent = `Exchange: keep ${game.phase.keepCount} card${
      game.phase.keepCount === 1 ? "" : "s"
    }.`;
    els.exchange.hidden = false;
    els.exchangeHelp.textContent = `Keep exactly ${game.phase.keepCount}. Click a card to toggle.`;
    els.exchangePool.replaceChildren(
      ...game.phase.pool.map((character, index) => {
        const card = faceCard(character, {
          keepable: true,
          kept: exchangeKeep.has(index),
        });
        card.addEventListener("click", () => {
          clickSound();
          if (exchangeKeep.has(index)) exchangeKeep.delete(index);
          else if (exchangeKeep.size < game.phase.keepCount) exchangeKeep.add(index);
          renderChoices(game);
        });
        return card;
      }),
    );
    els.exchangeConfirm.disabled = exchangeKeep.size !== game.phase.keepCount;
    return;
  }

  if (game.phase.type === "GameOver") {
    pendingTargetAction = null;
    els.prompt.textContent = `${playerName(game.phase.winnerId)} wins.`;
    return;
  }

  if (game.legal.length === 0) {
    pendingTargetAction = null;
    els.prompt.textContent = waitPrompt(game);
    return;
  }

  els.prompt.textContent = actionPrompt(game);

  const declare = game.legal.filter((c) => c.type === "DeclareAction");
  if (declare.length) {
    renderDeclareChoices(game, declare);
    return;
  }

  game.legal.forEach((choice, index) => {
    els.choices.append(choiceButton(choice, index));
  });
}

function waitPrompt(game) {
  const phase = game.phase;
  if (phase.type === "AwaitingAction") return `Waiting for ${playerName(phase.playerId)}.`;
  if (phase.type === "AwaitingActionResponse") {
    const waiting = phase.waitingOn.map(playerName).join(", ");
    return `Waiting on ${waiting}.`;
  }
  if (phase.type === "AwaitingBlockResponse") {
    return `Waiting on ${phase.waitingOn.map(playerName).join(", ")}.`;
  }
  if (phase.type === "AwaitingInfluenceLoss") {
    return `${playerName(phase.playerId)} must reveal a card.`;
  }
  if (phase.type === "AwaitingExchangeSelection") {
    return `${playerName(phase.playerId)} is exchanging.`;
  }
  return "Waiting.";
}

function actionPrompt(game) {
  const phase = game.phase;
  if (phase.type === "AwaitingAction") {
    if (pendingTargetAction) return `Choose a target for ${pendingTargetAction}. Esc to cancel.`;
    return "Your action.";
  }
  if (phase.type === "AwaitingActionResponse") {
    return phase.window === "challenge"
      ? `${playerName(phase.actorId)} claims ${describeAction(phase.action)}. Challenge or pass.`
      : `${playerName(phase.actorId)} used ${describeAction(phase.action)}. Block or pass.`;
  }
  if (phase.type === "AwaitingBlockResponse") {
    return `${playerName(phase.blockerId)} blocks with ${phase.claim}. Challenge or pass.`;
  }
  if (phase.type === "AwaitingInfluenceLoss") {
    return "Choose a card to reveal.";
  }
  return phaseText(game);
}

function renderDeclareChoices(game, declare) {
  const byType = new Map();
  for (const choice of declare) {
    const type = choice.action.type;
    if (!byType.has(type)) byType.set(type, []);
    byType.get(type).push(choice);
  }

  if (pendingTargetAction && !byType.has(pendingTargetAction)) {
    pendingTargetAction = null;
  }

  for (const [type, choices] of byType) {
    const meta = ACTION_META[type];
    const group = el("div", { className: "action-group" });
    const targeted = choices.some((c) => c.action.targetId);
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = `act ${meta.cls}`;
    btn.append(el("span", { className: "k", text: meta.key }));
    btn.append(el("span", { className: "label", text: meta.title }));
    btn.append(el("span", { className: "sub", text: meta.sub }));
    btn.addEventListener("click", () => {
      clickSound();
      if (!targeted) {
        sendChoice(choices[0]);
        return;
      }
      pendingTargetAction = pendingTargetAction === type ? null : type;
      renderGame();
    });
    group.append(btn);
    if (targeted && pendingTargetAction === type) {
      choices.forEach((choice, i) => {
        const target = document.createElement("button");
        target.type = "button";
        target.className = "target-btn";
        target.textContent = `${i + 1} ${playerName(choice.action.targetId)}`;
        target.addEventListener("click", () => {
          clickSound();
          sendChoice(choice);
        });
        group.append(target);
      });
    }
    els.choices.append(group);
  }
}

function choiceButton(choice, index) {
  const button = document.createElement("button");
  button.type = "button";
  const cls =
    choice.type === "Challenge"
      ? "challenge"
      : choice.type === "Pass"
        ? "pass"
        : choice.type === "Block"
          ? "block"
          : choice.type === "LoseInfluence"
            ? choice.character.toLowerCase()
            : "";
  button.className = `act ${cls}`.trim();
  const key =
    choice.type === "Challenge"
      ? "C"
      : choice.type === "Pass"
        ? "P"
        : choice.type === "Block"
          ? "B"
          : String(index + 1);
  button.append(el("span", { className: "k", text: key }));
  button.append(el("span", { className: "label", text: choice.label }));
  button.addEventListener("click", () => {
    clickSound();
    sendChoice(choice);
  });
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
  clickSound();
  send({
    type: "command",
    command: { type: "Exchange", keepIndices: [...exchangeKeep].sort((a, b) => a - b) },
  });
}

function findDeclare(type) {
  return latestGame?.legal.filter(
    (c) => c.type === "DeclareAction" && c.action.type === type,
  );
}

function el(tag, opts = {}) {
  const node = document.createElement(tag);
  if (opts.className) node.className = opts.className;
  if (opts.text != null) node.textContent = opts.text;
  return node;
}

function td(text) {
  return el("td", { text });
}

function metaBit(label, value) {
  const span = document.createElement("span");
  span.append(document.createTextNode(`${label} `));
  span.append(el("strong", { text: value }));
  return span;
}

document.getElementById("create").addEventListener("click", () => {
  clickSound();
  send({ type: "create", name: els.name.value });
});
document.getElementById("join").addEventListener("click", () => {
  clickSound();
  send({ type: "join", room: els.room.value, name: els.name.value });
});
document.getElementById("copy-invite").addEventListener("click", async () => {
  if (!latestLobby) return;
  await navigator.clipboard.writeText(`${location.origin}${latestLobby.invitePath}`);
});
  document.getElementById("leave").addEventListener("click", () => send({ type: "leave" }));
  els.leaveTop.addEventListener("click", () => send({ type: "leave" }));
els.rematch.addEventListener("click", () => send({ type: "rematch" }));
els.exchangeConfirm.addEventListener("click", confirmExchange);
els.mute.addEventListener("click", () => setMuted(!muted));

document.addEventListener("keydown", (event) => {
  if (event.target instanceof HTMLInputElement) return;
  const key = event.key.toLowerCase();
  if (key === "m") {
    setMuted(!muted);
    return;
  }
  if (!latestGame) return;
  if (key === "escape") {
    pendingTargetAction = null;
    renderGame();
    return;
  }
  if (latestGame.phase.type === "AwaitingExchangeSelection") {
    if (key >= "1" && key <= "9") {
      const index = Number(key) - 1;
      const pool = latestGame.phase.pool || [];
      if (index < pool.length) {
        if (exchangeKeep.has(index)) exchangeKeep.delete(index);
        else if (exchangeKeep.size < latestGame.phase.keepCount) exchangeKeep.add(index);
        renderChoices(latestGame);
      }
      return;
    }
    if (key === "enter") confirmExchange();
    return;
  }
  if (pendingTargetAction && key >= "1" && key <= "9") {
    const targets = findDeclare(pendingTargetAction) || [];
    const choice = targets[Number(key) - 1];
    if (choice) sendChoice(choice);
    return;
  }
  if (key >= "1" && key <= "9") {
    const choice = latestGame.legal[Number(key) - 1];
    if (choice) sendChoice(choice);
    return;
  }
  const actionKeys = {
    i: "Income",
    f: "ForeignAid",
    t: "Tax",
    x: "Exchange",
    u: "Coup",
    a: "Assassinate",
    s: "Steal",
  };
  if (actionKeys[key]) {
    const choices = findDeclare(actionKeys[key]) || [];
    if (choices.length === 1 && !choices[0].action.targetId) {
      sendChoice(choices[0]);
      return;
    }
    if (choices.length) {
      pendingTargetAction = actionKeys[key];
      renderGame();
    }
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

setMuted(muted);
connect();
render();
