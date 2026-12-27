import { test, expect } from "@playwright/test";

test("the desktop examples lead to host setup and the workspace test", async ({ page }) => {
  await page.goto("/");
  await page.locator("nav").getByRole("link", { name: "Computers" }).click();
  const section = page.locator("#computers");
  await expect(section.getByRole("heading").first()).toBeInViewport();
  for (const width of [1280, 320]) {
    await page.setViewportSize({ width, height: 800 });
    for (const [name, file] of [["Byte", "packing.csv"], ["Nova", "shop.html"]]) {
      const button = section.getByRole("button", { name });
      await button.press("Enter");
      await expect(button).toHaveAttribute("aria-pressed", "true");
      await expect(section.locator(".computer-screen")).toContainText(file);
      await expect(section.locator("figcaption")).toContainText("/work/" + file);
    }
  }
  await section.getByRole("link", { name: "Set up bot computers" }).click();
  const guide = page.locator("article");
  await expect(guide.getByRole("heading", { name: "Bot computers" })).toBeVisible();
  await guide.getByRole("link", { name: /Linux server with QEMU/ }).click();
  await expect(guide.locator("#linux")).toBeInViewport();
  await expect(guide).toContainText("python3 -I scripts/boots-setup.py");
  await guide.getByRole("link", { name: /Local VM on Apple silicon/ }).click();
  await expect(guide.locator("#mac")).toBeInViewport();
  await guide.getByRole("link", { name: "Try a first task" }).click();
  await expect(guide.locator("blockquote")).toContainText("/work/order.txt");
});

test("FAQ links land on the relevant instructions without JavaScript", async ({ browser, baseURL }) => {
  const page = await browser.newPage({ baseURL, javaScriptEnabled: false, reducedMotion: "reduce" });
  await page.goto("/#faq");
  await page.getByText("Can my bot browse the web?").click();
  await page.getByRole("link", { name: "allow public HTTPS" }).click();
  await expect(page.locator("#web")).toBeInViewport();
  await page.close();
});
