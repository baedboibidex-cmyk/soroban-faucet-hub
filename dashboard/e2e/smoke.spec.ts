/**
 * Smoke test: verifies every button on the dashboard is interactive
 * and that the full request-funds flow works end-to-end.
 *
 * Run with:  npx playwright test e2e/smoke.spec.ts
 */
import { test, expect } from "@playwright/test";
import { Keypair } from "@stellar/stellar-sdk";

// Generate a throwaway testnet keypair so we have a valid address.
const VALID_ADDRESS = Keypair.random().publicKey();

test.describe("Dashboard smoke tests", () => {
  test("page loads with all interactive elements", async ({ page }) => {
    await page.goto("/");

    // Form heading and description
    await expect(page.getByRole("heading", { name: "Request Testnet Funds" })).toBeVisible();

    // Address input section
    await expect(page.getByText("Destination Address")).toBeVisible();
    await expect(page.getByRole("button", { name: "Connect Wallet" })).toBeVisible();
    await expect(page.getByRole("button", { name: "Manual Entry" })).toBeVisible();

    // Asset type section
    await expect(page.getByText("Asset Type")).toBeVisible();
    await expect(page.getByRole("button", { name: "XLM (Native)" })).toBeVisible();
    await expect(page.getByRole("button", { name: "SEP-41 Token" })).toBeVisible();

    // Submit button
    await expect(page.getByRole("button", { name: "Request Funds" })).toBeVisible();
  });

  test("manual entry mode shows address input", async ({ page }) => {
    await page.goto("/");

    // Default mode is "manual" – input should be visible
    const input = page.getByPlaceholder("G...");
    await expect(input).toBeVisible();
    await expect(input).toHaveValue("");
  });

  test("Connect Wallet button is clickable", async ({ page }) => {
    await page.goto("/");

    const connectBtn = page.getByRole("button", { name: "Connect Wallet" });
    await expect(connectBtn).toBeVisible();

    // Clicking should toggle the button to active style
    // (blue background when selected)
    await connectBtn.click();

    // After clicking, the wallet section should appear
    // (with a "Connect Freighter Wallet" button or error)
    const walletButton = page.getByRole("button", { name: "Connect Freighter Wallet" });
    const walletError = page.locator("text=Failed to connect wallet").or(
      page.locator("text=Node environment is not supported")
    );

    // Either the connect button or an error message should appear
    await expect(walletButton.or(walletError)).toBeVisible({ timeout: 5000 });
  });

  test("Manual Entry button is clickable", async ({ page }) => {
    await page.goto("/");

    // Switch to wallet mode first
    await page.getByRole("button", { name: "Connect Wallet" }).click();
    await page.waitForTimeout(500);

    // Switch back to manual
    await page.getByRole("button", { name: "Manual Entry" }).click();

    // Input should reappear
    const input = page.getByPlaceholder("G...");
    await expect(input).toBeVisible();
  });

  test("XLM / SEP-41 toggle buttons work", async ({ page }) => {
    await page.goto("/");

    const xlmBtn = page.getByRole("button", { name: "XLM (Native)" });
    const sep41Btn = page.getByRole("button", { name: "SEP-41 Token" });

    // XLM selected by default
    await expect(xlmBtn).toHaveClass(/bg-blue-600/);

    // Click SEP-41
    await sep41Btn.click();
    await expect(sep41Btn).toHaveClass(/bg-blue-600/);
    await expect(xlmBtn).toHaveClass(/bg-gray-100/);

    // Contract ID input should appear
    await expect(page.getByPlaceholder("C...")).toBeVisible();

    // Switch back to XLM
    await xlmBtn.click();
    await expect(xlmBtn).toHaveClass(/bg-blue-600/);
    await expect(sep41Btn).toHaveClass(/bg-gray-100/);

    // Contract ID input should disappear
    await expect(page.getByPlaceholder("C...")).not.toBeVisible();
  });

  test("submit button is disabled until valid address is entered", async ({ page }) => {
    await page.goto("/");

    const submitBtn = page.getByRole("button", { name: "Request Funds" });
    await expect(submitBtn).toBeDisabled();

    // Enter an invalid address
    const input = page.getByPlaceholder("G...");
    await input.fill("not-a-valid-address");
    await expect(submitBtn).toBeDisabled();

    // Should show validation error
    await expect(page.getByText("Invalid Stellar address")).toBeVisible();

    // Clear and enter a valid address
    await input.fill(VALID_ADDRESS);
    await expect(submitBtn).toBeEnabled();
  });

  test("clicking Request Funds sends POST to /fund", async ({ page }) => {
    // Intercept the /fund request
    const fundRequests: { url: string; body: unknown }[] = [];
    page.on("request", (req) => {
      if (req.url().includes("/fund") && req.method() === "POST") {
        fundRequests.push({ url: req.url(), body: JSON.parse(req.postData() || "{}") });
      }
    });

    // Also mock the response so we don't need a real backend
    await page.route("**/fund", async (route) => {
      await route.fulfill({
        status: 200,
        contentType: "application/json",
        body: JSON.stringify({
          request_id: "test-req-123",
          status: "queued",
        }),
      });
    });

    await page.goto("/");

    // Enter a valid address
    await page.getByPlaceholder("G...").fill(VALID_ADDRESS);

    // Submit
    await page.getByRole("button", { name: "Request Funds" }).click();

    // Should send POST /fund with the correct body
    await expect(async () => {
      expect(fundRequests.length).toBe(1);
      expect(fundRequests[0].body).toMatchObject({
        address: VALID_ADDRESS,
        asset: { xlm: null },
      });
    }).toPass({ timeout: 5000 });

    // Should transition to status tracker view
    await expect(page.getByText("Request Status")).toBeVisible({ timeout: 5000 });
    await expect(page.getByText("test-req-123")).toBeVisible();
  });

  test("full flow: paste address → select XLM → click Request Funds → see status", async ({ page }) => {
    // Mock the /fund endpoint
    await page.route("**/fund", async (route) => {
      await route.fulfill({
        status: 200,
        contentType: "application/json",
        body: JSON.stringify({
          request_id: "e2e-req-456",
          status: "queued",
        }),
      });
    });

    // Mock the /status endpoint
    await page.route("**/status/e2e-req-456", async (route) => {
      await route.fulfill({
        status: 200,
        contentType: "application/json",
        body: JSON.stringify({
          request_id: "e2e-req-456",
          status: "completed",
        }),
      });
    });

    await page.goto("/");

    // 1. Paste a valid address
    await page.getByPlaceholder("G...").fill(VALID_ADDRESS);

    // 2. Ensure XLM is selected (default)
    await expect(page.getByRole("button", { name: "XLM (Native)" })).toHaveClass(/bg-blue-600/);

    // 3. Submit button should be enabled
    await expect(page.getByRole("button", { name: "Request Funds" })).toBeEnabled();

    // 4. Click Request Funds
    await page.getByRole("button", { name: "Request Funds" }).click();

    // 5. Should see status tracker
    await expect(page.getByText("Request Status")).toBeVisible({ timeout: 5000 });
    await expect(page.getByText("e2e-req-456")).toBeVisible();

    // 6. Should show "queued" then poll and show "completed"
    await expect(page.getByText("completed")).toBeVisible({ timeout: 10_000 });
  });
});
