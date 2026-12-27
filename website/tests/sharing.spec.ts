import { test, expect } from "@playwright/test";

test.use({ javaScriptEnabled: false });

test("shared links expose a route-specific title, URL and full-sized card in static HTML", async ({ page, request }) => {
  const pages = ["/", "/studio/", "/connectors/", "/docs/", "/docs/development/"];
  await page.goto("/docs/");
  pages.push(...await page.locator(".manuals a").evaluateAll(links => links.map(link => link.getAttribute("href")!)));

  const meta = (property: string) => page.locator(`head meta[property="${property}"], head meta[name="${property}"]`);
  const images = new Set<string>();
  for (const path of pages) {
    await page.goto(path);
    const url = new URL(path, "https://useboots.com").href;
    await expect(page.locator('head link[rel="canonical"]')).toHaveAttribute("href", url);
    await expect(meta("og:url")).toHaveAttribute("content", url);
    await expect(meta("og:title")).toHaveAttribute("content", await page.title());
    await expect(meta("og:description")).toHaveAttribute("content", /\S/);
    await expect(meta("og:image:width")).toHaveAttribute("content", "1200");
    await expect(meta("og:image:height")).toHaveAttribute("content", "630");
    const image = new URL((await meta("og:image").getAttribute("content"))!);
    expect(image.origin).toBe("https://useboots.com");
    await expect(meta("twitter:card")).toHaveAttribute("content", "summary_large_image");
    await expect(meta("twitter:image")).toHaveAttribute("content", image.href);
    images.add(image.pathname);
  }
  for (const path of images) {
    const response = await request.get(path);
    expect(response.ok()).toBe(true);
    expect(response.headers()["content-type"]).toBe("image/png");
    const png = await response.body();
    expect([png.readUInt32BE(16), png.readUInt32BE(20)]).toEqual([1200, 630]);
  }
});
