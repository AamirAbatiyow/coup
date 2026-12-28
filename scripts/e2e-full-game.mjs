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

function latestPlay(client) {
  return [...client.messages].reverse().find((message) => message.type === "state" && message.view.kind === "play");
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
        reject(new Error(`Timed out waiting for ${label}`));
      }
    }, 20);
  });
}

function send(client, message) {
  client.socket.send(JSON.stringify(message));
}

function choose(view) {
  const legal = view.game.legalCommands;
  if (legal.length === 0) {
    return null;
  }
  const coup = legal.find((command) => command.kind === "coup");
  if (coup) {
    return coup;
  }
  const assassinate = legal.find((command) => command.kind === "assassinate");
  if (assassinate && view.game.players.find((player) => player.id === view.you)?.coins >= 3) {
    return assassinate;
  }
  if (view.game.phase.kind === "awaitingExchange" && view.game.phase.exchange.visible) {
    const hiddenCount = view.game.self.hand.filter((card) => !card.revealed).length;
    const options = view.game.phase.exchange.options;
    return {
      kind: "exchangeReturn",
      cardIds: options.slice(0, options.length - hiddenCount).map((card) => card.id),
    };
  }
  const prove = legal.find((command) => command.kind === "prove");
  if (prove) {
    return prove;
  }
  const lose = legal.find((command) => command.kind === "loseInfluence");
  if (lose) {
    return lose;
  }
  const pass = legal.find((command) => command.kind === "pass");
  if (pass) {
    return pass;
  }
  const tax = legal.find((command) => command.kind === "tax");
  if (tax) {
    return tax;
  }
  return legal.find((command) => command.kind === "income") ?? legal[0];
}

const host = await connect();
send(host, { type: "create", name: "Aamir" });
const welcome = await waitFor(host, (message) => message.type === "welcome", "welcome");
const guest = await connect();
send(guest, { type: "join", code: welcome.code, name: "Sam" });
await waitFor(guest, (message) => message.type === "welcome", "guest welcome");
send(host, { type: "start" });
await waitFor(host, (message) => message.type === "state" && message.view.kind === "play", "start");

const seen = new Set();
for (let step = 0; step < 80; step += 1) {
  const hostPlay = latestPlay(host);
  const guestPlay = latestPlay(guest);
  if (!hostPlay || !guestPlay) {
    throw new Error("Missing play view");
  }
  seen.add(hostPlay.view.game.phase.kind);
  if (hostPlay.view.game.phase.kind === "gameOver") {
    console.log(JSON.stringify({
      ok: true,
      winner: hostPlay.view.game.phase.winnerId,
      phases: [...seen],
      logLength: hostPlay.view.game.log.length,
    }, null, 2));
    host.socket.close();
    guest.socket.close();
    process.exit(0);
  }
  for (const client of [host, guest]) {
    const play = latestPlay(client);
    const command = play ? choose(play.view) : null;
    if (command) {
      send(client, { type: "command", command });
    }
  }
  await new Promise((resolve) => setTimeout(resolve, 30));
}

throw new Error(`Game did not finish. Phases: ${[...seen].join(", ")}`);
