import { expect, test, type Page } from "@playwright/test";

const DEMO = "http://127.0.0.1:1431";
const FRESH = "http://127.0.0.1:1432";

async function unlock(page: Page) {
  // The bridge outlives each test: start every test from a locked ledger.
  await page.request.post(`${DEMO}/api/lock`, { data: {} });
  await page.goto(DEMO);
  await page.getByLabel("Passphrase").fill("ginseng demo");
  await page.getByRole("button", { name: "Unlock ledger" }).click();
  await expect(page.getByRole("heading", { name: "Overview" })).toBeVisible();
}

test("first run: choose a state, enter the license and create an encrypted ledger", async ({ page }) => {
  await page.goto(FRESH);
  await expect(page.getByRole("heading", { name: "Where are you licensed?" })).toBeVisible();
  await page.getByRole("radio", { name: /NC North Carolina/ }).click();
  await expect(page.getByText("N.C. Department of Agriculture & Consumer Services")).toBeVisible();
  await page.getByRole("button", { name: "Continue" }).click();
  await page.getByPlaceholder("Laurel Fork Root Co.").fill("Blue Ridge Root Buyers");
  await page.locator(".field", { hasText: "Dealer license number" }).locator("input").fill("NC-GD-1001");
  await page.getByRole("button", { name: "Continue" }).click();
  await page.locator(".field", { hasText: /^Passphrase/ }).locator("input").fill("roots and berries 2026");
  await page.locator(".field", { hasText: "Type it again" }).locator("input").fill("roots and berries 2026");
  await page.getByRole("button", { name: "Create encrypted ledger" }).click();
  const key = page.getByTestId("recovery-key");
  await expect(key).toHaveText(/^[A-Z2-7]{4}(-[A-Z2-7]{4}){7}$/);
  await page.getByText("I have written the recovery key down").click();
  await page.getByRole("button", { name: "Open my ledger" }).click();
  await expect(page.getByRole("heading", { name: "Overview" })).toBeVisible();
  await expect(page.getByText("North Carolina · season 2026–27")).toBeVisible();
});

test("wrong passphrase is refused", async ({ page }) => {
  await page.request.post(`${DEMO}/api/lock`, { data: {} });
  await page.goto(DEMO);
  await page.getByLabel("Passphrase").fill("not the passphrase");
  await page.getByRole("button", { name: "Unlock ledger" }).click();
  await expect(page.getByRole("alert")).toContainText("does not unlock");
});

test("buying table: scan, weigh, check and record a purchase", async ({ page }) => {
  await unlock(page);
  await page.getByRole("navigation").getByRole("button", { name: "Buying table" }).click();
  await page.getByTestId("sample-scan").click();
  await expect(page.getByTestId("seller-name")).toHaveText("Darla Jean McIntosh");

  // Nothing recorded until the checks pass.
  await expect(page.getByTestId("record")).toBeDisabled();
  await page.getByRole("radio", { name: "Own land" }).click();
  await page.getByLabel("County dug").selectOption("Knott");
  await page.locator(".field", { hasText: "Month dug" }).locator("select").selectOption("11");
  await page.getByRole("radio", { name: /Dry/ }).click();

  // Put roots on the training scale and capture the stable reading.
  await page.getByLabel("Training weight in pounds").fill("0.735");
  await page.getByRole("button", { name: "Place roots" }).click();
  // The training scale wobbles while settling, then holds the exact weight.
  await expect(page.getByTestId("scale-readout")).toContainText("0.735", { timeout: 5000 });
  await expect(page.locator(".stab")).toHaveText(/Stable/, { timeout: 5000 });
  await page.getByTestId("capture").click();
  await expect(page.getByText("Captured 0.735 lb (stable)")).toBeVisible();

  await page.getByLabel("Price per pound").fill("640");
  await expect(page.getByTestId("total")).toHaveText("$470.40");
  await page.getByText("The seller confirms these roots were dug lawfully").click();
  await expect(page.getByText("Ready")).toBeVisible();
  await page.getByTestId("record").click();

  const dialog = page.getByRole("dialog");
  await expect(dialog).toContainText(/Recorded \d{5}/);
  await expect(dialog.getByTestId("receipt")).toContainText("$470.40");
  await expect(dialog.getByTestId("receipt")).toContainText("Darla Jean McIntosh");
  await dialog.getByRole("button", { name: "Next seller" }).click();

  await page.getByRole("navigation").getByRole("button", { name: "Ledger" }).click();
  await page.getByLabel("Search ledger").fill("McIntosh");
  await expect(page.locator("tbody tr")).toHaveCount(1);
  await expect(page.locator("tbody tr").first()).toContainText("$470.40");
});

test("green roots from a past season are blocked", async ({ page }) => {
  await unlock(page);
  await page.getByRole("navigation").getByRole("button", { name: "Buying table" }).click();
  await page.getByLabel("Search diggers").fill("Asher");
  await page.getByRole("button", { name: /Wendell Asher/ }).click();
  await page.locator(".field", { hasText: "Harvest year" }).locator("input").fill("2025");
  await expect(page.locator('[data-code="GREEN_FROM_PRIOR_SEASON"]')).toBeVisible();
  await expect(page.getByTestId("record")).toBeDisabled();
});

test("reports and certification screens load from the ledger", async ({ page }) => {
  await unlock(page);
  await page.getByRole("navigation").getByRole("button", { name: "Certification" }).click();
  await expect(page.getByText("KY-2026-B01")).toBeVisible();
  await page.getByText("KY-2026-B02").click();
  await expect(page.getByText("Expected dry")).toBeVisible();
  await page.getByRole("navigation").getByRole("button", { name: "Reports" }).click();
  await expect(page.getByText("By county of harvest")).toBeVisible();
  await expect(page.locator("tfoot")).toContainText("Total");
  await page.getByRole("navigation").getByRole("button", { name: "Settings" }).click();
  await page.getByRole("tab", { name: "Audit log" }).click();
  await expect(page.getByText(/Audit chain intact/)).toBeVisible();
});
