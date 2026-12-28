type Command =
  | { kind: "income" }
  | { kind: "foreignAid" }
  | { kind: "coup"; target: string }
  | { kind: "tax" }
  | { kind: "assassinate"; target: string }
  | { kind: "steal"; target: string }
  | { kind: "exchange" }
  | { kind: "challenge" }
  | { kind: "pass" }
  | { kind: "block"; role: string }
  | { kind: "prove"; influenceIndex: number }
  | { kind: "concede" }
  | { kind: "reveal"; influenceIndex: number }
  | { kind: "returnCards"; cardIds: [string, string] };

type Card = { id: string; role: string };

type Snapshot = {
  roomCode: string;
  joinPath: string;
  hostId: string;
  started: boolean;
  phaseKind: string;
  phaseLabel: string;
  you: {
    id: string;
    role: "player" | "spectator";
    cards: Card[];
    exchangeDrawn: Card[] | null;
  } | null;
  players: Array<{
    id: string;
    name: string;
    coins: number;
    influenceCount: number;
    revealed: Card[];
    alive: boolean;
    connected: boolean;
    host: boolean;
    bot: boolean;
  }>;
  waitingOn: string[];
  winnerId: string | null;
  turn: number;
  windowId: number;
  log: string[];
  legal: Command[];
};

const statusEl = document.querySelector("#status") as HTMLParagraphElement;
const lobbyEl = document.querySelector("#lobby") as HTMLElement;
const tableEl = document.querySelector("#table") as HTMLElement;
const nameEl = document.querySelector("#name") as HTMLInputElement;
const codeEl = document.querySelector("#code") as HTMLInputElement;
const errorEl = document.querySelector("#error") as HTMLParagraphElement;
const roomlineEl = document.querySelector("#roomline") as HTMLParagraphElement;
const promptEl = document.querySelector("#prompt") as HTMLParagraphElement;
const youEl = document.querySelector("#you") as HTMLParagraphElement;
const playersEl = document.querySelector("#players") as HTMLTableSectionElement;
const actionsEl = document.querySelector("#actions") as HTMLDivElement;
const exchangeEl = document.querySelector("#exchange") as HTMLDivElement;
const exchangePoolEl = document.querySelector("#exchange-pool") as HTMLDivElement;
const exchangeConfirmEl = document.querySelector("#exchange-confirm") as HTMLButtonElement;
const logEl = document.querySelector("#log") as HTMLOListElement;

let socket: WebSocket | null = null;
let snapshot: Snapshot | null = null;
let sessionToken = localStorage.getItem("coup.session") ?? "";
let playerId = localStorage.getItem("coup.player") ?? "";
let keepIds = new Set<string>();

function setError(message: string): void {
  errorEl.textContent = message;
}

function wsUrl(): string {
  const proto = location.protocol === "https:" ? "wss" : "ws";
  return `${proto}://${location.host}/ws`;
}

async function post(path: string, body: unknown): Promise<Record<string, string>> {
  const response = await fetch(path, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify(body),
  });
  const data = (await response.json()) as Record<string, string>;
  if (!response.ok) {
    throw new Error(data.error ?? "request failed");
  }
  return data;
}

function connect(): void {
  socket = new WebSocket(wsUrl());
  socket.addEventListener("open", () => {
    socket?.send(JSON.stringify({ type: "hello", sessionToken }));
  });
  socket.addEventListener("message", (event) => {
    const message = JSON.parse(String(event.data)) as {
      type: string;
      snapshot?: Snapshot;
      message?: string;
      playerId?: string;
    };
    if (message.type === "error") {
      setError(message.message ?? "error");
      return;
    }
    if (message.type === "welcome" && message.playerId) {
      playerId = message.playerId;
      localStorage.setItem("coup.player", playerId);
    }
    if (message.type === "snapshot" && message.snapshot) {
      snapshot = message.snapshot;
      setError("");
      render();
    }
  });
  socket.addEventListener("close", () => {
    statusEl.textContent = "Disconnected. Reconnecting...";
    window.setTimeout(() => {
      if (sessionToken) {
        connect();
      }
    }, 400);
  });
}

function send(payload: unknown): void {
  socket?.send(JSON.stringify(payload));
}

function sendCommand(command: Command): void {
  send({
    type: "command",
    commandId: crypto.randomUUID(),
    command,
    windowId: snapshot?.windowId ?? 0,
    turnId: snapshot?.turn ?? 0,
  });
}

function remember(data: Record<string, string>): void {
  sessionToken = data.sessionToken ?? "";
  playerId = data.playerId ?? "";
  localStorage.setItem("coup.session", sessionToken);
  localStorage.setItem("coup.player", playerId);
  localStorage.setItem("coup.room", data.roomCode ?? "");
  history.replaceState(null, "", data.joinPath ?? location.pathname);
  connect();
}

function playerName(id: string | null): string {
  if (!id || !snapshot) {
    return "";
  }
  return snapshot.players.find((player) => player.id === id)?.name ?? id;
}

function title(role: string): string {
  return role.charAt(0).toUpperCase() + role.slice(1);
}

function labelFor(command: Command): string {
  switch (command.kind) {
    case "income":
      return "Income";
    case "foreignAid":
      return "Foreign aid";
    case "tax":
      return "Tax (Duke)";
    case "exchange":
      return "Exchange (Ambassador)";
    case "coup":
      return `Coup ${playerName(command.target)}`;
    case "assassinate":
      return `Assassinate ${playerName(command.target)}`;
    case "steal":
      return `Steal from ${playerName(command.target)}`;
    case "challenge":
      return "Challenge";
    case "pass":
      return "Pass";
    case "block":
      return `Block as ${title(command.role)}`;
    case "prove": {
      const card = snapshot?.you?.cards[command.influenceIndex];
      return `Prove ${title(card?.role ?? "claim")}`;
    }
    case "concede":
      return "Concede";
    case "reveal": {
      const card = snapshot?.you?.cards[command.influenceIndex];
      return `Reveal ${title(card?.role ?? "card")}`;
    }
    case "returnCards":
      return "Return cards";
  }
}

function addButton(label: string, onClick: () => void): void {
  const button = document.createElement("button");
  button.type = "button";
  button.textContent = label;
  button.addEventListener("click", onClick);
  actionsEl.append(button);
}

function renderExchange(): void {
  const you = snapshot?.you;
  if (!snapshot || !you || snapshot.phaseKind !== "awaitExchange" || !you.exchangeDrawn) {
    exchangeEl.hidden = true;
    return;
  }
  exchangeEl.hidden = false;
  const pool = [...you.cards, ...you.exchangeDrawn];
  if (keepIds.size === 0) {
    for (const card of you.cards) {
      keepIds.add(card.id);
    }
  }
  exchangePoolEl.replaceChildren();
  for (const card of pool) {
    const button = document.createElement("button");
    button.type = "button";
    button.textContent = `${keepIds.has(card.id) ? "Keep" : "Return"} ${title(card.role)}`;
    button.addEventListener("click", () => {
      if (keepIds.has(card.id)) {
        keepIds.delete(card.id);
      } else if (keepIds.size < you.cards.length) {
        keepIds.add(card.id);
      }
      renderExchange();
    });
    exchangePoolEl.append(button);
  }
}

function render(): void {
  if (!snapshot) {
    return;
  }
  lobbyEl.hidden = true;
  tableEl.hidden = false;
  const joinUrl = `${location.origin}${snapshot.joinPath}`;
  statusEl.textContent = snapshot.phaseLabel;
  roomlineEl.textContent = `Room ${snapshot.roomCode} · ${joinUrl}`;
  promptEl.textContent =
    snapshot.waitingOn.length > 0
      ? `Waiting on: ${snapshot.waitingOn.map(playerName).join(", ")}`
      : snapshot.phaseKind === "gameOver"
        ? snapshot.phaseLabel
        : "";
  const you = snapshot.you;
  if (!you) {
    youEl.textContent = "";
  } else if (you.role === "spectator") {
    youEl.textContent = "You are spectating. Hidden cards stay hidden.";
  } else {
    const cards = you.cards.map((card) => title(card.role)).join(", ") || "(none)";
    const drawn = you.exchangeDrawn
      ? ` · drawn: ${you.exchangeDrawn.map((card) => title(card.role)).join(", ")}`
      : "";
    youEl.textContent = `Your cards: ${cards}${drawn}`;
  }

  playersEl.replaceChildren();
  for (const player of snapshot.players) {
    const row = document.createElement("tr");
    const revealed = player.revealed.map((card) => title(card.role)).join(", ") || "-";
    const flags = [
      player.id === you?.id ? "you" : "",
      player.host ? "host" : "",
      player.bot ? "bot" : "",
      player.connected ? "online" : "offline",
      player.alive ? "" : "out",
      snapshot.waitingOn.includes(player.id) ? "to-act" : "",
    ]
      .filter(Boolean)
      .join(" ");
    row.innerHTML = `<td></td><td></td><td></td><td></td><td></td>`;
    const cells = row.querySelectorAll("td");
    cells[0]!.textContent = player.name;
    cells[1]!.textContent = snapshot.started ? String(player.coins) : "-";
    cells[2]!.textContent = snapshot.started ? `${player.influenceCount} face-down` : "-";
    cells[3]!.textContent = revealed;
    cells[4]!.textContent = flags;
    playersEl.append(row);
  }

  actionsEl.replaceChildren();
  const isHost = you?.role === "player" && snapshot.hostId === you.id;
  if (isHost && !snapshot.started) {
    addButton("Add bot", () => send({ type: "addBot" }));
    addButton("Start game", () => send({ type: "start" }));
    for (const player of snapshot.players.filter((entry) => entry.bot)) {
      addButton(`Remove ${player.name}`, () => send({ type: "removeBot", botId: player.id }));
    }
  }
  if (isHost && snapshot.phaseKind === "gameOver") {
    addButton("Rematch", () => send({ type: "rematch" }));
  }

  const exchanging = snapshot.phaseKind === "awaitExchange" && you?.exchangeDrawn;
  if (!exchanging) {
    keepIds = new Set();
    for (const command of snapshot.legal) {
      if (command.kind === "returnCards") {
        continue;
      }
      addButton(labelFor(command), () => sendCommand(command));
    }
  }
  renderExchange();

  logEl.replaceChildren();
  snapshot.log.forEach((line) => {
    const item = document.createElement("li");
    item.textContent = line;
    logEl.append(item);
  });
  logEl.scrollTop = logEl.scrollHeight;
}

exchangeConfirmEl.addEventListener("click", () => {
  const you = snapshot?.you;
  if (!you?.exchangeDrawn) {
    return;
  }
  const pool = [...you.cards, ...you.exchangeDrawn];
  const returned = pool.filter((card) => !keepIds.has(card.id)).map((card) => card.id);
  if (returned.length !== 2 || keepIds.size !== you.cards.length) {
    setError("Keep the same number of cards you started with.");
    return;
  }
  const first = returned[0];
  const second = returned[1];
  if (!first || !second) {
    return;
  }
  sendCommand({ kind: "returnCards", cardIds: [first, second] });
});

document.querySelector("#create")?.addEventListener("click", () => {
  void post("/api/rooms", { name: nameEl.value })
    .then(remember)
    .catch((error: unknown) => setError(error instanceof Error ? error.message : "create failed"));
});

document.querySelector("#join")?.addEventListener("click", () => {
  const code = codeEl.value.trim().toUpperCase();
  void post(`/api/rooms/${code}/join`, { name: nameEl.value })
    .then(remember)
    .catch((error: unknown) => setError(error instanceof Error ? error.message : "join failed"));
});

document.querySelector("#spectate")?.addEventListener("click", () => {
  const code = codeEl.value.trim().toUpperCase();
  void post(`/api/rooms/${code}/spectate`, { name: nameEl.value })
    .then(remember)
    .catch((error: unknown) => setError(error instanceof Error ? error.message : "spectate failed"));
});

const pathCode = location.pathname.match(/^\/r\/([A-Za-z]{4})$/);
if (pathCode?.[1]) {
  codeEl.value = pathCode[1].toUpperCase();
}

if (sessionToken && localStorage.getItem("coup.room")) {
  connect();
}
