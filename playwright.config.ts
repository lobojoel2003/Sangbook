import { defineConfig, devices } from "@playwright/test";
import os from "node:os";
import path from "node:path";

// Each run gets fresh ledgers so tests never depend on leftovers.
const run = path.join(os.tmpdir(), `sangbook-e2e-${Date.now()}`);
const bridge = process.env.SANGBOOK_BIN ? `${process.env.SANGBOOK_BIN} bridge` : "cargo run -q -p sangbook-cli -- bridge";
const pinned = "--now 2026-12-17T14:20:00 --static dist";

export default defineConfig({
  testDir: "e2e",
  timeout: 60_000,
  fullyParallel: false,
  workers: 1,
  reporter: process.env.CI ? [["github"], ["list"]] : "list",
  use: {
    ...devices["Desktop Chrome"],
    viewport: { width: 1440, height: 900 },
    trace: "off",
  },
  webServer: [
    {
      command: `${bridge} --demo --data-dir ${path.join(run, "demo")} --port 1431 ${pinned}`,
      url: "http://127.0.0.1:1431/health",
      timeout: 600_000,
      reuseExistingServer: false,
    },
    {
      command: `${bridge} --fast-kdf --data-dir ${path.join(run, "fresh")} --port 1432 ${pinned}`,
      url: "http://127.0.0.1:1432/health",
      timeout: 600_000,
      reuseExistingServer: false,
    },
  ],
});
