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

function waitFor(client, predicate, label) {
  const started = Date.now();
  return new Promise((resolve, reject) => {
    const timer = setInterval(() => {
      const found = [...client.messages].reverse().find(predicate);
      if (found) {
        clearInterval(timer);
        resolve(found);
      } else if (Date.now() - started > 3000) {
        clearInterval(timer);
        reject(new Error(`Timed out waiting for ${label}`));
      }
    }, 20);
  });
}

function send(client, message) {
  client.socket.send(JSON.stringify(message));
}

function playView(message) {
  return message.type === "state" && message.view.kind === "play";
}

const health = await fetch(`${base}/health`);
if (!health.ok) {
  throw new Error("health check failed");
}

const host = await connect();
send(host, { type: "create", name: "Aamir" });
const hostWelcome = await waitFor(host, (message) => message.type === "welcome", "host welcome");

const guest = await connect();
send(guest, { type: "join", code: hostWelcome.code, name: "Sam" });
const guestWelcome = await waitFor(guest, (message) => message.type === "welcome", "guest welcome");

send(host, { type: "start" });
let hostPlay = await waitFor(host, playView, "host play");
let guestPlay = await waitFor(guest, playView, "guest play");

if (hostPlay.view.game.players.some((player) => player.id !== hostPlay.view.you && player.cards.some((card) => card.visibility !== "hidden"))) {
  throw new Error("host saw another player's hidden cards");
}
if ("court" in hostPlay.view.game) {
  throw new Error("court leaked");
}

const actor = hostPlay.view.game.actorId === hostPlay.view.you ? host : guest;
const other = actor === host ? guest : host;
send(actor, { type: "command", command: { kind: "income" } });
await waitFor(actor, (message) => playView(message) && message.view.game.log.some((event) => event.kind === "action" && event.action.kind === "income"), "income");

guest.socket.close();
const rejoined = await connect();
send(rejoined, {
  type: "join",
  code: guestWelcome.code,
  name: "Sam",
  token: guestWelcome.token,
});
const restored = await waitFor(rejoined, playView, "reconnect");
if (restored.view.you !== guestWelcome.playerId) {
  throw new Error("reconnect did not restore the same seat");
}

hostPlay = await waitFor(host, playView, "host after reconnect");
const nextActor = hostPlay.view.game.actorId === hostPlay.view.you ? host : rejoined;
const nextOther = nextActor === host ? rejoined : host;
send(nextActor, { type: "command", command: { kind: "tax" } });
await waitFor(nextOther, (message) => playView(message) && message.view.game.phase.kind === "awaitingChallenge", "tax challenge window");
send(nextOther, { type: "command", command: { kind: "challenge" } });
const proofOrLoss = await waitFor(
  nextActor,
  (message) =>
    playView(message) &&
    (message.view.game.phase.kind === "awaitingProof" ||
      message.view.game.phase.kind === "awaitingLoseInfluence" ||
      message.view.game.phase.kind === "awaitingAction"),
  "challenge resolution",
);
if (proofOrLoss.view.game.phase.kind === "awaitingProof") {
  const prove = proofOrLoss.view.game.legalCommands.find((command) => command.kind === "prove");
  if (prove) {
    send(nextActor, { type: "command", command: prove });
  } else {
    send(nextActor, { type: "command", command: { kind: "concede" } });
  }
}

console.log(JSON.stringify({
  ok: true,
  code: hostWelcome.code,
  reconnectSeat: restored.view.you,
  health: await health.text(),
}, null, 2));

host.socket.close();
rejoined.socket.close();
