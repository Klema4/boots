import { test, expect } from "@playwright/test";

for (const width of [320, 820, 1280]) {
  test(`download navigation and packages at ${width}px`, async ({ page }) => {
    await page.setViewportSize({ width, height: 800 });
    await page.goto(width === 820 ? "/docs/" : "/");
    await page.locator("header").getByRole("link", { name: "Download" }).click();
    await expect(page.locator("#downloads h2")).toBeInViewport();
    const links = page.locator("#downloads .button");
    const files = [
      "Boots-macOS.dmg", "Boots-Windows.exe", "Boots-Linux-amd64.deb",
      "Boots-Linux-amd64.tar.gz", "Boots-Android.apk", "Boots-iOS-unsigned.ipa",
      "install.sh", "boots-server-linux-amd64.tar.gz", "boots-server-linux-arm64.tar.gz",
    ];
    expect(await links.evaluateAll(items => items.map(item => item.getAttribute("href"))))
      .toEqual(files.map(file => "https://github.com/Klema4/boots/releases/latest/download/" + file));
    expect(await page.locator("header, #downloads article").evaluateAll(items =>
      items.every(item => item.scrollWidth <= item.clientWidth))).toBe(true);
  });
}
