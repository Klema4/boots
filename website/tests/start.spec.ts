import { test, expect } from "@playwright/test";

test("the selected setup step stays legible under the pointer", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await page.goto("/#start");
  const steps = page.locator(".steps button");
  await expect(steps).toHaveCount(3);
  for (const step of await steps.all()) {
    await step.click();
    await step.hover();
    await expect(step).toHaveAttribute("aria-pressed", "true");
    await expect(step).toHaveCSS("background-color", "rgb(23, 23, 30)");
    await expect(step.locator("strong")).toHaveCSS("color", "rgb(255, 255, 255)");
  }
});

test("the homepage and Get started copy the same release installer", async ({ page, context }) => {
  const installer = "curl -fsSL https://github.com/Klema4/boots/releases/latest/download/install.sh | bash";
  await context.grantPermissions(["clipboard-read", "clipboard-write"]);
  await page.goto("/");
  await page.locator(".hero").getByRole("link", { name: "Install in one line" }).click();
  await expect(page.locator("#start .command")).toBeInViewport();
  const checkCommand = async () => {
    await expect(page.locator(".command code")).toHaveText(installer);
    await expect(page.locator("main")).not.toContainText(/cargo run|git clone/);
    await page.getByRole("button", { name: "Copy command" }).click();
    await expect(page.locator(".shell-bar")).toContainText("Copied");
    expect(await page.evaluate(() => navigator.clipboard.readText())).toBe(installer);
  };
  await checkCommand();
  await page.getByRole("button", { name: "Pair devices" }).click();
  await expect(page.locator(".shell-bar")).not.toContainText("Copied");
  await page.locator(".hero").getByRole("link", { name: "Install in one line" }).click();
  await expect(page.locator(".command code")).toHaveText(installer);
  await page.getByRole("link", { name: "Step-by-step guide" }).click();
  await checkCommand();
  await expect(page.locator("article a[href*='/releases/latest/download/']")).toHaveCount(6);
  await page.getByRole("link", { name: "Build from source" }).click();
  await expect(page.locator("article pre").first()).toHaveText(
    "git clone https://github.com/Klema4/boots.git\ncd boots\ncargo run -p boots-server -- setup"
  );
  await page.getByRole("link", { name: "Install Boots" }).click();
  await expect(page.locator(".command code")).toHaveText(installer);
  await page.goto("/docs/");
  await checkCommand();
});
