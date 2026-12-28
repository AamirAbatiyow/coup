const SESSION_KEY = "coup.session";

const els = {
  status: document.getElementById("status"),
  home: document.getElementById("home"),
  table: document.getElementById("table"),
  name: document.getElementById("name"),
  code: document.getElementById("code"),
  create: document.getElementById("create"),
  join: document.getElementById("join"),
  homeError: document.getElementById("home-error"),
  roomCode: document.getElementById("room-code"),
  shareLink: document.getElementById("share-link"),
  copyLink: document.getElementById("copy-link"),
  leave: document.getElementById("leave"),
  prompt: document.getElementById("prompt"),
  youLine: document.getElementById("you-line"),
  players: document.getElementById("players"),
  controls: document.getElementById("controls"),
  actionsHeading: document.getElementById("actions-heading"),
  tableError: document.getElementById("table-error"),
  log: document.getElementById("log"),
};

const state = {
  socket: null,
  view: null,
  session: loadSession(),
  selectedTarget: null,
  pendingAction: null,
  exchangeKeep: new Set(),
};

function loadSession() {
  try {
    return JSON.parse(localStorage.getItem(SESSION_KEY) || "null");
  } catch {
    return null;
  }
}

function saveSession(session) {
  state.session = session;
  localStorage.setItem(SESSION_KEY, JSON.stringify(session));
}

function wsUrl() {
  const proto = location.protocol === "https:" ? "wss" : "ws";
  return `${proto}://${location.host}/ws`;
}

function connect() {
  const socket = new WebSocket(wsUrl());
  state.socket = socket;
  els.status.textContent = "Connecting…";
  socket.addEventListener("open", () => {
    els.status.textContent = "Connected";
    const params = new URLSearchParams(location.search);
    const room = params.get("room")?.toUpperCase() || "";
    if (room) {
      els.code.value = room;
    }
    const sessionRoom = state.session?.code;
    if (state.session?.token && (!room || room === sessionRoom)) {
      send({ type: "reconnect", token: state.session.token });
    }
  });
  socket.addEventListener("message", (event) => {
    const message = JSON.parse(event.data);
    onMessage(message);
  });
  socket.addEventListener("close", () => {
    els.status.textContent = "Disconnected. Reconnecting…";
    setTimeout(connect, 800);
  });
}

function send(payload) {
  if (state.socket && state.socket.readyState === WebSocket.OPEN) {
    state.socket.send(JSON.stringify(payload));
  }
}

function command(command) {
  send({
    type: "command",
    commandId: crypto.randomUUID(),
    command,
  });
}

function onMessage(message) {
  if (message.type === "error") {
    const target = state.view ? els.tableError : els.homeError;
    target.textContent = message.message;
    if (message.code === "unknown_session") {
      localStorage.removeItem(SESSION_KEY);
      state.session = null;
    }
    return;
  }
  if (message.type === "joined") {
    saveSession({
      token: message.token,
      code: message.code,
      playerId: message.playerId,
    });
    history.replaceState({}, "", `/?room=${message.code}`);
    render(message.view, message.code);
    return;
  }
  if (message.type === "view") {
    render(message.view, state.session?.code);
  }
}

function render(view, code) {
  state.view = view;
  els.homeError.textContent = "";
  els.tableError.textContent = "";
  if (!view || view.status === undefined) {
    return;
  }
  els.home.hidden = true;
  els.table.hidden = false;
  els.roomCode.textContent = code || "";
  const link = `${location.origin}/?room=${code || ""}`;
  els.shareLink.href = link;
  els.shareLink.textContent = link;
  els.prompt.textContent = view.prompt?.text || "";
  renderYou(view);
  renderPlayers(view);
  renderControls(view);
  renderLog(view);
}

function renderYou(view) {
  if (!view.you) {
    els.youLine.textContent = "Spectating.";
    return;
  }
  const cards = view.you.cards
    .map((card) => `${card.character}${card.revealed ? " (revealed)" : ""}`)
    .join(", ");
  const coins = view.you.coins == null ? "-" : coinsText(view.you.coins);
  const role = view.you.spectator ? "spectator" : view.you.host ? "host" : "player";
  els.youLine.textContent = `You: ${view.you.name} · ${coins} · ${cards || "no cards yet"} · ${role}`;
}

function coinsText(count) {
  return count === 1 ? "1 coin" : `${count} coins`;
}

function influenceText(player, youId) {
  if (!player.influences.length) {
    return "-";
  }
  return player.influences
    .map((influence) => {
      if (influence.revealed) {
        return `${influence.character} (up)`;
      }
      if (player.id === youId && influence.character) {
        return influence.character;
      }
      return "??";
    })
    .join(", ");
}

function renderPlayers(view) {
  const youId = view.you?.id;
  els.players.innerHTML = view.players
    .map((player) => {
      const flags = [
        player.id === youId ? "you" : "",
        player.id === view.hostId ? "host" : "",
        player.eliminated ? "out" : "",
        player.connected ? "" : "offline",
        view.phase.actorId === player.id ? "to act" : "",
      ]
        .filter(Boolean)
        .join(", ");
      return `<tr>
        <td>${escapeHtml(player.name)}</td>
        <td>${player.coins == null ? "-" : player.coins}</td>
        <td>${escapeHtml(influenceText(player, youId))}</td>
        <td>${escapeHtml(flags || "in")}</td>
      </tr>`;
    })
    .join("");
}

function renderControls(view) {
  const controls = els.controls;
  controls.innerHTML = "";
  const prompt = view.prompt?.type;
  const showActions = [
    "start_game",
    "declare_action",
    "challenge_or_pass",
    "block_or_pass",
    "pass_only",
    "reveal_influence",
    "complete_exchange",
  ].includes(prompt) || (prompt === "game_over" && view.prompt.canRematch);
  els.actionsHeading.hidden = !showActions;
  controls.hidden = !showActions;

  if (prompt === "start_game") {
    controls.append(button("Start game", () => command({ type: "start_game" })));
    return;
  }
  if (prompt === "game_over" && view.prompt.canRematch) {
    controls.append(button("Rematch", () => command({ type: "rematch" })));
    return;
  }
  if (prompt === "declare_action") {
    const needsTarget = new Set(["coup", "assassinate", "steal"]);
    if (state.pendingAction && needsTarget.has(state.pendingAction)) {
      const targetWrap = document.createElement("div");
      targetWrap.append(document.createTextNode(`Target for ${labelFor(state.pendingAction)}: `));
      for (const targetId of view.legal.targets) {
        const target = view.players.find((player) => player.id === targetId);
        targetWrap.append(
          button(target?.name || targetId, () => {
            const kind = state.pendingAction;
            state.pendingAction = null;
            command({
              type: "declare_action",
              action: { kind, targetId },
            });
          }),
        );
      }
      targetWrap.append(
        button("Cancel", () => {
          state.pendingAction = null;
          renderControls(view);
        }),
      );
      controls.append(targetWrap);
      return;
    }
    for (const kind of view.legal.actions) {
      controls.append(
        button(labelFor(kind), () => {
          if (needsTarget.has(kind)) {
            state.pendingAction = kind;
            renderControls(view);
            return;
          }
          command({ type: "declare_action", action: { kind } });
        }),
      );
    }
    return;
  }
  if (prompt === "challenge_or_pass") {
    if (view.legal.canChallenge) {
      controls.append(button("Challenge", () => command({ type: "challenge" })));
    }
    if (view.legal.canPass) {
      controls.append(button("Pass", () => command({ type: "pass" })));
    }
    return;
  }
  if (prompt === "block_or_pass") {
    for (const blockKind of view.legal.blocks) {
      controls.append(
        button(`Block as ${blockKind}`, () =>
          command({ type: "block", blockKind }),
        ),
      );
    }
    if (view.legal.canPass) {
      controls.append(button("Pass", () => command({ type: "pass" })));
    }
    return;
  }
  if (prompt === "pass_only" && view.legal.canPass) {
    controls.append(button("Pass", () => command({ type: "pass" })));
    return;
  }
  if (prompt === "reveal_influence") {
    for (const card of view.you?.cards || []) {
      if (!card.revealed) {
        controls.append(
          button(`Reveal ${card.character}`, () =>
            command({ type: "reveal_influence", cardId: card.id }),
          ),
        );
      }
    }
    return;
  }
  if (prompt === "complete_exchange") {
    const keepCount = view.prompt.keepCount;
    controls.append(
      document.createTextNode(`Select ${keepCount} to keep:`),
    );
    for (const card of view.legal.exchangePool) {
      const selected = state.exchangeKeep.has(card.id);
      const btn = button(
        `${selected ? "[keep] " : ""}${card.character}`,
        () => {
          if (state.exchangeKeep.has(card.id)) {
            state.exchangeKeep.delete(card.id);
          } else if (state.exchangeKeep.size < keepCount) {
            state.exchangeKeep.add(card.id);
          }
          renderControls(view);
        },
      );
      controls.append(btn);
    }
    controls.append(
      button("Confirm exchange", () => {
        if (state.exchangeKeep.size !== keepCount) {
          els.tableError.textContent = `Keep exactly ${keepCount} card(s).`;
          return;
        }
        const returnCardIds = view.legal.exchangePool
          .map((card) => card.id)
          .filter((id) => !state.exchangeKeep.has(id));
        state.exchangeKeep = new Set();
        command({ type: "complete_exchange", returnCardIds });
      }),
    );
  }
}

function renderLog(view) {
  els.log.textContent = (view.log || [])
    .map((entry, index) => `${index + 1}. ${entry.text}`)
    .join("\n");
  els.log.scrollTop = els.log.scrollHeight;
}

function button(label, onClick) {
  const btn = document.createElement("button");
  btn.type = "button";
  btn.textContent = label;
  btn.addEventListener("click", onClick);
  return btn;
}

function labelFor(kind) {
  return {
    income: "Income",
    foreign_aid: "Foreign Aid",
    coup: "Coup",
    tax: "Tax",
    assassinate: "Assassinate",
    steal: "Steal",
    exchange: "Exchange",
  }[kind] || kind;
}

function escapeHtml(value) {
  return String(value)
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
}

els.create.addEventListener("click", () => {
  const name = els.name.value.trim();
  if (!name) {
    els.homeError.textContent = "Enter a name.";
    return;
  }
  send({ type: "create", name });
});

els.join.addEventListener("click", () => {
  const name = els.name.value.trim();
  const code = els.code.value.trim().toUpperCase();
  if (!name || !code) {
    els.homeError.textContent = "Enter a name and room code.";
    return;
  }
  send({
    type: "join",
    code,
    name,
    token: state.session?.code === code ? state.session.token : undefined,
  });
});

els.leave.addEventListener("click", () => {
  localStorage.removeItem(SESSION_KEY);
  state.session = null;
  state.view = null;
  location.href = "/";
});

els.copyLink.addEventListener("click", async () => {
  const link = els.shareLink.href;
  try {
    await navigator.clipboard.writeText(link);
    els.status.textContent = "Link copied";
  } catch {
    els.status.textContent = link;
  }
});

const params = new URLSearchParams(location.search);
if (params.get("room")) {
  els.code.value = params.get("room").toUpperCase();
}
if (state.session?.code && !els.code.value) {
  els.code.value = state.session.code;
}

connect();
