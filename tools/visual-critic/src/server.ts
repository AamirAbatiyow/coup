import { createCoupServer } from "../../../src/server/index.js";

export type BootedServer = {
  url: string;
  port: number;
  close: () => Promise<void>;
};

export async function bootCoupServer(): Promise<BootedServer> {
  const server = createCoupServer({
    botDelayMs: 180,
    responseTimeoutMs: 60_000,
  });

  await new Promise<void>((resolve, reject) => {
    server.httpServer.once("error", reject);
    server.httpServer.listen(0, "127.0.0.1", () => resolve());
  });

  const address = server.httpServer.address();
  if (!address || typeof address === "string") {
    throw new Error("Coup server did not bind a TCP port");
  }

  const close = async () => {
    for (const client of server.wss.clients) {
      client.terminate();
    }
    server.wss.close();
    server.httpServer.closeAllConnections();
    await new Promise<void>((resolve, reject) => {
      server.httpServer.close((err) => (err ? reject(err) : resolve()));
    });
  };

  return {
    url: `http://127.0.0.1:${address.port}`,
    port: address.port,
    close,
  };
}

export async function waitForHealth(url: string, timeoutMs = 8_000): Promise<void> {
  const started = Date.now();
  while (Date.now() - started < timeoutMs) {
    try {
      const res = await fetch(`${url}/health`);
      if (res.ok) return;
    } catch {
      // Server still starting.
    }
    await new Promise((resolve) => setTimeout(resolve, 50));
  }
  throw new Error(`Coup server at ${url} did not become healthy`);
}
