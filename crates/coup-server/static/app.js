const statusEl = document.getElementById("status");
const lobbyForm = document.getElementById("lobby-form");
const table = document.getElementById("table");
let ws;
let cmd = 0;
let session = JSON.parse(localStorage.getItem("coup-session") || "null");

function nextId() {
  cmd += 1;
  return String(cmd);
}

function connect() {
  const proto = location.protocol === "https:" ? "wss" : "ws";
  ws = new WebSocket(`${proto}://${location.host}/ws`);
  ws.onopen = () => {
    statusEl.textContent = "Connected";
    const path = location.pathname.match(/^\/r\/([A-Za-z]{4})$/);
    if (session && session.code) {
      send({ type: "reconnect", code: session.code, token: session.token, commandId: nextId() });
    } else if (path) {
      document.getElementById("code").value = path[1].toUpperCase();
    }
  };
  ws.onclose = () => {
    statusEl.textContent = "Disconnected";
    setTimeout(connect, 800);
  };
  ws.onmessage = (ev) => onMessage(JSON.parse(ev.data));
}

function send(msg) {
  ws.send(JSON.stringify(msg));
}

function onMessage(msg) {
  if (msg.type === "welcome") {
    session = { code: msg.code, token: msg.token, playerId: msg.playerId };
    localStorage.setItem("coup-session", JSON.stringify(session));
    history.replaceState({}, "", msg.invitePath);
  } else if (msg.type === "error") {
    statusEl.textContent = msg.message || msg.code;
    if (msg.code === "bad_token" || msg.code === "no_room") {
      localStorage.removeItem("coup-session");
      session = null;
    }
  } else if (msg.type === "snapshot") {
    render(msg.view);
  }
}

function render(view) {
  lobbyForm.hidden = true;
  table.hidden = false;
  document.getElementById("room-code").textContent = view.code;
  document.getElementById("invite").href = view.invitePath;
  document.getElementById("you").textContent = `You are ${view.you}${view.hostId === view.you ? " (host)" : ""}`;
  const seats = document.getElementById("seats");
  seats.innerHTML = view.seats.map((s) => {
    const game = view.game && view.game.players.find((p) => p.id === s.id);
    const coins = game ? `${game.coins} coins, ${game.influence} influence` : "";
    return `<li class="${game && !game.alive ? "dead" : ""}">${s.name} ${s.bot ? "[bot]" : ""} ${s.connected ? "" : "(away)"} ${coins}</li>`;
  }).join("");
  const gameEl = document.getElementById("game");
  if (view.game) {
    const cards = view.game.private.cards.map((c) => `<span class="card">${c}</span>`).join("");
    const revealed = view.game.private.revealed.map((c) => `<span class="card dead">${c}</span>`).join("");
    const pool = view.game.private.exchangePool
      ? `<p>Exchange pool: ${view.game.private.exchangePool.map((c, i) => `<span class="card">${i}:${c}</span>`).join("")}</p>`
      : "";
    gameEl.innerHTML = `<p>Phase: ${view.game.phase.kind}</p><p>Your cards: ${cards} ${revealed}</p>${pool}`;
  } else {
    gameEl.innerHTML = "<p>Waiting in lobby.</p>";
  }
  renderActions(view);
  document.getElementById("log").innerHTML = view.log.map((l) => `<li>${l}</li>`).join("");
  document.getElementById("host-controls").hidden = view.hostId !== view.you;
  document.getElementById("start").hidden = view.started;
  document.getElementById("add-bot").hidden = view.started;
  document.getElementById("rematch").hidden = !(view.game && view.game.phase.kind === "gameOver");
}

function renderActions(view) {
  const box = document.getElementById("actions");
  box.innerHTML = "";
  if (!view.game) return;
  for (const hint of view.game.legal) {
    if (hint.kind === "income" || hint.kind === "foreignAid" || hint.kind === "tax" || hint.kind === "exchange") {
      box.appendChild(btn(hint.kind, () => send({ type: "act", action: { kind: hint.kind }, commandId: nextId() })));
    } else if (hint.kind === "coup" || hint.kind === "assassinate" || hint.kind === "steal") {
      for (const t of hint.targets) {
        box.appendChild(btn(`${hint.kind} ${t}`, () => send({ type: "act", action: { kind: hint.kind, target: t }, commandId: nextId() })));
      }
    } else if (hint.kind === "pass") {
      box.appendChild(btn("pass", () => send({ type: "pass", commandId: nextId() })));
    } else if (hint.kind === "challenge") {
      box.appendChild(btn("challenge", () => send({ type: "challenge", commandId: nextId() })));
    } else if (hint.kind === "block") {
      for (const claim of hint.claims) {
        box.appendChild(btn(`block ${claim}`, () => send({ type: "block", claim, commandId: nextId() })));
      }
    } else if (hint.kind === "prove") {
      for (const i of hint.cardIndexes) {
        box.appendChild(btn(`prove ${i}`, () => send({ type: "prove", cardIndex: i, commandId: nextId() })));
      }
    } else if (hint.kind === "concede") {
      box.appendChild(btn("concede", () => send({ type: "concede", commandId: nextId() })));
    } else if (hint.kind === "loseInfluence") {
      for (const i of hint.cardIndexes) {
        box.appendChild(btn(`reveal ${i}`, () => send({ type: "loseInfluence", cardIndex: i, commandId: nextId() })));
      }
    } else if (hint.kind === "exchangeKeep") {
      box.appendChild(btn("keep first cards", () => {
        const keep = Array.from({ length: hint.keepCount }, (_, i) => i);
        send({ type: "exchange", keep, commandId: nextId() });
      }));
    }
  }
}

function btn(label, onClick) {
  const b = document.createElement("button");
  b.textContent = label;
  b.onclick = onClick;
  return b;
}

document.getElementById("create").onclick = () => {
  send({ type: "create", name: document.getElementById("name").value, commandId: nextId() });
};
document.getElementById("join").onclick = () => {
  send({ type: "join", code: document.getElementById("code").value, name: document.getElementById("name").value, commandId: nextId() });
};
document.getElementById("add-bot").onclick = () => send({ type: "addBot", commandId: nextId() });
document.getElementById("start").onclick = () => send({ type: "start", commandId: nextId() });
document.getElementById("rematch").onclick = () => send({ type: "rematch", commandId: nextId() });

connect();
