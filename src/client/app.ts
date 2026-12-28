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
  log: string[];
  legal: Command[];
};

type Session = {
  sessionToken: string;
  playerId: string;
  roomCode: string;
  name: string;
};

const SESSION_KEY = "coup.session";

const statusEl = document.querySelector("#status") as HTMLElement;
const homeEl = document.querySelector("#home") as HTMLElement;
const lobbyEl = document.querySelector("#lobby") as HTMLElement;
const tableEl = document.querySelector("#table") as HTMLElement;
const nameEl = document.querySelector("#name") as HTMLInputElement;
const codeEl = document.querySelector("#code") as HTMLInputElement;
const errorEl = document.querySelector("#error") as HTMLElement;
const joinPanelEl = document.querySelector("#join-panel") as HTMLElement;
const inviteCodeEl = document.querySelector("#invite-code") as HTMLElement;
const lobbyCodeEl = document.querySelector("#lobby-code") as HTMLElement;
const inviteLinkEl = document.querySelector("#invite-link") as HTMLAnchorElement;
const copyStatusEl = document.querySelector("#copy-status") as HTMLElement;
const seatListEl = document.querySelector("#seat-list") as HTMLElement;
const roomChipEl = document.querySelector("#room-chip") as HTMLElement;
const leaveEl = document.querySelector("#leave") as HTMLButtonElement;
const promptEl = document.querySelector("#prompt") as HTMLElement;
const phaseEl = document.querySelector("#phase") as HTMLElement;
const opponentsEl = document.querySelector("#opponents") as HTMLElement;
const handEl = document.querySelector("#hand") as HTMLElement;
const actionsEl = document.querySelector("#actions") as HTMLElement;
const responseBarEl = document.querySelector("#response-bar") as HTMLElement;
const exchangeEl = document.querySelector("#exchange") as HTMLElement;
const exchangePoolEl = document.querySelector("#exchange-pool") as HTMLElement;
const exchangeConfirmEl = document.querySelector("#exchange-confirm") as HTMLButtonElement;
const logEl = document.querySelector("#log") as HTMLOListElement;
const selfNameEl = document.querySelector("#self-name") as HTMLElement;
const selfCoinsEl = document.querySelector("#self-coins") as HTMLElement;
const gameOverEl = document.querySelector("#game-over") as HTMLElement;
const winnerBannerEl = document.querySelector("#winner-banner") as HTMLElement;
const bluffRecapEl = document.querySelector("#bluff-recap") as HTMLOListElement;
const rematchEl = document.querySelector("#rematch") as HTMLButtonElement;
const addBotEl = document.querySelector("#add-bot") as HTMLButtonElement;
const fillBotsEl = document.querySelector("#fill-bots") as HTMLButtonElement;
const startGameEl = document.querySelector("#start-game") as HTMLButtonElement;

let socket: WebSocket | null = null;
let snapshot: Snapshot | null = null;
let session = loadSession();
let keepIds = new Set<string>();
let reconnecting = false;

function loadSession(): Session | null {
  try {
    const raw = sessionStorage.getItem(SESSION_KEY);
    return raw ? (JSON.parse(raw) as Session) : null;
  } catch {
    return null;
  }
}

function saveSession(next: Session | null): void {
  session = next;
  if (next) {
    sessionStorage.setItem(SESSION_KEY, JSON.stringify(next));
  } else {
    sessionStorage.removeItem(SESSION_KEY);
  }
}

function setError(message: string): void {
  errorEl.textContent = message;
  if (message) {
    statusEl.textContent = message;
  }
}

function cleanName(value: string): string {
  const trimmed = value.trim().replace(/\s+/g, " ").replace(/[^A-Za-z0-9 _-]/g, "");
  return (trimmed || "Player").slice(0, 24);
}

function roomFromLocation(): string {
  const query = new URLSearchParams(location.search).get("room");
  if (query && /^[A-Za-z]{4}$/.test(query)) {
    return query.toUpperCase();
  }
  const path = location.pathname.match(/^\/r\/([A-Za-z]{4})$/);
  return path?.[1]?.toUpperCase() ?? "";
}

function inviteUrl(code: string): string {
  return `${location.origin}/?room=${code}`;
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
  if (!session?.sessionToken) {
    return;
  }
  socket = new WebSocket(wsUrl());
  socket.addEventListener("open", () => {
    statusEl.textContent = "Connected";
    socket?.send(JSON.stringify({ type: "hello", sessionToken: session?.sessionToken }));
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
      if ((message.message ?? "").toLowerCase().includes("session") || message.message === "Room gone") {
        saveSession(null);
        snapshot = null;
        render();
      }
      return;
    }
    if (message.type === "welcome" && message.playerId && session) {
      saveSession({ ...session, playerId: message.playerId });
    }
    if (message.type === "snapshot" && message.snapshot) {
      snapshot = message.snapshot;
      setError("");
      render();
    }
  });
  socket.addEventListener("close", () => {
    if (!session?.sessionToken || reconnecting) {
      return;
    }
    reconnecting = true;
    statusEl.textContent = "Disconnected. Reconnecting...";
    window.setTimeout(() => {
      reconnecting = false;
      connect();
    }, 400);
  });
}

function send(payload: unknown): void {
  socket?.send(JSON.stringify(payload));
}

function sendCommand(command: Command): void {
  send({ type: "command", commandId: crypto.randomUUID(), command });
}

function remember(data: Record<string, string>, name: string): void {
  saveSession({
    sessionToken: data.sessionToken ?? "",
    playerId: data.playerId ?? "",
    roomCode: data.roomCode ?? "",
    name,
  });
  history.replaceState(null, "", data.joinPath ?? `/?room=${data.roomCode ?? ""}`);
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
      return "Foreign Aid";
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

function commandKey(command: Command): string {
  if (command.kind === "coup" || command.kind === "assassinate" || command.kind === "steal") {
    return `${command.kind}:${command.target}`;
  }
  if (command.kind === "block") {
    return `block:${command.role}`;
  }
  if (command.kind === "prove" || command.kind === "reveal") {
    return `${command.kind}:${command.influenceIndex}`;
  }
  return command.kind;
}

function makeCard(options: {
  role?: string;
  faceDown?: boolean;
  kept?: boolean;
  selectable?: boolean;
  testId?: string;
  onClick?: () => void;
}): HTMLElement {
  const node = document.createElement(options.onClick ? "button" : "div");
  if (options.onClick) {
    (node as HTMLButtonElement).type = "button";
    node.addEventListener("click", options.onClick);
  }
  node.className = `card${options.faceDown ? " back" : ""}${options.kept ? " kept" : ""}${
    options.selectable ? " selectable" : ""
  }`;
  if (options.testId) {
    node.dataset.testid = options.testId;
  }
  if (options.role) {
    node.dataset.role = options.role;
  }
  node.textContent = options.faceDown ? "Coup" : title(options.role ?? "");
  return node;
}

function addActionButton(command: Command, target: HTMLElement): void {
  const button = document.createElement("button");
  button.type = "button";
  button.textContent = labelFor(command);
  button.dataset.testid = "action";
  button.dataset.kind = command.kind;
  button.dataset.command = commandKey(command);
  if ("target" in command) {
    button.dataset.target = command.target;
  }
  if (command.kind === "block") {
    button.dataset.role = command.role;
  }
  button.addEventListener("click", () => sendCommand(command));
  target.append(button);
}

function renderHome(): void {
  homeEl.hidden = false;
  lobbyEl.hidden = true;
  tableEl.hidden = true;
  gameOverEl.hidden = true;
  leaveEl.hidden = true;
  roomChipEl.hidden = true;
  const invite = roomFromLocation();
  const playFriends = document.querySelector("#play-friends") as HTMLButtonElement | null;
  const soloQuick = document.querySelector("#solo-quick") as HTMLButtonElement | null;
  const homeActions = document.querySelector("#home-actions") as HTMLElement | null;
  const homeLede = document.querySelector("#home-lede") as HTMLElement | null;
  if (invite) {
    joinPanelEl.hidden = false;
    inviteCodeEl.textContent = invite;
    codeEl.value = invite;
    if (playFriends) playFriends.hidden = true;
    if (soloQuick) soloQuick.hidden = true;
    if (homeActions) homeActions.hidden = true;
    if (homeLede) homeLede.textContent = "Enter your name and join this table.";
    statusEl.textContent = `Join room ${invite}`;
  } else {
    joinPanelEl.hidden = true;
    if (playFriends) playFriends.hidden = false;
    if (soloQuick) soloQuick.hidden = false;
    if (homeActions) homeActions.hidden = false;
    if (homeLede) {
      homeLede.textContent =
        "Play with friends in two clicks, or jump into a 4-player table against bots.";
    }
    statusEl.textContent = "Ready";
  }
}

function renderLobby(): void {
  if (!snapshot) {
    return;
  }
  homeEl.hidden = true;
  lobbyEl.hidden = false;
  tableEl.hidden = true;
  gameOverEl.hidden = true;
  leaveEl.hidden = false;
  roomChipEl.hidden = false;
  roomChipEl.textContent = `Room ${snapshot.roomCode}`;
  lobbyCodeEl.textContent = snapshot.roomCode;
  const url = inviteUrl(snapshot.roomCode);
  inviteLinkEl.href = url;
  inviteLinkEl.textContent = url;
  const you = snapshot.you;
  const isHost = you?.role === "player" && snapshot.hostId === you.id;
  addBotEl.hidden = !isHost;
  fillBotsEl.hidden = !isHost;
  startGameEl.hidden = !isHost;
  startGameEl.disabled = snapshot.players.length < 2;
  seatListEl.replaceChildren(
    ...snapshot.players.map((player) => {
      const item = document.createElement("li");
      const flags = [
        player.name,
        player.host ? "host" : "",
        player.bot ? "bot" : "",
        player.id === you?.id ? "you" : "",
        player.connected || player.bot ? "" : "offline",
      ]
        .filter(Boolean)
        .join(" · ");
      item.textContent = flags;
      if (player.bot && isHost) {
        const remove = document.createElement("button");
        remove.type = "button";
        remove.className = "secondary";
        remove.textContent = "Remove";
        remove.addEventListener("click", () => send({ type: "removeBot", botId: player.id }));
        item.append(remove);
      }
      return item;
    }),
  );
  statusEl.textContent = "Lobby";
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
  exchangePoolEl.replaceChildren(
    ...pool.map((card) =>
      makeCard({
        role: card.role,
        kept: keepIds.has(card.id),
        selectable: true,
        testId: "exchange-card",
        onClick: () => {
          if (keepIds.has(card.id)) {
            keepIds.delete(card.id);
          } else if (keepIds.size < you.cards.length) {
            keepIds.add(card.id);
          }
          renderExchange();
        },
      }),
    ),
  );
}

function renderTable(): void {
  if (!snapshot) {
    return;
  }
  homeEl.hidden = true;
  lobbyEl.hidden = true;
  tableEl.hidden = false;
  tableEl.dataset.phase = snapshot.phaseKind;
  leaveEl.hidden = false;
  roomChipEl.hidden = false;
  roomChipEl.textContent = `Room ${snapshot.roomCode}`;
  promptEl.textContent = snapshot.phaseLabel;
  const youId = snapshot.you?.id ?? "";
  const waitingOnYou = Boolean(youId && snapshot.waitingOn.includes(youId));
  phaseEl.textContent =
    !waitingOnYou && snapshot.waitingOn.length > 0
      ? `Waiting on ${snapshot.waitingOn.map(playerName).join(", ")}`
      : "";
  const you = snapshot.you;
  const self = snapshot.players.find((player) => player.id === you?.id);
  selfNameEl.textContent = self?.name ?? "You";
  selfCoinsEl.textContent = `${self?.coins ?? 0} coins`;

  opponentsEl.replaceChildren(
    ...snapshot.players
      .filter((player) => player.id !== you?.id)
      .map((player) => {
        const seat = document.createElement("article");
        seat.className = `opponent${player.alive ? "" : " dead"}${
          snapshot?.waitingOn.includes(player.id) ? " active" : ""
        }`;
        seat.dataset.testid = "opponent";
        seat.dataset.playerId = player.id;
        const name = document.createElement("strong");
        name.textContent = player.name;
        const coins = document.createElement("div");
        coins.textContent = `${player.coins} coins`;
        const cards = document.createElement("div");
        cards.className = "opp-cards";
        for (let i = 0; i < player.influenceCount; i += 1) {
          cards.append(makeCard({ faceDown: true }));
        }
        for (const card of player.revealed) {
          cards.append(makeCard({ role: card.role }));
        }
        seat.append(name, coins, cards);
        return seat;
      }),
  );

  const losePhase = snapshot.phaseKind === "awaitLoseInfluence";
  handEl.replaceChildren(
    ...(you?.cards ?? []).map((card, index) => {
      const reveal = snapshot?.legal.find(
        (command) => command.kind === "reveal" && command.influenceIndex === index,
      );
      const prove = snapshot?.legal.find(
        (command) => command.kind === "prove" && command.influenceIndex === index,
      );
      const choice = reveal ?? prove;
      if (choice) {
        return makeCard({
          role: card.role,
          selectable: true,
          testId: "hand-card",
          onClick: () => sendCommand(choice),
        });
      }
      return makeCard({
        role: card.role,
        testId: "hand-card",
      });
    }),
  );
  if ((you?.cards.length ?? 0) === 0) {
    const note = document.createElement("p");
    note.className = "note";
    note.textContent = you?.role === "spectator" ? "Spectating." : "No influence remaining.";
    handEl.append(note);
  }

  actionsEl.replaceChildren();
  responseBarEl.replaceChildren();
  const exchanging = snapshot.phaseKind === "awaitExchange" && Boolean(you?.exchangeDrawn);
  if (!exchanging) {
    keepIds = new Set();
    for (const command of snapshot.legal) {
      if (command.kind === "returnCards") {
        continue;
      }
      const response = ["challenge", "pass", "block", "prove", "concede", "reveal"].includes(
        command.kind,
      );
      addActionButton(command, response || losePhase ? responseBarEl : actionsEl);
    }
  }
  renderExchange();

  logEl.replaceChildren(
    ...snapshot.log.map((line) => {
      const item = document.createElement("li");
      item.textContent = line;
      return item;
    }),
  );
  logEl.scrollTop = logEl.scrollHeight;

  const over = snapshot.phaseKind === "gameOver";
  gameOverEl.hidden = !over;
  if (over) {
    winnerBannerEl.textContent = `${playerName(snapshot.winnerId)} wins`;
    const recap = snapshot.log.filter((line) =>
      /challenge|prove|concede|block|reveals|claims/i.test(line),
    );
    bluffRecapEl.replaceChildren(
      ...(recap.length > 0 ? recap : ["No challenges or blocks this game."]).map((line) => {
        const item = document.createElement("li");
        item.textContent = line;
        return item;
      }),
    );
    rematchEl.hidden = you?.role !== "player";
  }
  statusEl.textContent = snapshot.phaseLabel;
}

function render(): void {
  if (!snapshot) {
    renderHome();
    return;
  }
  if (!snapshot.started) {
    renderLobby();
    return;
  }
  renderTable();
}

async function createFriendsRoom(): Promise<void> {
  const name = cleanName(nameEl.value);
  nameEl.value = name;
  const data = await post("/api/rooms", { name });
  remember(data, name);
}

async function startSolo(): Promise<void> {
  const name = cleanName(nameEl.value);
  nameEl.value = name;
  const data = await post("/api/quick", { name });
  remember(data, name);
}

async function joinRoom(code: string): Promise<void> {
  const name = cleanName(nameEl.value);
  nameEl.value = name;
  const room = code.trim().toUpperCase();
  const data = await post(`/api/rooms/${room}/join`, { name });
  remember(data, name);
}

document.querySelector("#play-friends")?.addEventListener("click", () => {
  void createFriendsRoom().catch((error: unknown) =>
    setError(error instanceof Error ? error.message : "create failed"),
  );
});

document.querySelector("#solo-quick")?.addEventListener("click", () => {
  void startSolo().catch((error: unknown) =>
    setError(error instanceof Error ? error.message : "quick play failed"),
  );
});

document.querySelector("#join-room")?.addEventListener("click", () => {
  void joinRoom(roomFromLocation() || codeEl.value).catch((error: unknown) =>
    setError(error instanceof Error ? error.message : "join failed"),
  );
});

document.querySelector("#join-manual")?.addEventListener("click", () => {
  void joinRoom(codeEl.value).catch((error: unknown) =>
    setError(error instanceof Error ? error.message : "join failed"),
  );
});

document.querySelector("#copy-invite")?.addEventListener("click", () => {
  if (!snapshot) {
    return;
  }
  const url = inviteUrl(snapshot.roomCode);
  void navigator.clipboard.writeText(url).then(
    () => {
      copyStatusEl.hidden = false;
    },
    () => {
      copyStatusEl.hidden = false;
      copyStatusEl.textContent = url;
    },
  );
});

addBotEl.addEventListener("click", () => send({ type: "addBot" }));
fillBotsEl.addEventListener("click", () => {
  if (!snapshot) {
    return;
  }
  const missing = Math.max(0, 4 - snapshot.players.length);
  for (let i = 0; i < missing; i += 1) {
    send({ type: "addBot" });
  }
});
startGameEl.addEventListener("click", () => send({ type: "start" }));
rematchEl.addEventListener("click", () => send({ type: "rematch" }));
leaveEl.addEventListener("click", () => {
  saveSession(null);
  snapshot = null;
  socket?.close();
  socket = null;
  history.replaceState(null, "", "/");
  render();
});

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

const invited = roomFromLocation();
if (invited) {
  codeEl.value = invited;
}
if (session?.name) {
  nameEl.value = session.name;
}

if (session?.sessionToken) {
  connect();
} else {
  render();
}
