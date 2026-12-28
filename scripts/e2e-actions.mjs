import WebSocket from "ws";

const base = process.env.COUP_URL ?? "http://127.0.0.1:3000";
const wsUrl = base.replace("http", "ws") + "/ws";

function connect() {
  const socket = new WebSocket(wsUrl);
  const messages = [];
  socket.on("message", (data) => messages.push(JSON.parse(String(data))));
  return new Promise((resolve, reject) => {
    socket.once("open", () => resolve({ socket, messages }));
    socket.once("error", reject);
  });
}

function latest(client) {
  return [...client.messages].reverse().find((message) => message.type === "state");
}

function waitFor(client, predicate, label) {
  const started = Date.now();
  return new Promise((resolve, reject) => {
    const timer = setInterval(() => {
      const found = [...client.messages].reverse().find(predicate);
      if (found) {
        clearInterval(timer);
        resolve(found);
      } else if (Date.now() - started > 4000) {
        clearInterval(timer);
        reject(new Error(`Timed out waiting for ${label}: ${JSON.stringify(latest(client))} `));
      }
    }, 20);
  });
}

function send(client, message) {
  client.socket.send(JSON.stringify(message));
}

function play(client) {
  const state = latest(client);
  if (!state || state.view.kind !== "play") {
    throw new Error("Expected play view");
  }
  return state.view;
}

async function passIfNeeded(clients) {
  for (const client of clients) {
    const view = play(client);
    const pass = view.game.legalCommands.find((command) => command.kind === "pass");
    if (pass) {
      send(client, { type: "command", command: pass });
    }
  }
}

const host = await connect();
send(host, { type: "create", name: "Aamir" });
const welcome = await waitFor(host, (message) => message.type === "welcome", "welcome");
const guest = await connect();
send(guest, { type: "join", code: welcome.code, name: "Sam" });
await waitFor(guest, (message) => message.type === "welcome", "guest");
const third = await connect();
send(third, { type: "join", code: welcome.code, name: "Lee" });
await waitFor(third, (message) => message.type === "welcome", "third");
send(host, { type: "start" });
await waitFor(host, (message) => message.type === "state" && message.view.kind === "play", "start");

const clients = [host, guest, third];
function actorClient() {
  const view = play(host);
  return clients.find((client) => play(client).you === view.game.actorId);
}

async function act(command) {
  const actor = actorClient();
  send(actor, { type: "command", command });
  await waitFor(host, (message) => message.type === "state" && message.view.kind === "play", "after action");
}

await act({ kind: "income" });
await act({ kind: "income" });
await act({ kind: "income" });

const exchanger = actorClient();
const exchangeTarget = play(exchanger);
send(exchanger, { type: "command", command: { kind: "exchange" } });
await waitFor(host, (message) => message.type === "state" && message.view.kind === "play" && message.view.game.phase.kind === "awaitingChallenge", "exchange challenge");
await passIfNeeded(clients);
await passIfNeeded(clients);
const exchangeView = await waitFor(
  exchanger,
  (message) => message.type === "state" && message.view.kind === "play" && message.view.game.phase.kind === "awaitingExchange",
  "exchange picker",
);
const exchange = exchangeView.view.game.phase.exchange;
if (!exchange.visible) {
  throw new Error("Exchanger cannot see drawn cards");
}
const hiddenCount = exchangeView.view.game.self.hand.filter((card) => !card.revealed).length;
send(exchanger, {
  type: "command",
  command: {
    kind: "exchangeReturn",
    cardIds: exchange.options.slice(0, exchange.options.length - hiddenCount).map((card) => card.id),
  },
});
await waitFor(host, (message) => message.type === "state" && message.view.kind === "play" && message.view.game.phase.kind === "awaitingAction", "after exchange");

while (play(host).game.players.find((player) => player.id === play(actorClient()).you).coins < 3) {
  await act({ kind: "income" });
}

const assassin = actorClient();
const target = play(assassin).game.players.find((player) => player.id !== play(assassin).you && player.alive);
send(assassin, { type: "command", command: { kind: "assassinate", targetId: target.id } });
await waitFor(host, (message) => message.type === "state" && message.view.kind === "play" && message.view.game.phase.kind === "awaitingChallenge", "assassinate challenge");
await passIfNeeded(clients);
await passIfNeeded(clients);
const targetClient = clients.find((client) => play(client).you === target.id);
await waitFor(targetClient, (message) => message.type === "state" && message.view.kind === "play" && message.view.game.phase.kind === "awaitingBlock", "assassinate block");
send(targetClient, { type: "command", command: { kind: "block", claim: "contessa" } });
await waitFor(host, (message) => message.type === "state" && message.view.kind === "play" && message.view.game.phase.kind === "awaitingBlockChallenge", "block challenge");
await passIfNeeded(clients);
await passIfNeeded(clients);
await passIfNeeded(clients);
await waitFor(host, (message) => message.type === "state" && message.view.kind === "play" && (message.view.game.phase.kind === "awaitingAction" || message.view.game.phase.kind === "awaitingLoseInfluence"), "after contessa block");

console.log(JSON.stringify({
  ok: true,
  phase: play(host).game.phase.kind,
  log: play(host).game.log.map((event) => event.kind),
}, null, 2));

for (const client of clients) {
  client.socket.close();
}
