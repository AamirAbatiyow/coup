const CRESTS = {
  duke: `<svg class="crest" viewBox="0 0 64 64" aria-hidden="true"><path fill="#8a6a2c" d="M8 40h48v8H8z"/><path fill="#8a6a2c" d="M12 40 20 16l12 14L44 16l8 24z"/></svg>`,
  assassin: `<svg class="crest" viewBox="0 0 64 64" aria-hidden="true"><path fill="#3a3330" d="M30 6h4v34h-4z"/><path fill="#3a3330" d="M22 40h20l-4 8H26z"/><path fill="#3a3330" d="M28 48h8v10h-8z"/></svg>`,
  captain: `<svg class="crest" viewBox="0 0 64 64" aria-hidden="true"><circle cx="32" cy="32" r="16" fill="none" stroke="#24364a" stroke-width="4"/><path stroke="#24364a" stroke-width="4" d="M32 10v44M10 32h44M16 16l32 32M48 16 16 48"/></svg>`,
  ambassador: `<svg class="crest" viewBox="0 0 64 64" aria-hidden="true"><rect x="12" y="16" width="40" height="30" fill="none" stroke="#2d4636" stroke-width="4"/><path fill="#2d4636" d="M12 16 32 32 52 16"/></svg>`,
  contessa: `<svg class="crest" viewBox="0 0 64 64" aria-hidden="true"><circle cx="32" cy="26" r="10" fill="#7a3038"/><path fill="#7a3038" d="M20 50c4-12 20-12 24 0z"/><path fill="none" stroke="#7a3038" stroke-width="3" d="M32 16c8-10 16-4 14 4"/></svg>`,
};

const ROLE_LABEL = {
  duke: "Duke",
  assassin: "Assassin",
  captain: "Captain",
  ambassador: "Ambassador",
  contessa: "Contessa",
};

const state = {
  ws: null,
  token: localStorage.getItem("coup.token"),
  code: null,
  host: false,
  seat: null,
  lobby: null,
  view: null,
  pendingTarget: null,
  exchangeKeep: [],
};

const $ = (id) => document.getElementById(id);

function show(id) {
  for (const key of ["gate", "ante", "table"]) {
    $(key).hidden = key !== id;
  }
}

function toast(message) {
  $("toast").hidden = false;
  $("toast").textContent = message;
  clearTimeout(toast.timer);
  toast.timer = setTimeout(() => {
    $("toast").hidden = true;
  }, 2800);
}

function connect() {
  const proto = location.protocol === "https:" ? "wss" : "ws";
  const ws = new WebSocket(`${proto}://${location.host}/ws`);
  state.ws = ws;
  ws.addEventListener("open", () => {
    if (state.token) {
      send({ type: "reconnect", token: state.token });
    }
  });
  ws.addEventListener("message", (event) => {
    const msg = JSON.parse(event.data);
    if (msg.type === "welcome") {
      state.token = msg.token;
      state.code = msg.code;
      state.host = msg.host;
      state.seat = msg.seat;
      localStorage.setItem("coup.token", msg.token);
      history.replaceState({}, "", `/r/${msg.code}`);
    } else if (msg.type === "lobby") {
      state.lobby = msg.lobby;
      state.view = null;
      renderAnte();
    } else if (msg.type === "state") {
      state.lobby = msg.lobby;
      state.view = msg.view;
      renderTable();
    } else if (msg.type === "error") {
      $("gate-error").hidden = false;
      $("gate-error").textContent = msg.message;
      toast(msg.message);
    }
  });
  ws.addEventListener("close", () => {
    setTimeout(connect, 700);
  });
}

function send(payload) {
  if (state.ws && state.ws.readyState === WebSocket.OPEN) {
    state.ws.send(JSON.stringify(payload));
  }
}

function play(command) {
  send({
    type: "play",
    commandId: crypto.randomUUID(),
    command,
  });
}

const ABILITY = {
  duke: "Tax 3. Block Foreign Aid.",
  assassin: "Pay 3. Take an influence.",
  captain: "Steal 2. Block Steal.",
  ambassador: "Exchange. Block Steal.",
  contessa: "Block assassination.",
};

function coins(n) {
  return `${n} ${n === 1 ? "coin" : "coins"}`;
}

function cardEl(role, small) {
  const el = document.createElement("div");
  el.className = `card ${role}${small ? " small" : ""}`;
  const lost = small ? `<div class="lost">Lost</div>` : "";
  el.innerHTML = `<div class="role">${ROLE_LABEL[role] || role}</div>${CRESTS[role] || ""}<div class="ability">${ABILITY[role] || ""}</div>${lost}`;
  return el;
}

function backEl() {
  const el = document.createElement("div");
  el.className = "back";
  return el;
}

function pips(n) {
  const row = document.createElement("div");
  row.className = "pips";
  const shown = Math.min(n, 10);
  for (let i = 0; i < shown; i += 1) {
    const pip = document.createElement("span");
    pip.className = "pip";
    row.appendChild(pip);
  }
  return row;
}

function renderAnte() {
  show("ante");
  $("ante-code").textContent = state.lobby.code;
  $("ante-seats").innerHTML = "";
  state.lobby.seats.forEach((seat, i) => {
    const li = document.createElement("li");
    const host = state.lobby.hostSeat === i ? "Host" : seat.bot ? "Bot" : seat.connected ? "Seated" : "Away";
    li.innerHTML = `<span>${seat.name}</span><span>${host}</span>`;
    $("ante-seats").appendChild(li);
  });
  $("add-bot").hidden = !state.host;
  $("start").hidden = !state.host;
  $("start").disabled = state.lobby.seats.length < 2;
  $("ante-note").textContent = state.host
    ? "Share the invite, then deal when the table is ready."
    : "Waiting for the host to deal.";
}

function renderTable() {
  show("table");
  const view = state.view;
  const you = view.you;
  $("court-count").textContent = String(view.courtCount);
  $("treasury-count").textContent = String(view.treasury);
  $("you-name").textContent = view.players[you].name;
  $("you-coins").textContent = coins(view.players[you].coins);
  const youPips = $("you-pips");
  youPips.replaceChildren(...pips(view.players[you].coins).childNodes);

  $("opponents").innerHTML = "";
  view.players.forEach((player, i) => {
    if (i === you) return;
    const seat = document.createElement("div");
    const acting = view.phase.actor === i || view.phase.player === i || view.phase.claimant === i;
    seat.className = `seat${acting ? " active" : ""}`;
    seat.innerHTML = `<div class="seat-name">${player.name}</div>
      <div class="seat-meta">${coins(player.coins)} · ${player.alive ? "in" : "exiled"}</div>`;
    const backs = document.createElement("div");
    backs.className = "backs";
    for (let n = 0; n < player.hiddenCount; n += 1) backs.appendChild(backEl());
    player.revealed.forEach((role) => backs.appendChild(cardEl(role, true)));
    seat.appendChild(backs);
    seat.appendChild(pips(player.coins));
    if (needsTarget(view) && player.alive) {
      seat.style.cursor = "pointer";
      seat.addEventListener("click", () => finishTarget(i));
    }
    $("opponents").appendChild(seat);
  });

  $("hand").innerHTML = "";
  const mine = view.players[you];
  const exchange = view.phase.kind === "awaitingExchange" && view.phase.player === you;
  const cards = exchange ? view.phase.cards || [] : mine.hidden || [];
  cards.forEach((role, index) => {
    const card = cardEl(role, false);
    if (view.phase.kind === "awaitingInfluenceLoss" && view.phase.player === you) {
      card.classList.add("pick");
      card.addEventListener("click", () => play({ type: "reveal", hiddenIndex: index }));
    }
    if (view.phase.kind === "awaitingProve" && view.phase.claimant === you) {
      const prove = view.legal.find((c) => c.type === "prove" && c.hiddenIndex === index);
      if (prove) {
        card.classList.add("pick");
        card.addEventListener("click", () => play(prove));
      }
    }
    if (exchange) {
      if (state.exchangeKeep.includes(index)) card.classList.add("pick");
      card.addEventListener("click", () => toggleKeep(index, mine.hiddenCount));
    }
    $("hand").appendChild(card);
  });

  $("revealed").innerHTML = "";
  mine.revealed.forEach((role) => $("revealed").appendChild(cardEl(role, true)));

  renderActions(view);
  renderChain(view);
  $("log").innerHTML = view.log
    .slice()
    .reverse()
    .map((line) => `<li>${line}</li>`)
    .join("");

  const over = view.phase.kind === "gameOver";
  $("end").hidden = !over;
  if (over) {
    $("winner").textContent = `${view.players[view.phase.winner].name} holds the court.`;
    $("rematch").hidden = !state.host;
  }
}

function needsTarget(view) {
  return Boolean(state.pendingTarget);
}

function finishTarget(target) {
  const kind = state.pendingTarget;
  state.pendingTarget = null;
  if (kind === "coup") play({ type: "coup", target });
  if (kind === "assassinate") play({ type: "assassinate", target });
  if (kind === "steal") play({ type: "steal", target });
}

function toggleKeep(index, need) {
  if (state.exchangeKeep.includes(index)) {
    state.exchangeKeep = state.exchangeKeep.filter((i) => i !== index);
  } else if (state.exchangeKeep.length < need) {
    state.exchangeKeep.push(index);
  }
  if (state.exchangeKeep.length === need) {
    play({ type: "keep", indices: state.exchangeKeep.slice().sort((a, b) => a - b) });
    state.exchangeKeep = [];
  } else {
    renderTable();
  }
}

function renderActions(view) {
  const box = $("actions");
  box.innerHTML = "";
  const legal = view.legal || [];
  if (state.pendingTarget) {
    const hint = document.createElement("span");
    hint.textContent = "Choose a rival on the far side of the mat.";
    box.appendChild(hint);
    return;
  }
  if (view.phase.kind === "awaitingProve" && view.phase.claimant === view.you) {
    const hint = document.createElement("span");
    hint.textContent = `Click a ${ROLE_LABEL[view.phase.role]} to prove the claim.`;
    box.appendChild(hint);
  }
  if (view.phase.kind === "awaitingInfluenceLoss" && view.phase.player === view.you) {
    const hint = document.createElement("span");
    hint.textContent = "Click a card to lose that influence.";
    box.appendChild(hint);
  }
  if (view.phase.kind === "awaitingExchange" && view.phase.player === view.you) {
    const hint = document.createElement("span");
    const need = view.players[view.you].hiddenCount;
    hint.textContent = `Click ${need} card${need === 1 ? "" : "s"} to keep.`;
    box.appendChild(hint);
  }
  const seen = new Set();
  for (const command of legal) {
    if (["coup", "assassinate", "steal"].includes(command.type)) {
      if (seen.has(command.type)) continue;
      seen.add(command.type);
      const btn = document.createElement("button");
      btn.type = "button";
      btn.textContent = label(command);
      btn.addEventListener("click", () => {
        state.pendingTarget = command.type;
        renderTable();
      });
      box.appendChild(btn);
      continue;
    }
    if (["prove", "reveal", "keep", "challenge", "pass", "block", "concede"].includes(command.type)) {
      continue;
    }
    const btn = document.createElement("button");
    btn.type = "button";
    btn.textContent = label(command);
    btn.addEventListener("click", () => play(command));
    box.appendChild(btn);
  }
}

function label(command) {
  switch (command.type) {
    case "income":
      return "Income";
    case "foreignAid":
      return "Foreign Aid";
    case "tax":
      return "Tax";
    case "exchange":
      return "Exchange";
    case "coup":
      return "Coup";
    case "assassinate":
      return "Assassinate";
    case "steal":
      return "Steal";
    case "challenge":
      return "Challenge";
    case "pass":
      return "Allow";
    case "block":
      return `Block as ${ROLE_LABEL[command.role]}`;
    case "concede":
      return "Concede";
    default:
      return command.type;
  }
}

function renderChain(view) {
  const chain = $("chain");
  const phase = view.phase;
  if (phase.kind === "awaitingAction" || phase.kind === "gameOver") {
    chain.hidden = true;
    return;
  }
  chain.hidden = false;
  const lines = [];
  if (phase.action) {
    const actor = view.players[phase.actor]?.name || "A rival";
    const target = phase.action.target != null ? ` against ${view.players[phase.action.target].name}` : "";
    const claim = phase.action.claim ? ` claims ${ROLE_LABEL[phase.action.claim]} and` : "";
    lines.push(`${actor}${claim} plays ${phase.action.name}${target}.`);
  }
  if (phase.kind === "awaitingProve") {
    lines.push(`${view.players[phase.challenger].name} challenges ${ROLE_LABEL[phase.role]}.`);
    if (phase.claimant === view.you) {
      lines.push(`Click a ${ROLE_LABEL[phase.role]} to prove it, or Concede.`);
    } else {
      lines.push(`${view.players[phase.claimant].name} must prove ${ROLE_LABEL[phase.role]} or concede.`);
    }
  }
  if (phase.kind === "awaitingBlockChallenge") {
    lines.push(`${view.players[phase.blocker].name} blocks as ${ROLE_LABEL[phase.role]}.`);
  }
  if (phase.kind === "awaitingInfluenceLoss") {
    lines.push(`${view.players[phase.player].name} must lose an influence.`);
    if (phase.player === view.you) {
      lines.push("Click a card to reveal it.");
    }
  }
  if (phase.kind === "awaitingExchange") {
    lines.push(`${view.players[phase.player].name} is exchanging with the Court.`);
    if (phase.player === view.you) {
      const need = view.players[view.you].hiddenCount;
      lines.push(`Click ${need} card${need === 1 ? "" : "s"} to keep.`);
    }
  }
  chain.innerHTML = `<h3>The Chain</h3><ol>${lines.map((l) => `<li>${l}</li>`).join("")}</ol>`;
  const actions = document.createElement("div");
  actions.className = "chain-actions";
  for (const command of view.legal || []) {
    if (!["challenge", "pass", "block", "concede"].includes(command.type)) continue;
    const btn = document.createElement("button");
    btn.type = "button";
    btn.textContent = label(command);
    btn.addEventListener("click", () => play(command));
    actions.appendChild(btn);
  }
  if (actions.childNodes.length) chain.appendChild(actions);
}

$("create").addEventListener("click", () => {
  $("gate-error").hidden = true;
  send({ type: "create", name: $("name").value });
});
$("join").addEventListener("click", () => {
  $("gate-error").hidden = true;
  send({ type: "join", code: $("code").value, name: $("name").value });
});
$("copy").addEventListener("click", async () => {
  const url = `${location.origin}/r/${state.lobby.code}`;
  await navigator.clipboard.writeText(url);
  toast("Invite copied.");
});
$("add-bot").addEventListener("click", () => send({ type: "addBot" }));
$("start").addEventListener("click", () => send({ type: "start" }));
$("rematch").addEventListener("click", () => send({ type: "rematch" }));

const invite = location.pathname.match(/^\/r\/([A-Za-z]{4})$/);
if (invite) $("code").value = invite[1].toUpperCase();

connect();
show("gate");
