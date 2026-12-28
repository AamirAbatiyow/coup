type Legal =
  | { type: "action"; action: string; targetId?: string }
  | { type: "challenge" }
  | { type: "block"; character: string }
  | { type: "pass" }
  | { type: "lose_influence"; cardId: string }
  | { type: "exchange"; keepIds: [string, string] };

type Snapshot = {
  roomCode: string;
  joinPath: string;
  phase: string;
  hostId: string;
  you: {
    id: string;
    role: "player" | "spectator";
    cards: Array<{ id: string; character: string }>;
    exchangePool: Array<{ id: string; character: string }> | null;
  } | null;
  players: Array<{
    id: string;
    name: string;
    coins: number;
    influence: number;
    revealed: Array<{ id: string; character: string }>;
    alive: boolean;
    connected: boolean;
    host: boolean;
  }>;
  currentActorId: string | null;
  pending: {
    window: "action" | "block" | null;
    actorId: string;
    action: string;
    targetId: string | null;
    claim: string | null;
    blockerId: string | null;
    blockClaim: string | null;
    waitingOn: string[];
  } | null;
  influenceLossPlayerId: string | null;
  exchangePlayerId: string | null;
  winnerId: string | null;
  log: string[];
  legal: Legal[];
  started: boolean;
};

const statusEl = document.querySelector("#status") as HTMLParagraphElement;
const lobbyEl = document.querySelector("#lobby") as HTMLElement;
const tableEl = document.querySelector("#table") as HTMLElement;
const nameEl = document.querySelector("#name") as HTMLInputElement;
const codeEl = document.querySelector("#code") as HTMLInputElement;
const errorEl = document.querySelector("#error") as HTMLParagraphElement;
const roomlineEl = document.querySelector("#roomline") as HTMLParagraphElement;
const youEl = document.querySelector("#you") as HTMLParagraphElement;
const playersEl = document.querySelector("#players") as HTMLPreElement;
const actionsEl = document.querySelector("#actions") as HTMLDivElement;
const logEl = document.querySelector("#log") as HTMLOListElement;

let socket: WebSocket | null = null;
let snapshot: Snapshot | null = null;
let sessionToken = localStorage.getItem("coup.session") ?? "";
let playerId = localStorage.getItem("coup.player") ?? "";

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

function render(): void {
  if (!snapshot) {
    return;
  }
  lobbyEl.hidden = true;
  tableEl.hidden = false;
  const joinUrl = `${location.origin}${snapshot.joinPath}`;
  statusEl.textContent = `${snapshot.phase}${snapshot.winnerId ? ` · winner ${playerName(snapshot.winnerId)}` : ""}`;
  roomlineEl.textContent = `Room ${snapshot.roomCode} · ${joinUrl}`;
  const you = snapshot.you;
  if (!you) {
    youEl.textContent = "";
  } else if (you.role === "spectator") {
    youEl.textContent = "You are spectating. Hidden cards stay hidden.";
  } else {
    const cards = you.cards.map((card) => card.character).join(", ") || "(none)";
    const pool = you.exchangePool
      ? ` · exchange pool: ${you.exchangePool.map((card) => `${card.character}:${card.id}`).join(", ")}`
      : "";
    youEl.textContent = `You: ${cards}${pool}`;
  }
  playersEl.textContent = snapshot.players
    .map((player) => {
      const revealed = player.revealed.map((card) => card.character).join(",") || "-";
      const flags = [
        player.host ? "host" : "",
        player.connected ? "online" : "offline",
        player.alive ? "" : "out",
        player.id === snapshot?.currentActorId ? "to-act" : "",
      ]
        .filter(Boolean)
        .join(" ");
      return `${player.name}  coins=${player.coins}  influence=${player.influence}  revealed=${revealed}  ${flags}`;
    })
    .join("\n");

  actionsEl.replaceChildren();
  if (you?.role === "player" && snapshot.hostId === you.id && !snapshot.started) {
    const start = document.createElement("button");
    start.type = "button";
    start.textContent = "Start game";
    start.addEventListener("click", () => send({ type: "start" }));
    actionsEl.append(start);
  }
  if (you?.role === "player" && snapshot.hostId === you.id && snapshot.phase === "GameOver") {
    const rematch = document.createElement("button");
    rematch.type = "button";
    rematch.textContent = "Rematch";
    rematch.addEventListener("click", () => send({ type: "rematch" }));
    actionsEl.append(rematch);
  }
  for (const command of snapshot.legal) {
    const button = document.createElement("button");
    button.type = "button";
    button.textContent = labelFor(command);
    button.addEventListener("click", () => send({ type: "command", command }));
    actionsEl.append(button);
  }
  if (snapshot.pending) {
    const wait = snapshot.pending.waitingOn.map(playerName).join(", ");
    const line = document.createElement("p");
    line.textContent = `Waiting on: ${wait || "(resolving)"}`;
    actionsEl.append(line);
  }

  logEl.replaceChildren();
  for (const line of snapshot.log) {
    const item = document.createElement("li");
    item.textContent = line;
    logEl.append(item);
  }
}

function labelFor(command: Legal): string {
  if (command.type === "action") {
    const names: Record<string, string> = {
      income: "Income",
      foreign_aid: "Foreign aid",
      coup: "Coup",
      tax: "Tax",
      assassinate: "Assassinate",
      steal: "Steal",
      exchange: "Exchange",
    };
    const target = command.targetId ? ` ${playerName(command.targetId)}` : "";
    return `${names[command.action] ?? command.action}${target}`;
  }
  if (command.type === "block") {
    return `Block as ${command.character}`;
  }
  if (command.type === "lose_influence") {
    const card = snapshot?.you?.cards.find((entry) => entry.id === command.cardId);
    return `Reveal ${card?.character ?? command.cardId}`;
  }
  if (command.type === "exchange") {
    const pool = snapshot?.you?.exchangePool ?? [];
    const names = command.keepIds.map((id) => pool.find((card) => card.id === id)?.character ?? id);
    return `Keep ${names.join(" + ")}`;
  }
  if (command.type === "challenge") {
    return "Challenge";
  }
  return "Pass";
}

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
