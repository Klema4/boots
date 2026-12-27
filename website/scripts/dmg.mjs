// Rebuild the installer's artwork when the design changes. Releases use the PNGs directly.
import { chromium } from "@playwright/test";
import { fileURLToPath } from "node:url";

const dir = new URL("../../scripts/macos/", import.meta.url);
const browser = await chromium.launch();
try {
  for (const scale of [1, 2]) {
    const page = await browser.newPage({ deviceScaleFactor: scale });
    await page.goto(new URL("background.html", dir).href);
    await page.evaluate(async () => {
      await document.fonts.ready;
      await Promise.all([...document.images].map(image => image.decode()));
    });
    const output = scale === 1 ? "background.png" : "background@2x.png";
    await page.locator("body").screenshot({ path: fileURLToPath(new URL(output, dir)) });
  }
} finally {
  await browser.close();
}
