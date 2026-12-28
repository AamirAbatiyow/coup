import {
  avatarSvg,
  cardBackHtml,
  cardFaceHtml,
  CHARACTERS,
  coinSvg,
  hueFor,
  preloadArt,
} from "./cards.js";
import { isMuted, play, setMuted, unlockAudio } from "./audio.js";

const STORAGE_KEY = "coup.session";
const ACTION_ORDER = [
  "Income",
  "ForeignAid",
  "Coup",
  "Tax",
  "Assassinate",
  "Steal",
  "Exchange",
];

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
  lobbySeats: document.getElementById("lobby-seats"),
  lobbyActions: document.getElementById("lobby-actions"),
  roomChip: document.getElementById("room-chip"),
  turnChip: document.getElementById("turn-chip"),
  leaveTop: document.getElementById("leave-top"),
  phaseHeader: document.getElementById("phase-header"),
  phaseKicker: document.getElementById("phase-kicker"),
  meta: document.getElementById("meta"),
  opponents: document.getElementById("opponents"),
  courtStack: document.getElementById("court-stack"),
  courtCount: document.getElementById("court-count"),
  treasuryWell: document.getElementById("treasury-well"),
  treasuryCount: document.getElementById("treasury-count"),
  selfAvatar: document.getElementById("self-avatar"),
  selfName: document.getElementById("self-name"),
  selfCoins: document.getElementById("self-coins"),
  selfCoinIcon: document.getElementById("self-coin-icon"),
  selfRevealed: document.getElementById("self-revealed"),
  hand: document.getElementById("hand"),
  actionTray: document.getElementById("action-tray"),
  targetHint: document.getElementById("target-hint"),
  handPrompt: document.getElementById("hand-prompt"),
  stackRail: document.getElementById("stack-rail"),
  stackChain: document.getElementById("stack-chain"),
  stackList: document.getElementById("stack-list"),
  stackActions: document.getElementById("stack-actions"),
  exchange: document.getElementById("exchange"),
  exchangePrompt: document.getElementById("exchange-prompt"),
  exchangePool: document.getElementById("exchange-pool"),
  exchangeConfirm: document.getElementById("exchange-confirm"),
  feed: document.getElementById("feed"),
  logToggle: document.getElementById("log-toggle"),
  rematch: document.getElementById("rematch"),
  gameOver: document.getElementById("game-over"),
  winnerLine: document.getElementById("winner-line"),
  seedLine: document.getElementById("seed-line"),
  phasePass: document.getElementById("phase-pass"),
  mute: document.getElementById("mute"),
  rulesOpen: document.getElementById("rules-open"),
  rulesModal: document.getElementById("rules-modal"),
  rulesClose: document.getElementById("rules-close"),
  rulesRoles: document.getElementById("rules-roles"),
  copyCode: document.getElementById("copy-code"),
  targetArc: document.getElementById("target-arc"),
  targetArcPath: document.getElementById("target-arc-path"),
  targetArcHead: document.getElementById("target-arc-head"),
};

let ws;
let session = loadSession();
let latestLobby = null;
let latestGame = null;
let prevGame = null;
let exchangeKeep = new Set();
let targeting = null;
let aimedId = null;
let logOpen = false;
let dealtOnce = false;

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
    prevGame = null;
    targeting = null;
    dealtOnce = false;
    history.replaceState(null, "", "/");
    render();
    return;
  }
  if (message.type === "lobby") {
    latestLobby = message.lobby;
    latestGame = null;
    targeting = null;
    dealtOnce = false;
    render();
    return;
  }
  if (message.type === "state") {
    prevGame = latestGame;
    latestLobby = message.lobby;
    latestGame = message.game;
    if (targeting && latestGame.phase.type !== "AwaitingAction") {
      targeting = null;
      aimedId = null;
    }
    cueFromState(prevGame, latestGame);
    render();
  }
}

function cueFromState(prev, next) {
  if (!next) return;
  if (!prev) {
    play("deal");
    return;
  }
  const you = next.players.find((p) => p.id === next.youId);
  const prevYou = prev.players.find((p) => p.id === prev.youId);
  if (you && prevYou && you.coins !== prevYou.coins) play("clink");
  const last = next.events[next.events.length - 1]?.text || "";
  if (next.events.length > prev.events.length) {
    if (/\bCoup\b|\bAssassinate/.test(last)) play("thump");
  }
  if (
    next.phase.type !== prev.phase.type ||
    next.phase.window !== prev.phase.window
  ) {
    if (
      next.phase.type === "AwaitingActionResponse" ||
      next.phase.type === "AwaitingBlockResponse"
    ) {
      play("chime");
    }
  }
  if (next.phase.type === "GameOver" && prev.phase.type !== "GameOver") {
    play("fanfare");
  }
}

function playerName(id) {
  return (
    latestGame?.players.find((p) => p.id === id)?.name ||
    latestLobby?.seats.find((s) => s.id === id)?.name ||
    id
  );
}

function actionClaim(action) {
  switch (action.type) {
    case "Tax":
      return "Duke";
    case "Assassinate":
      return "Assassin";
    case "Steal":
      return "Captain";
    case "Exchange":
      return "Ambassador";
    default:
      return null;
  }
}

function describeAction(action) {
  const claim = actionClaim(action);
  const target = action.targetId ? ` → ${playerName(action.targetId)}` : "";
  const claimBit = claim ? ` (${claim})` : "";
  return `${labelAction(action.type)}${claimBit}${target}`;
}

function labelAction(type) {
  if (type === "ForeignAid") return "Foreign Aid";
  return type;
}

function phaseText(game) {
  const phase = game.phase;
  switch (phase.type) {
    case "AwaitingAction":
      return `${playerName(phase.playerId)} to act`;
    case "AwaitingActionResponse":
      return phase.window === "challenge"
        ? `Challenge window · ${describeAction(phase.action)}`
        : `Block window · ${describeAction(phase.action)}`;
    case "AwaitingBlockResponse":
      return `${playerName(phase.blockerId)} blocks with ${phase.claim}`;
    case "AwaitingInfluenceLoss":
      return `${playerName(phase.playerId)} must lose influence`;
    case "AwaitingExchangeSelection":
      return `${playerName(phase.playerId)} is exchanging`;
    case "GameOver":
      return `${playerName(phase.winnerId)} wins`;
    default:
      return phase.type;
  }
}

function phaseKicker(game) {
  switch (game.phase.type) {
    case "AwaitingAction":
      return "Action";
    case "AwaitingActionResponse":
      return game.phase.window === "challenge" ? "Challenge" : "Block";
    case "AwaitingBlockResponse":
      return "Challenge block";
    case "AwaitingInfluenceLoss":
      return "Influence";
    case "AwaitingExchangeSelection":
      return "Exchange";
    case "GameOver":
      return "Complete";
    default:
      return "Phase";
  }
}

function renderMute() {
  const muted = isMuted();
  els.mute.textContent = muted ? "Muted" : "Sound";
  els.mute.setAttribute("aria-pressed", muted ? "true" : "false");
}

function render() {
  const inRoom = Boolean(latestLobby);
  const inGame = Boolean(latestGame);
  els.home.hidden = inRoom;
  els.lobby.hidden = !inRoom || inGame;
  els.game.hidden = !inGame;
  els.leaveTop.hidden = !inRoom;
  els.roomChip.hidden = !inRoom;
  els.turnChip.hidden = !inGame;
  document.body.classList.toggle("in-game", inGame);
  renderMute();

  if (!inRoom) {
    els.status.textContent =
      ws?.readyState === WebSocket.OPEN ? "Connected" : els.status.textContent;
    hideArc();
    return;
  }

  els.roomChip.textContent = `Room ${latestLobby.room}`;

  if (!inGame) {
    renderLobby();
    hideArc();
    return;
  }
  renderGame();
}

function fillAvatar(node, id, name) {
  node.innerHTML = avatarSvg(name, hueFor(id));
}

function makeCard({ character, faceDown, extraClass, onClick, pressed, compact, dealing }) {
  const btn = document.createElement(onClick ? "button" : "div");
  if (onClick) btn.type = "button";
  btn.className = `card${extraClass ? ` ${extraClass}` : ""}${dealing ? " dealing" : ""}`;
  btn.innerHTML = faceDown ? cardBackHtml() : cardFaceHtml(character, { compact });
  if (pressed != null) btn.setAttribute("aria-pressed", pressed ? "true" : "false");
  if (onClick) {
    btn.addEventListener("click", () => {
      play("flick");
      onClick();
    });
  }
  return btn;
}

function renderLobby() {
  const lobby = latestLobby;
  els.lobbyCode.textContent = lobby.room;
  const inviteUrl = `${location.origin}${lobby.invitePath}`;
  els.invite.href = inviteUrl;
  els.invite.textContent = inviteUrl;
  els.lobbyNote.textContent = lobby.twoPlayerNote;

  const seats = [...lobby.seats];
  while (seats.length < 2) seats.push(null);
  els.lobbySeats.replaceChildren(
    ...seats.map((seat) => {
      const wrap = document.createElement("div");
      wrap.className = `lobby-seat${seat ? "" : " empty"}`;
      const avatar = document.createElement("div");
      avatar.className = "avatar";
      if (seat) fillAvatar(avatar, seat.id, seat.name);
      else avatar.innerHTML = `<div class="empty-seat">+</div>`;
      const name = document.createElement("div");
      name.className = "seat-name";
      name.textContent = seat ? seat.name : "Open seat";
      wrap.append(avatar, name);
      return wrap;
    }),
  );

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
        remove.className = "secondary";
        remove.textContent = "Remove Bot";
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
    start.textContent = "Start Game";
    start.disabled = !lobby.canStart;
    start.addEventListener("click", () => send({ type: "start" }));
    els.lobbyActions.append(start);
  }
  const leave = document.createElement("button");
  leave.type = "button";
  leave.className = "secondary";
  leave.textContent = "Leave";
  leave.addEventListener("click", () => send({ type: "leave" }));
  els.lobbyActions.append(leave);
  els.status.textContent = "Connected";
}

function activePlayerId(game) {
  const phase = game.phase;
  if (phase.type === "AwaitingAction") return phase.playerId;
  if (phase.type === "AwaitingInfluenceLoss") return phase.playerId;
  if (phase.type === "AwaitingExchangeSelection") return phase.playerId;
  if (phase.type === "AwaitingBlockResponse") return phase.blockerId;
  if (phase.type === "AwaitingActionResponse") return phase.actorId;
  return null;
}

function renderGame() {
  const game = latestGame;
  const you = game.players.find((p) => p.id === game.youId);
  els.phaseHeader.textContent = phaseText(game);
  els.phaseKicker.textContent = phaseKicker(game);
  els.turnChip.textContent = `Turn ${game.turn}`;
  els.meta.textContent = `Court ${game.deckCount} · Treasury ${game.treasury}${
    game.twoPlayerStartingCoinRule ? " · 2-player coins" : ""
  }`;

  renderPiles(game);
  renderOpponents(game);
  renderSelf(game, you);
  renderStack(game);
  renderChoices(game);
  renderLog(game);
  els.game.classList.toggle("log-open", logOpen);

  const over = game.phase.type === "GameOver";
  els.game.classList.toggle("game-ended", over);
  els.gameOver.hidden = !over;
  if (over) {
    els.winnerLine.textContent = `${playerName(game.phase.winnerId)} wins`;
    els.seedLine.textContent =
      game.seed != null ? `Replay seed ${game.seed}` : "";
  }
  els.status.textContent = "Connected";
  requestAnimationFrame(updateArc);
}

function renderPiles(game) {
  els.courtCount.textContent = String(game.deckCount);
  els.treasuryCount.textContent = String(game.treasury);
  const backs = Math.min(5, Math.max(1, game.deckCount));
  els.courtStack.replaceChildren(
    ...Array.from({ length: game.deckCount > 0 ? backs : 0 }, () =>
      makeCard({ faceDown: true, compact: true }),
    ),
  );
  const coins = Math.min(4, Math.max(game.treasury > 0 ? 1 : 0, Math.ceil(game.treasury / 12)));
  els.treasuryWell.replaceChildren(
    ...Array.from({ length: coins }, () => {
      const span = document.createElement("span");
      span.innerHTML = coinSvg();
      return span.firstElementChild;
    }),
  );
}

function targetIdsFor(game) {
  return new Set(
    targeting
      ? game.legal
          .filter(
            (c) =>
              c.type === "DeclareAction" && c.action.type === targeting,
          )
          .map((c) => c.action.targetId)
      : [],
  );
}

function renderOpponents(game) {
  const others = game.players.filter((p) => p.id !== game.youId);
  const active = activePlayerId(game);
  const targetIds = targetIdsFor(game);

  els.opponents.dataset.count = String(others.length);
  const mid = (others.length - 1) / 2;
  els.opponents.replaceChildren(
    ...others.map((p, index) => {
      const seat = document.createElement("div");
      seat.className = "opponent";
      seat.dataset.playerId = p.id;
      seat.style.setProperty("--arc", String(index - mid));
      if (!p.alive) seat.classList.add("dead");
      if (p.id === active) seat.classList.add("active");
      if (aimedId === p.id) seat.classList.add("aimed");
      if (targetIds.has(p.id)) {
        seat.classList.add("targetable");
        seat.addEventListener("mouseenter", () => {
          aimedId = p.id;
          seat.classList.add("aimed");
          updateArc();
        });
        seat.addEventListener("mouseleave", () => {
          if (aimedId === p.id) aimedId = null;
          seat.classList.remove("aimed");
          updateArc();
        });
        seat.addEventListener("click", () => {
          const choice = game.legal.find(
            (c) =>
              c.type === "DeclareAction" &&
              c.action.type === targeting &&
              c.action.targetId === p.id,
          );
          if (choice) {
            targeting = null;
            aimedId = null;
            sendChoice(choice);
          }
        });
      }

      const avatar = document.createElement("div");
      avatar.className = "avatar";
      fillAvatar(avatar, p.id, p.name);
      const name = document.createElement("div");
      name.className = "seat-name";
      name.textContent = p.name;
      const coins = document.createElement("div");
      coins.className = "coin-readout";
      coins.innerHTML = `<span class="coin-icon">${coinSvg()}</span><strong>${p.coins}</strong>`;
      const cards = document.createElement("div");
      cards.className = "opp-cards";
      for (let i = 0; i < p.faceDownCount; i++) {
        cards.append(makeCard({ faceDown: true, compact: true }));
      }
      for (const character of p.revealed) {
        cards.append(makeCard({ character, extraClass: "revealed-loss", compact: true }));
      }
      seat.append(avatar, name, coins, cards);
      return seat;
    }),
  );
}

function renderSelf(game, you) {
  if (!you) return;
  fillAvatar(els.selfAvatar, you.id, you.name);
  els.selfName.textContent = you.name;
  els.selfCoins.textContent = String(you.coins);
  els.selfCoinIcon.innerHTML = coinSvg();

  els.selfRevealed.replaceChildren(
    ...you.revealed.map((character) =>
      makeCard({ character, extraClass: "revealed-loss", compact: true }),
    ),
  );

  const loseChoices = game.legal.filter((c) => c.type === "LoseInfluence");
  const canLose =
    game.phase.type === "AwaitingInfluenceLoss" &&
    game.phase.playerId === game.youId;
  els.handPrompt.hidden = !canLose;
  els.handPrompt.textContent = canLose ? "Choose a card to reveal" : "";

  const dealing = !dealtOnce;
  if (you.influence?.length) {
    els.hand.replaceChildren(
      ...you.influence.map((character, index) => {
        const lose = loseChoices.find((c) => c.cardIndex === index);
        return makeCard({
          character,
          extraClass: canLose ? "selectable" : "",
          dealing,
          onClick: lose ? () => sendChoice(lose) : undefined,
        });
      }),
    );
    dealtOnce = true;
  } else if (you.revealed.length) {
    els.hand.replaceChildren(
      ...you.revealed.map((character) =>
        makeCard({ character, extraClass: "revealed-loss" }),
      ),
    );
    els.selfRevealed.replaceChildren();
  } else {
    els.hand.replaceChildren();
    const note = document.createElement("p");
    note.className = "note";
    note.textContent = you.alive
      ? "No influence remaining."
      : "Spectating. Hidden cards stay hidden.";
    els.hand.append(note);
  }
}

function stackEntries(game) {
  const phase = game.phase;
  const entries = [];
  if (
    phase.type === "AwaitingActionResponse" ||
    phase.type === "AwaitingBlockResponse"
  ) {
    const claim = actionClaim(phase.action);
    const claimBit = claim ? ` (${claim})` : "";
    const target = phase.action.targetId
      ? ` → ${playerName(phase.action.targetId)}`
      : "";
    entries.push({
      title: `${labelAction(phase.action.type)}${claimBit}`,
      who: `${playerName(phase.actorId)}${target}`,
      pending: phase.type === "AwaitingActionResponse",
    });
  }
  if (phase.type === "AwaitingActionResponse" && phase.window === "challenge") {
    entries.push({
      title: "Challenge?",
      who: waitingText(phase.waitingOn),
      pending: true,
    });
  }
  if (phase.type === "AwaitingActionResponse" && phase.window === "block") {
    entries.push({
      title: "Block?",
      who: waitingText(phase.waitingOn),
      pending: true,
    });
  }
  if (phase.type === "AwaitingBlockResponse") {
    entries.push({
      title: `Block (${phase.claim})`,
      who: playerName(phase.blockerId),
      pending: false,
    });
    entries.push({
      title: "Challenge?",
      who: waitingText(phase.waitingOn),
      pending: true,
    });
  }
  if (phase.type === "AwaitingInfluenceLoss") {
    entries.push({
      title: "Lose influence",
      who: `${playerName(phase.playerId)} · ${phase.reason}`,
      pending: true,
    });
  }
  if (phase.type === "AwaitingExchangeSelection") {
    entries.push({
      title: "Exchange",
      who: playerName(phase.playerId),
      pending: true,
    });
  }
  return entries;
}

function waitingText(ids) {
  if (!ids?.length) return "Resolving";
  return `Waiting on ${ids.map(playerName).join(", ")}`;
}

function renderStack(game) {
  const entries = stackEntries(game);
  const show = entries.length > 0;
  els.stackRail.hidden = !show;
  els.game.classList.toggle("stack-open", show);
  els.game.classList.toggle("log-open", logOpen);
  els.stackChain.textContent = entries.map((entry) => entry.title).join(" → ");
  els.stackList.replaceChildren(
    ...entries.map((entry) => {
      const li = document.createElement("li");
      li.className = `stack-item${entry.pending ? " pending" : ""}`;
      const title = document.createElement("strong");
      title.textContent = entry.title;
      const who = document.createElement("span");
      who.className = "who";
      who.textContent = entry.who;
      li.append(title, who);
      return li;
    }),
  );
}

function groupedActions(game) {
  const groups = [];
  const seen = new Set();
  for (const choice of game.legal) {
    if (choice.type !== "DeclareAction") continue;
    const type = choice.action.type;
    if (seen.has(type)) continue;
    seen.add(type);
    const matches = game.legal.filter(
      (c) => c.type === "DeclareAction" && c.action.type === type,
    );
    groups.push({ type, matches, label: untargetedLabel(type) });
  }
  return groups;
}

function untargetedLabel(type) {
  switch (type) {
    case "Income":
      return "1 · Income (+1)";
    case "ForeignAid":
      return "2 · Foreign Aid (+2)";
    case "Coup":
      return "3 · Coup (7)";
    case "Tax":
      return "4 · Tax as Duke (+3)";
    case "Assassinate":
      return "5 · Assassinate (3)";
    case "Steal":
      return "6 · Steal";
    case "Exchange":
      return "7 · Exchange as Ambassador";
    default:
      return type;
  }
}

function actionAvailability(game, you, type) {
  const legal = game.legal.some(
    (c) => c.type === "DeclareAction" && c.action.type === type,
  );
  if (legal) return "legal";
  if (type === "Coup" && (you?.coins ?? 0) < 7) return "unaffordable";
  if (type === "Assassinate" && (you?.coins ?? 0) < 3) return "unaffordable";
  return "blocked-action";
}

function renderChoices(game) {
  els.actionTray.replaceChildren();
  els.actionTray.hidden = true;
  els.exchange.hidden = true;
  els.stackActions.replaceChildren();
  els.targetHint.hidden = true;
  els.phasePass.disabled = true;
  els.phasePass.textContent = "Pass";

  const pass = game.legal.find((c) => c.type === "Pass");
  if (pass) {
    els.phasePass.disabled = false;
    els.phasePass.onclick = () => sendChoice(pass);
  } else if (game.phase.type === "AwaitingAction" && game.phase.playerId === game.youId) {
    els.phasePass.textContent = "Your turn";
  } else if (game.phase.type === "GameOver") {
    els.phasePass.textContent = "Game over";
  } else {
    els.phasePass.textContent = "Waiting";
  }

  if (game.phase.type !== "AwaitingExchangeSelection") {
    exchangeKeep = new Set();
  }

  if (
    game.phase.type === "AwaitingExchangeSelection" &&
    game.phase.playerId === game.youId &&
    game.phase.pool
  ) {
    els.exchange.hidden = false;
    const keepCount = game.phase.keepCount ?? 0;
    els.exchangePrompt.textContent = `Keep exactly ${keepCount} card${keepCount === 1 ? "" : "s"}. Court draws are included.`;
    els.exchangeConfirm.disabled = exchangeKeep.size !== keepCount;
    els.exchangePool.replaceChildren(
      ...game.phase.pool.map((character, index) =>
        makeCard({
          character,
          extraClass: exchangeKeep.has(index) ? "kept selectable" : "selectable",
          pressed: exchangeKeep.has(index),
          onClick: () => {
            if (exchangeKeep.has(index)) exchangeKeep.delete(index);
            else if (exchangeKeep.size < keepCount) {
              exchangeKeep.add(index);
            }
            renderChoices(game);
          },
        }),
      ),
    );
    hideArc();
    return;
  }

  const responseChoices = game.legal.filter((c) =>
    ["Challenge", "Pass", "Block"].includes(c.type),
  );
  if (responseChoices.length) {
    for (const choice of responseChoices) {
      const button = document.createElement("button");
      button.type = "button";
      button.textContent = choice.label;
      if (choice.type === "Challenge") button.className = "challenge";
      if (choice.type === "Block") button.className = "block";
      if (choice.type === "Pass") button.className = "pass";
      button.addEventListener("click", () => sendChoice(choice));
      els.stackActions.append(button);
    }
  }

  if (game.phase.type === "AwaitingAction" && game.phase.playerId === game.youId) {
    const you = game.players.find((p) => p.id === game.youId);
    const forced = (you?.coins ?? 0) >= 10;
    els.actionTray.hidden = false;
    if (targeting) {
      els.targetHint.hidden = false;
      els.targetHint.textContent = `Aim ${labelAction(targeting)} — choose a rival`;
      const cancel = document.createElement("button");
      cancel.type = "button";
      cancel.className = "secondary";
      cancel.textContent = "Cancel target";
      cancel.addEventListener("click", () => {
        targeting = null;
        aimedId = null;
        renderGame();
      });
      els.actionTray.append(cancel);
    }
    const groups = groupedActions(game);
    for (const type of ACTION_ORDER) {
      const group = groups.find((g) => g.type === type);
      const button = document.createElement("button");
      button.type = "button";
      button.dataset.action = type;
      button.textContent = untargetedLabel(type);
      const avail = actionAvailability(game, you, type);
      button.classList.add(avail);
      if (forced && type === "Coup") button.classList.add("forced");
      if (!group) {
        button.disabled = true;
        els.actionTray.append(button);
        continue;
      }
      button.addEventListener("click", () => {
        play("click");
        if (!group.matches[0].action.targetId) {
          sendChoice(group.matches[0]);
          return;
        }
        targeting = group.type;
        aimedId = group.matches[0]?.action.targetId ?? null;
        renderGame();
      });
      els.actionTray.append(button);
    }
  } else {
    hideArc();
  }
}

function renderLog(game) {
  els.feed.hidden = !logOpen;
  els.logToggle.setAttribute("aria-expanded", logOpen ? "true" : "false");
  els.logToggle.textContent = logOpen ? "Hide log" : "Move log";
  els.feed.replaceChildren(
    ...game.events.map((event) => {
      const li = document.createElement("li");
      li.textContent = String(event.text).replaceAll("ForeignAid", "Foreign Aid");
      return li;
    }),
  );
  els.feed.scrollTop = els.feed.scrollHeight;
}

function hideArc() {
  els.targetArc.setAttribute("hidden", "");
}

function updateArc() {
  if (!latestGame || !targeting) {
    hideArc();
    return;
  }
  const targetId =
    aimedId ||
    [...targetIdsFor(latestGame)][0];
  const seat = targetId
    ? els.opponents.querySelector(`[data-player-id="${CSS.escape(targetId)}"]`)
    : null;
  const origin = els.hand.querySelector(".card") || els.actionTray;
  if (!seat || !origin) {
    hideArc();
    return;
  }
  const board = els.game.getBoundingClientRect();
  const from = origin.getBoundingClientRect();
  const to = seat.getBoundingClientRect();
  const x1 = from.left + from.width / 2 - board.left;
  const y1 = from.top + 8 - board.top;
  const x2 = to.left + to.width / 2 - board.left;
  const y2 = to.top + to.height * 0.55 - board.top;
  const bow = Math.max(90, Math.abs(x2 - x1) * 0.35);
  const cx = (x1 + x2) / 2 + (x2 >= x1 ? bow : -bow);
  const cy = (y1 + y2) / 2 - 40;
  els.targetArc.removeAttribute("hidden");
  els.targetArc.setAttribute("viewBox", `0 0 ${board.width} ${board.height}`);
  els.targetArcPath.setAttribute("d", `M ${x1} ${y1} Q ${cx} ${cy} ${x2} ${y2}`);
  els.targetArcHead.setAttribute("cx", String(x2));
  els.targetArcHead.setAttribute("cy", String(y2));
}

function sendChoice(choice) {
  targeting = null;
  aimedId = null;
  hideArc();
  if (choice.type === "DeclareAction") {
    if (choice.action.type === "Coup" || choice.action.type === "Assassinate") {
      play("thump");
    } else {
      play("flick");
    }
    send({ type: "command", command: { type: "DeclareAction", action: choice.action } });
    return;
  }
  if (choice.type === "Challenge") {
    play("chime");
    send({ type: "command", command: { type: "Challenge" } });
    return;
  }
  if (choice.type === "Pass") {
    send({ type: "command", command: { type: "Pass" } });
    return;
  }
  if (choice.type === "Block") {
    play("chime");
    send({ type: "command", command: { type: "Block", claim: choice.claim } });
    return;
  }
  if (choice.type === "LoseInfluence") {
    play("flick");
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

function fillRulesRoles() {
  els.rulesRoles.replaceChildren(
    ...Object.keys(CHARACTERS).map((character) =>
      makeCard({ character }),
    ),
  );
}

function openRules() {
  fillRulesRoles();
  els.rulesModal.hidden = false;
}

function closeRules() {
  els.rulesModal.hidden = true;
}

function displayName() {
  return els.name.value.trim() || "Player";
}

document.getElementById("create").addEventListener("click", () => {
  unlockAudio();
  send({ type: "create", name: displayName() });
});
document.getElementById("join").addEventListener("click", () => {
  unlockAudio();
  send({ type: "join", room: els.room.value, name: displayName() });
});
document.getElementById("copy-invite").addEventListener("click", async () => {
  if (!latestLobby) return;
  await navigator.clipboard.writeText(`${location.origin}${latestLobby.invitePath}`);
  play("click");
});
els.copyCode.addEventListener("click", async () => {
  if (!latestLobby) return;
  await navigator.clipboard.writeText(latestLobby.room);
  play("click");
});
els.leaveTop.addEventListener("click", () => send({ type: "leave" }));
els.rematch.addEventListener("click", () => send({ type: "rematch" }));
els.exchangeConfirm.addEventListener("click", confirmExchange);
els.logToggle.addEventListener("click", () => {
  logOpen = !logOpen;
  els.game.classList.toggle("log-open", logOpen);
  if (latestGame) renderLog(latestGame);
});
els.mute.addEventListener("click", () => {
  unlockAudio();
  setMuted(!isMuted());
  renderMute();
});
els.rulesOpen.addEventListener("click", openRules);
els.rulesClose.addEventListener("click", closeRules);
els.rulesModal.addEventListener("click", (event) => {
  if (event.target === els.rulesModal) closeRules();
});

document.addEventListener("pointerdown", unlockAudio, { once: true });
window.addEventListener("resize", updateArc);

document.addEventListener("keydown", (event) => {
  if (event.target instanceof HTMLInputElement) return;
  const key = event.key.toLowerCase();
  if (key === "escape") {
    if (!els.rulesModal.hidden) {
      closeRules();
      return;
    }
    if (targeting) {
      targeting = null;
      aimedId = null;
      if (latestGame) renderGame();
    }
    return;
  }
  if (!latestGame) return;
  if (key >= "1" && key <= "7") {
    if (targeting) {
      const targets = [...targetIdsFor(latestGame)];
      const id = targets[Number(key) - 1];
      const choice = latestGame.legal.find(
        (c) =>
          c.type === "DeclareAction" &&
          c.action.type === targeting &&
          c.action.targetId === id,
      );
      if (choice) sendChoice(choice);
      return;
    }
    const type = ACTION_ORDER[Number(key) - 1];
    const button = els.actionTray.querySelector(`[data-action="${type}"]`);
    if (button && !button.disabled) button.click();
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
} else {
  els.name.value = "Player";
}

preloadArt();
fillRulesRoles();
connect();
render();
