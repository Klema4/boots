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
