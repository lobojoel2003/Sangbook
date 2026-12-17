#!/usr/bin/env node
// Regenerates the README images in docs/images from a fictional demo ledger.
//
//   npm run build && cargo build -p sangbook-cli && npm run screenshots
//
// Needs Playwright's Chromium; PDF page images also need `pdftoppm` (poppler).

import { spawn, execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, writeFileSync, existsSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const out = path.join(root, "docs", "images");
const bin = process.env.SANGBOOK_BIN ?? path.join(root, "target", "debug", process.platform === "win32" ? "sangbook.exe" : "sangbook");
const tmp = mkdtempSync(path.join(os.tmpdir(), "sangbook-shots-"));
const NOW = "2026-12-17T14:20:00";
const SIZE = { width: 1400, height: 880 };

function bridge(port, args) {
  const p = spawn(bin, ["bridge", "--port", String(port), "--now", NOW, "--static", path.join(root, "dist"), ...args], { stdio: "ignore" });
  return p;
}

async function waitFor(url) {
  for (let i = 0; i < 200; i++) {
    try {
      if ((await fetch(url)).ok) return;
    } catch {}
    await new Promise((r) => setTimeout(r, 150));
  }
  throw new Error(`timed out waiting for ${url}`);
}

const api = (base, cmd, args = {}) => fetch(`${base}/api/${cmd}`, { method: "POST", body: JSON.stringify(args) }).then((r) => r.json());

const demo = bridge(1440, ["--demo", "--data-dir", path.join(tmp, "demo")]);
const fresh = bridge(1441, ["--fast-kdf", "--data-dir", path.join(tmp, "fresh")]);
const DEMO = "http://127.0.0.1:1440";
const FRESH = "http://127.0.0.1:1441";

try {
  await Promise.all([waitFor(`${DEMO}/health`), waitFor(`${FRESH}/health`)]);
  const browser = await chromium.launch();
  const page = await browser.newPage({ viewport: SIZE, deviceScaleFactor: 2 });
  // Toasts are transient; keep them out of the documentation images.
  await page.addInitScript(() => {
    const style = document.createElement("style");
    style.textContent = ".toasts { display: none !important; }";
    document.addEventListener("DOMContentLoaded", () => document.head.appendChild(style));
  });
  const shot = async (name) => {
    await page.waitForTimeout(450);
    await page.screenshot({ path: path.join(out, name) });
    console.log("wrote", name);
  };

  // First run.
  await page.goto(FRESH);
  await page.getByRole("radio", { name: /KY Kentucky/ }).click();
  await shot("setup.png");

  // Unlock the demo ledger.
  await page.goto(DEMO);
  await page.getByLabel("Passphrase").fill("ginseng demo");
  await page.getByRole("button", { name: "Unlock ledger" }).click();
  await page.getByRole("heading", { name: "Overview" }).waitFor();
  await shot("overview.png");

  // Buying table, mid-purchase with every check passing.
  const nav = (name) => page.getByRole("navigation").getByRole("button", { name }).click();
  await nav("Buying table");
  await page.getByTestId("sample-scan").click();
  await page.getByTestId("seller-name").waitFor();
  await page.getByRole("radio", { name: "Own land" }).click();
  await page.getByLabel("County dug").selectOption("Knott");
  await page.locator(".field", { hasText: "Month dug" }).locator("select").selectOption("11");
  await page.getByRole("radio", { name: /Dry/ }).click();
  await page.getByLabel("Training weight in pounds").fill("1.284");
  await page.getByRole("button", { name: "Place roots" }).click();
  await page.getByTestId("scale-readout").filter({ hasText: "1.284" }).waitFor();
  await page.waitForTimeout(900);
  await page.getByTestId("capture").click();
  await page.getByLabel("Price per pound").fill("640");
  await page.getByText("The seller confirms these roots were dug lawfully").click();
  await page.getByText("Everything checks out").waitFor();
  await page.mouse.move(0, 0);
  await shot("buying-table.png");

  // Record it and show the receipt.
  await page.getByTestId("record").click();
  await page.getByTestId("receipt").first().waitFor();
  await shot("receipt.png");
  await page.getByRole("button", { name: "Next seller" }).click();

  // A blocked purchase: an expired ID needs a written override.
  await page.getByLabel("Search diggers").fill("Ritchie");
  await page.getByRole("button", { name: /Corbin Ritchie/ }).click();
  await page.locator('[data-code="ID_EXPIRED"]').waitFor();
  await page.getByRole("radio", { name: /Green/ }).click();
  await page.locator(".field", { hasText: "Harvest year" }).locator("input").fill("2025");
  await page.locator('[data-code="GREEN_FROM_PRIOR_SEASON"]').waitFor();
  await page.locator('[data-code="ID_EXPIRED"]').getByRole("button", { name: "Override with a reason" }).click();
  await page.getByLabel("Override reason").fill("Saw DMV renewal receipt; new card in the mail");
  await shot("checks.png");
  await page.getByRole("button", { name: "Start over" }).click();

  await nav("Ledger");
  await shot("ledger.png");
  await nav("Certification");
  await page.getByText("KY-2026-B02").click();
  await page.getByText("Expected dry").first().waitFor();
  await shot("batch.png");
  await nav("Reports");
  await shot("reports.png");
  await nav("Settings");
  await page.getByRole("tab", { name: "State rules" }).click();
  await shot("rules.png");

  // PDFs, rendered to images when poppler is available.
  const pdfs = [
    ["purchase_form_pdf", { id: 1, copies: ["Dealer copy"] }, "form-purchase"],
    ["batch_packet_pdf", { id: 1 }, "form-packet"],
    ["report_annual_pdf", {}, "form-annual"],
  ];
  const latest = await api(DEMO, "purchases_list", { filter: { limit: 1 } });
  pdfs[0][1].id = latest.ok.items[0].id;
  for (const [cmd, args, name] of pdfs) {
    const file = path.join(tmp, `${name}.pdf`);
    await api(DEMO, cmd, { ...args, path: file });
    try {
      execFileSync("pdftoppm", ["-png", "-r", "110", "-f", "1", "-l", "1", "-singlefile", file, path.join(out, name)]);
      console.log("wrote", `${name}.png`);
    } catch {
      console.warn(`pdftoppm not found; skipped ${name}.png`);
    }
  }

  // Banner for the README header.
  const font = (pkg, file) => readFileSync(path.join(root, "node_modules", pkg, "files", file)).toString("base64");
  const logo = readFileSync(path.join(root, "public", "sangbook.svg"), "utf8");
  const html = `<!doctype html><html><head><style>
    @font-face { font-family: Fraunces; src: url(data:font/woff2;base64,${font("@fontsource-variable/fraunces", "fraunces-latin-wght-normal.woff2")}) format("woff2"); font-weight: 100 900; }
    @font-face { font-family: Inter; src: url(data:font/woff2;base64,${font("@fontsource-variable/inter", "inter-latin-wght-normal.woff2")}) format("woff2"); font-weight: 100 900; }
    html, body { margin: 0; }
    .b { width: 1280px; height: 400px; box-sizing: border-box; padding: 0 84px; display: flex; align-items: center; gap: 48px; color: #fff; font-family: Inter;
      background: radial-gradient(70% 90% at 12% 0%, rgba(255,255,255,.10), transparent 60%), radial-gradient(50% 70% at 100% 100%, rgba(214,57,47,.22), transparent 60%), linear-gradient(160deg, #1b4d39, #0b231a); }
    .b svg { width: 196px; height: 196px; flex: none; filter: drop-shadow(0 18px 36px rgba(0,0,0,.35)); }
    h1 { font-family: Fraunces; font-weight: 560; font-size: 92px; letter-spacing: -0.035em; margin: 0; line-height: 1; }
    p { font-size: 27px; color: #c9d8cf; margin: 18px 0 0; line-height: 1.35; max-width: 1000px; }
    .tags { margin-top: 26px; display: flex; gap: 10px; }
    .tags span { font-size: 15px; font-weight: 600; padding: 7px 14px; border-radius: 999px; background: rgba(255,255,255,.08); border: 1px solid rgba(255,255,255,.12); color: #dfe9e3; }
  </style></head><body><div class="b">${logo}<div><h1>Sangbook</h1><p>Purchase records and certification for licensed wild ginseng dealers.</p>
  <div class="tags"><span>Offline buying table</span><span>Encrypted ledger</span><span>19 state rule sets</span><span>Certification packets</span></div></div></div></body></html>`;
  const bannerFile = path.join(tmp, "banner.html");
  writeFileSync(bannerFile, html);
  const bp = await browser.newPage({ viewport: { width: 1280, height: 400 }, deviceScaleFactor: 2 });
  await bp.goto(`file://${bannerFile}`);
  await bp.waitForTimeout(300);
  await bp.screenshot({ path: path.join(out, "banner.png") });
  console.log("wrote banner.png");
  await browser.close();
} finally {
  demo.kill();
  fresh.kill();
}
if (!existsSync(path.join(out, "overview.png"))) process.exit(1);
