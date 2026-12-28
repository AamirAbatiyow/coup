import {
  avatarSvg,
  cardBackSvg,
  cardFaceSvg,
  coinSvg,
  hueFor,
} from "./cards.js";

const STORAGE_KEY = "coup.session";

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
  exchangePool: document.getElementById("exchange-pool"),
  exchangeConfirm: document.getElementById("exchange-confirm"),
  feed: document.getElementById("feed"),
  logToggle: document.getElementById("log-toggle"),
  rematch: document.getElementById("rematch"),
  gameOver: document.getElementById("game-over"),
  winnerLine: document.getElementById("winner-line"),
  seedLine: document.getElementById("seed-line"),
  phasePass: document.getElementById("phase-pass"),
};

let ws;
let session = loadSession();
let latestLobby = null;
let latestGame = null;
let exchangeKeep = new Set();
let targeting = null;
let logOpen = false;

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
    if (
      targeting &&
      latestGame.phase.type !== "AwaitingAction"
    ) {
      targeting = null;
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

  if (!inRoom) {
    els.status.textContent =
      ws?.readyState === WebSocket.OPEN ? "Connected" : els.status.textContent;
    return;
  }

  els.roomChip.textContent = `Room ${latestLobby.room}`;

  if (!inGame) {
    renderLobby();
    return;
  }
  renderGame();
}

function fillAvatar(node, id, name) {
  node.innerHTML = avatarSvg(name, hueFor(id));
}

function makeCard({ character, faceDown, extraClass, onClick, pressed }) {
  const btn = document.createElement(onClick ? "button" : "div");
  if (onClick) btn.type = "button";
  btn.className = `card${extraClass ? ` ${extraClass}` : ""}`;
  btn.innerHTML = faceDown ? cardBackSvg() : cardFaceSvg(character);
  if (pressed != null) btn.setAttribute("aria-pressed", pressed ? "true" : "false");
  if (onClick) btn.addEventListener("click", onClick);
  return btn;
}

function renderLobby() {
  const lobby = latestLobby;
  els.lobbyCode.textContent = lobby.room;
  const inviteUrl = `${location.origin}${lobby.invitePath}`;
  els.invite.href = inviteUrl;
  els.invite.textContent = inviteUrl;
  els.lobbyNote.textContent = lobby.twoPlayerNote;

  els.lobbySeats.replaceChildren(
    ...lobby.seats.map((seat) => {
      const wrap = document.createElement("div");
      wrap.className = "lobby-seat";
      const avatar = document.createElement("div");
      avatar.className = "avatar";
      fillAvatar(avatar, seat.id, seat.name);
      const name = document.createElement("div");
      name.className = "seat-name";
      name.textContent = seat.name;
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
  els.gameOver.hidden = !over;
  if (over) {
    els.winnerLine.textContent = `${playerName(game.phase.winnerId)} wins`;
    els.seedLine.textContent =
      game.seed != null ? `Replay seed ${game.seed}` : "";
  }
  els.status.textContent = "Connected";
}

function renderPiles(game) {
  els.courtCount.textContent = String(game.deckCount);
  els.treasuryCount.textContent = String(game.treasury);
  const backs = Math.min(5, Math.max(1, game.deckCount));
  els.courtStack.replaceChildren(
    ...Array.from({ length: game.deckCount > 0 ? backs : 0 }, () =>
      makeCard({ faceDown: true }),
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

function renderOpponents(game) {
  const others = game.players.filter((p) => p.id !== game.youId);
  const active = activePlayerId(game);
  const targetIds = new Set(
    targeting
      ? game.legal
          .filter(
            (c) =>
              c.type === "DeclareAction" && c.action.type === targeting,
          )
          .map((c) => c.action.targetId)
      : [],
  );

  els.opponents.dataset.count = String(others.length);
  const mid = (others.length - 1) / 2;
  els.opponents.replaceChildren(
    ...others.map((p, index) => {
      const seat = document.createElement("div");
      seat.className = "opponent";
      seat.style.setProperty("--arc", String(index - mid));
      if (!p.alive) seat.classList.add("dead");
      if (p.id === active) seat.classList.add("active");
      if (targetIds.has(p.id)) {
        seat.classList.add("targetable");
        seat.addEventListener("click", () => {
          const choice = game.legal.find(
            (c) =>
              c.type === "DeclareAction" &&
              c.action.type === targeting &&
              c.action.targetId === p.id,
          );
          if (choice) {
            targeting = null;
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
        cards.append(makeCard({ faceDown: true }));
      }
      for (const character of p.revealed) {
        cards.append(makeCard({ character, extraClass: "revealed-loss" }));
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
      makeCard({ character, extraClass: "revealed-loss" }),
    ),
  );

  const loseChoices = game.legal.filter((c) => c.type === "LoseInfluence");
  const canLose =
    game.phase.type === "AwaitingInfluenceLoss" &&
    game.phase.playerId === game.youId;
  els.handPrompt.hidden = !canLose;
  els.handPrompt.textContent = canLose ? "Choose a card to reveal" : "";

  if (you.influence?.length) {
    els.hand.replaceChildren(
      ...you.influence.map((character, index) => {
        const lose = loseChoices.find((c) => c.cardIndex === index);
        return makeCard({
          character,
          extraClass: canLose ? "selectable" : "",
          onClick: lose
            ? () => sendChoice(lose)
            : undefined,
        });
      }),
    );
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
    groups.push({ type, matches, label: untargetedLabel(type, matches[0]) });
  }
  return groups;
}

function untargetedLabel(type, sample) {
  switch (type) {
    case "Income":
      return "Income (+1)";
    case "ForeignAid":
      return "Foreign Aid (+2)";
    case "Tax":
      return "Tax as Duke (+3)";
    case "Exchange":
      return "Exchange as Ambassador";
    case "Coup":
      return "Coup (7)";
    case "Assassinate":
      return "Assassinate (3)";
    case "Steal":
      return "Steal";
    default:
      return sample.label;
  }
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
    els.exchangePool.replaceChildren(
      ...game.phase.pool.map((character, index) =>
        makeCard({
          character,
          extraClass: exchangeKeep.has(index) ? "kept selectable" : "selectable",
          pressed: exchangeKeep.has(index),
          onClick: () => {
            if (exchangeKeep.has(index)) exchangeKeep.delete(index);
            else if (exchangeKeep.size < game.phase.keepCount) {
              exchangeKeep.add(index);
            }
            renderChoices(game);
          },
        }),
      ),
    );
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
    els.actionTray.hidden = false;
    if (targeting) {
      els.targetHint.hidden = false;
      els.targetHint.textContent = `Choose a target for ${labelAction(targeting)}`;
      const cancel = document.createElement("button");
      cancel.type = "button";
      cancel.className = "secondary";
      cancel.textContent = "Cancel target";
      cancel.addEventListener("click", () => {
        targeting = null;
        renderGame();
      });
      els.actionTray.append(cancel);
    }
    for (const group of groupedActions(game)) {
      const button = document.createElement("button");
      button.type = "button";
      button.textContent = group.label;
      button.addEventListener("click", () => {
        if (group.matches.length === 1 && !group.matches[0].action.targetId) {
          sendChoice(group.matches[0]);
          return;
        }
        if (group.matches.length === 1 && group.matches[0].action.targetId) {
          sendChoice(group.matches[0]);
          return;
        }
        targeting = group.type;
        renderGame();
      });
      els.actionTray.append(button);
    }
  } else if (
    game.legal.length === 0 &&
    game.phase.type !== "GameOver" &&
    game.phase.type !== "AwaitingExchangeSelection"
  ) {
    els.actionTray.hidden = true;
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

function sendChoice(choice) {
  targeting = null;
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
els.leaveTop.addEventListener("click", () => send({ type: "leave" }));
els.rematch.addEventListener("click", () => send({ type: "rematch" }));
els.exchangeConfirm.addEventListener("click", confirmExchange);
els.logToggle.addEventListener("click", () => {
  logOpen = !logOpen;
  els.game.classList.toggle("log-open", logOpen);
  if (latestGame) renderLog(latestGame);
});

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
