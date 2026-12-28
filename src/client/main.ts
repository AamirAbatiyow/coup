import type { GameCommand, GameView } from "../game/types.js";
import type { ClientMessage, RoomView, ServerMessage } from "../shared/protocol.js";

type Session = {
  code: string;
  token: string;
  name: string;
};

const found = document.querySelector("#app");
if (!(found instanceof HTMLElement)) {
  throw new Error("Missing #app");
}
const app = found;

let socket: WebSocket | null = null;
let view: RoomView | null = null;
let error = "";
let session: Session | null = readSession();
const inviteCode = codeFromPath();

connect();
render();

function connect(): void {
  const protocol = location.protocol === "https:" ? "wss" : "ws";
  socket = new WebSocket(`${protocol}://${location.host}/ws`);
  socket.addEventListener("open", () => {
    if (session) {
      send({ type: "join", code: session.code, name: session.name, token: session.token });
    }
  });
  socket.addEventListener("message", (event) => {
    const message = JSON.parse(String(event.data)) as ServerMessage;
    if (message.type === "welcome") {
      const name = session?.name ?? currentName();
      session = { code: message.code, token: message.token, name };
      writeSession(session);
      history.replaceState(null, "", `/r/${message.code}`);
      error = "";
    } else if (message.type === "state") {
      view = message.view;
      error = "";
    } else {
      error = message.error;
    }
    render();
  });
  socket.addEventListener("close", () => {
    error = "Disconnected. Reconnecting.";
    render();
    setTimeout(connect, 500);
  });
}

function send(message: ClientMessage): void {
  if (!socket || socket.readyState !== WebSocket.OPEN) {
    error = "Not connected";
    render();
    return;
  }
  socket.send(JSON.stringify(message));
}

function render(): void {
  app.replaceChildren();
  app.append(text("h1", "Coup"));
  if (error) {
    app.append(text("p", error));
  }
  if (!view) {
    app.append(homeForm());
    return;
  }
  if (view.kind === "lobby") {
    app.append(lobbyView(view));
    return;
  }
  app.append(playView(view));
}

function homeForm(): HTMLElement {
  const wrap = document.createElement("div");
  const name = input("name", "Display name", session?.name ?? "");
  const code = input("code", "Room code", inviteCode ?? session?.code ?? "");
  const create = button("Create room", () => {
    session = { code: "", token: "", name: name.value.trim() };
    send({ type: "create", name: name.value.trim() });
  });
  const join = button("Join room", () => {
    session = { code: code.value.trim().toUpperCase(), token: "", name: name.value.trim() };
    send({ type: "join", code: code.value.trim(), name: name.value.trim() });
  });
  wrap.append(name, create, document.createElement("br"), code, join);
  return wrap;
}

function lobbyView(room: Extract<RoomView, { kind: "lobby" }>): HTMLElement {
  const wrap = document.createElement("div");
  wrap.append(text("p", `Room ${room.code}`));
  wrap.append(text("p", inviteLink(room.code)));
  wrap.append(button("Copy invite link", () => {
    void navigator.clipboard.writeText(inviteLink(room.code));
  }));
  wrap.append(playerTable(room));
  if (room.canStart) {
    wrap.append(button("Start game", () => send({ type: "start" })));
  } else {
    wrap.append(text("p", "Waiting for the host to start. Need 2 to 6 players."));
  }
  return wrap;
}

function playView(room: Extract<RoomView, { kind: "play" }>): HTMLElement {
  const wrap = document.createElement("div");
  const game = room.game;
  wrap.append(text("p", `Room ${room.code}`));
  wrap.append(text("p", banner(game, room.players)));
  wrap.append(gameTable(game, room.players));
  wrap.append(text("h2", "Your hand"));
  wrap.append(text("p", game.self.hand.map(cardLabel).join(", ") || "No cards"));
  wrap.append(actions(game));
  if (room.canRematch) {
    wrap.append(button("Rematch", () => send({ type: "rematch" })));
  }
  wrap.append(text("h2", "Log"));
  const log = document.createElement("ol");
  for (const event of game.log) {
    const item = document.createElement("li");
    item.textContent = formatLog(event, room);
    log.append(item);
  }
  wrap.append(log);
  return wrap;
}

function actions(game: GameView): HTMLElement {
  const wrap = document.createElement("div");
  wrap.append(text("h2", "Actions"));
  if (game.phase.kind === "awaitingExchange" && game.phase.exchange.visible) {
    wrap.append(exchangePicker(game));
    return wrap;
  }
  if (game.legalCommands.length === 0) {
    wrap.append(text("p", "Waiting."));
    return wrap;
  }
  for (const command of game.legalCommands) {
    if (command.kind === "exchangeReturn") {
      continue;
    }
    wrap.append(button(commandLabel(command, game), () => send({ type: "command", command })));
  }
  return wrap;
}

function exchangePicker(game: GameView): HTMLElement {
  const wrap = document.createElement("div");
  if (game.phase.kind !== "awaitingExchange" || !game.phase.exchange.visible) {
    return wrap;
  }
  const exchange = game.phase.exchange;
  wrap.append(text("p", "Choose cards to return to the court."));
  const selected = new Set<string>();
  for (const card of exchange.options) {
    const label = document.createElement("label");
    const box = document.createElement("input");
    box.type = "checkbox";
    box.addEventListener("change", () => {
      if (box.checked) {
        selected.add(card.id);
      } else {
        selected.delete(card.id);
      }
    });
    label.append(box, document.createTextNode(` ${card.character}`));
    wrap.append(label, document.createElement("br"));
  }
  wrap.append(
    button("Return selected", () => {
      send({
        type: "command",
        command: {
          kind: "exchangeReturn",
          cardIds: exchange.options.filter((card) => selected.has(card.id)).map((card) => card.id),
        },
      });
    }),
  );
  return wrap;
}

function gameTable(game: GameView, seats: Extract<RoomView, { kind: "play" }>["players"]): HTMLElement {
  const table = document.createElement("table");
  table.border = "1";
  const head = document.createElement("tr");
  for (const title of ["Player", "Coins", "Cards", "Alive", "Connected", "Turn"]) {
    head.append(text("th", title));
  }
  table.append(head);
  for (const player of game.players) {
    const seat = seats.find((item) => item.id === player.id);
    const row = document.createElement("tr");
    const cards = player.cards
      .map((card) => (card.visibility === "revealed" ? card.character : "face-down"))
      .join(", ");
    row.append(
      text("td", player.id === game.you ? `${player.name} (you)` : player.name),
      text("td", String(player.coins)),
      text("td", cards),
      text("td", player.alive ? "yes" : "no"),
      text("td", seat?.connected ? "yes" : "no"),
      text("td", game.actorId === player.id ? "yes" : ""),
    );
    table.append(row);
  }
  return table;
}

function playerTable(room: Extract<RoomView, { kind: "lobby" }>): HTMLElement {
  const table = document.createElement("table");
  table.border = "1";
  const head = document.createElement("tr");
  for (const title of ["Player", "Host", "Connected"]) {
    head.append(text("th", title));
  }
  table.append(head);
  for (const player of room.players) {
    const row = document.createElement("tr");
    row.append(
      text("td", player.id === room.you ? `${player.name} (you)` : player.name),
      text("td", player.host ? "yes" : ""),
      text("td", player.connected ? "yes" : "no"),
    );
    table.append(row);
  }
  return table;
}

function banner(game: GameView, seats: Extract<RoomView, { kind: "play" }>["players"]): string {
  const name = (id: string) => seats.find((seat) => seat.id === id)?.name ?? id;
  const phase = game.phase;
  switch (phase.kind) {
    case "awaitingAction":
      return `${name(phase.actorId)} to act`;
    case "awaitingChallenge":
      return `${name(game.actorId)} claimed ${phase.action.kind}. Pending: ${phase.pendingPlayerIds.map(name).join(", ") || "none"}. Passed: ${phase.passedPlayerIds.map(name).join(", ") || "none"}.`;
    case "awaitingBlock":
      return `${phase.action.kind} can be blocked. Pending: ${phase.pendingPlayerIds.map(name).join(", ") || "none"}. Passed: ${phase.passedPlayerIds.map(name).join(", ") || "none"}.`;
    case "awaitingBlockChallenge":
      return `${name(phase.block.blockerId)} blocked with ${phase.block.claim}. Pending: ${phase.pendingPlayerIds.map(name).join(", ") || "none"}.`;
    case "awaitingProof":
      return `${name(phase.challengedId)} must prove or concede.`;
    case "awaitingLoseInfluence":
      return `${name(phase.playerId)} must lose influence.`;
    case "awaitingExchange":
      return `${name(phase.exchange.playerId)} is exchanging.`;
    case "gameOver":
      return `${name(phase.winnerId)} wins.`;
    default: {
      const exhaustive: never = phase;
      return exhaustive;
    }
  }
}

function commandLabel(command: GameCommand, game: GameView): string {
  const target =
    "targetId" in command
      ? game.players.find((player) => player.id === command.targetId)?.name ?? command.targetId
      : "";
  switch (command.kind) {
    case "income":
      return "Income (+1)";
    case "foreignAid":
      return "Foreign aid (+2)";
    case "tax":
      return "Tax (Duke, +3)";
    case "exchange":
      return "Exchange (Ambassador)";
    case "coup":
      return `Coup ${target} (-7)`;
    case "assassinate":
      return `Assassinate ${target} (-3)`;
    case "steal":
      return `Steal from ${target}`;
    case "pass":
      return "Pass";
    case "challenge":
      return "Challenge";
    case "block":
      return `Block as ${command.claim}`;
    case "prove": {
      const card = game.self.hand.find((item) => item.id === command.cardId);
      return `Prove ${card?.character ?? "card"}`;
    }
    case "concede":
      return "Concede challenge";
    case "loseInfluence": {
      const card = game.self.hand.find((item) => item.id === command.cardId);
      return `Reveal ${card?.character ?? "card"}`;
    }
    case "exchangeReturn":
      return "Return cards";
    default: {
      const exhaustive: never = command;
      return exhaustive;
    }
  }
}

function cardLabel(card: GameView["self"]["hand"][number]): string {
  return card.revealed ? `${card.character} (revealed)` : card.character;
}

function formatLog(
  event: GameView["log"][number],
  room: Extract<RoomView, { kind: "play" }>,
): string {
  const name = (id: string) => room.players.find((player) => player.id === id)?.name ?? id;
  switch (event.kind) {
    case "gameStarted":
      return `${name(event.actorId)} starts.`;
    case "action":
      return `${name(event.actorId)} chose ${event.action.kind}.`;
    case "pass":
      return `${name(event.playerId)} passed.`;
    case "challenge":
      return `${name(event.challengerId)} challenged ${name(event.challengedId)}.`;
    case "block":
      return `${name(event.blockerId)} blocked as ${event.claim}.`;
    case "prove":
      return `${name(event.playerId)} proved ${event.character}.`;
    case "challengeFailed":
      return `${name(event.playerId)} failed the challenge.`;
    case "loseInfluence":
      return `${name(event.playerId)} revealed ${event.character}.`;
    case "eliminated":
      return `${name(event.playerId)} is out.`;
    case "coins":
      return `${name(event.playerId)} now has ${event.coins} coins.`;
    case "steal":
      return `${name(event.actorId)} stole ${event.amount} from ${name(event.targetId)}.`;
    case "exchange":
      return `${name(event.playerId)} exchanged cards.`;
    case "refund":
      return `${name(event.playerId)} got ${event.amount} coins back.`;
    case "turn":
      return `${name(event.actorId)} to act.`;
    case "winner":
      return `${name(event.winnerId)} wins.`;
    default: {
      const exhaustive: never = event;
      return exhaustive;
    }
  }
}

function inviteLink(code: string): string {
  return `${location.origin}/r/${code}`;
}

function currentName(): string {
  const field = document.querySelector("input[name=name]");
  return field instanceof HTMLInputElement ? field.value.trim() : session?.name ?? "Player";
}

function codeFromPath(): string | null {
  const match = location.pathname.match(/^\/r\/([A-Za-z0-9]{4,6})$/);
  return match?.[1]?.toUpperCase() ?? null;
}

function readSession(): Session | null {
  const raw = localStorage.getItem("coup.session");
  if (!raw) {
    return null;
  }
  try {
    const parsed = JSON.parse(raw) as Session;
    if (parsed.code && parsed.token && parsed.name) {
      return parsed;
    }
  } catch {
    return null;
  }
  return null;
}

function writeSession(value: Session): void {
  localStorage.setItem("coup.session", JSON.stringify(value));
}

function text(tag: string, value: string): HTMLElement {
  const node = document.createElement(tag);
  node.textContent = value;
  return node;
}

function input(name: string, placeholder: string, value: string): HTMLInputElement {
  const node = document.createElement("input");
  node.name = name;
  node.placeholder = placeholder;
  node.value = value;
  return node;
}

function button(label: string, onClick: () => void): HTMLButtonElement {
  const node = document.createElement("button");
  node.type = "button";
  node.textContent = label;
  node.addEventListener("click", onClick);
  return node;
}
