import { defineConfig, devices } from "@playwright/test";

const port = Number(process.env.E2E_PORT ?? "4173");
const baseURL = `http://127.0.0.1:${port}`;
const useRust = process.env.E2E_SERVER !== "ts";

export default defineConfig({
  testDir: "tests/e2e",
  timeout: 180_000,
  expect: { timeout: 15_000 },
  fullyParallel: false,
  workers: 1,
  retries: 0,
  reporter: [["list"]],
  use: {
    baseURL,
    trace: "retain-on-failure",
    permissions: ["clipboard-read", "clipboard-write"],
  },
  webServer: {
    command: useRust
      ? `HOST=127.0.0.1 PORT=${port} BOT_DELAY_MS=40 RESPONSE_TIMEOUT_MS=180000 cargo run -p coup-server --release`
      : `HOST=127.0.0.1 PORT=${port} BOT_DELAY_MS=40 RESPONSE_TIMEOUT_MS=180000 npm run serve`,
    url: `${baseURL}/api/health`,
    reuseExistingServer: !process.env.CI,
    timeout: 180_000,
  },
  projects: [
    {
      name: "chromium",
      use: { ...devices["Desktop Chrome"] },
    },
  ],
});
