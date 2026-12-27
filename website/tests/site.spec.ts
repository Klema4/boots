import { test, expect } from "@playwright/test";
import { readFile } from "node:fs/promises";

test("the 3D crew switches to static avatars on request", async ({page}) => {
  await page.emulateMedia({reducedMotion: "no-preference"});
  await page.goto("/");
  await expect(page.locator("html")).toHaveClass(/live/);
  await expect(page.locator(".crew-scene")).toHaveCount(1);
  await page.getByRole("link", {name: "Nova — Features"}).click();
  await expect(page.locator("#features h2")).toBeInViewport();
  await page.getByRole("button", {name: "Scheduled routines"}).click();
  await expect(page.locator(".example")).toContainText("Friday");
  await page.emulateMedia({reducedMotion: "reduce"});
  await expect(page.locator(".crew-scene")).toHaveCount(0);
  await expect(page.locator(".nova .guide")).toHaveCSS("background-image", /cat.webp/);
});

test("sample chats, memory, routines and search work locally", async ({ page }) => {
  await page.goto("/");
  await page.getByText("Try the demo").click();
  await page.locator(".composer").click();
  await expect(page.locator(".reply").last()).toContainText("lunch");
  await page.locator(".composer").click();
  await expect(page.locator(".reply")).toHaveCount(1);
  await page.locator(".pinned").getByText("Nova").click();
  await page.getByRole("button", {name: "Library"}).click();
  await expect(page.locator(".memory-note")).toContainText("subject lines");
  await page.getByRole("button", {name: "Pause Draft roundup"}).click();
  await expect(page.locator(".routine")).toContainText("Paused");
  await page.getByRole("button", {name: "Chats", exact: true}).click();
  await page.getByRole("button", {name: /Studio hours/}).click();
  await expect(page.locator(".question")).toContainText("opening hours");
  await page.getByRole("button", {name: "Find a bot"}).click();
  await page.getByRole("searchbox").fill("byte");
  await page.locator(".roster button").click();
  await expect(page.locator(".question")).toContainText("GitHub");
});

test("connector deep links, filters and paging", async ({ page }) => {
  await page.goto("/");
  await page.locator(".satellite").getByAltText("Figma").click();
  await expect(page.locator(".results li")).toHaveCount(2);
  await page.getByLabel("Type", {exact: true}).selectOption("Built-in");
  await expect(page.locator(".results li")).toHaveCount(1);
  await page.getByRole("searchbox").fill("does not exist");
  await expect(page.getByText(/No matches/)).toBeVisible();
  await page.getByText("Clear filters").click();
  await expect(page.locator(".results li")).toHaveCount(18);
  await page.getByText("Show more").click();
  await expect(page.locator(".results li")).toHaveCount(36);
  await page.getByLabel("Category").selectOption("Productivity");
  await expect(page.locator(".results li")).toHaveCount(18);
});

test("studio exports selected bot as a standalone SVG", async ({ page }) => {
  await page.goto("/studio/");
  for (const name of ["cat", "Violet", "kitty"]) {
    await page.getByRole("button",{name, exact: true}).click();
  }
  const download = page.waitForEvent("download");
  await page.getByText("Save SVG").click();
  const file = await download;
  expect(file.suggestedFilename()).toBe("boots-cat-violet-kitty.svg");
  const source = await readFile(await file.path(), "utf8");
  expect(source).toContain('xmlns="http://www.w3.org/2000/svg"');
  expect(source).toContain('fill="#9353f8"');
  expect(source).toContain("Q");
});

test("mobile navigation, docs and return to setup", async ({ page }) => {
  await page.setViewportSize({width: 390, height: 844});
  await page.goto("/");
  await page.getByLabel("Open menu").click();
  await page.locator("nav").getByText("Docs").click();
  await page.locator(".manuals").getByRole("link", {name: /Get started/}).click();
  await expect(page.locator("article h1")).toHaveText("Get started");
  await page.getByLabel("Open menu").click();
  await page.locator("nav").getByText("FAQ").click();
  await expect(page.locator("#faq h2")).toBeInViewport();
  await page.locator("summary").first().click();
  await expect(page.locator("details[open]")).toHaveCount(1);
  await page.locator(".steps button").last().click();
  await expect(page.locator(".command")).toContainText("-- pair");
});

test("no horizontal overflow on small phones, tablet or desktop", async ({page}) => {
  for (const path of ["/", "/connectors/", "/studio/", "/docs/", "/docs/start/"]) {
    await page.goto(path);
    await page.evaluate(() => document.fonts.ready);
    for (const width of [320, 390, 768, 1024, 1440]) {
      await page.setViewportSize({width, height: 800});
      expect(await page.evaluate(() => document.documentElement.scrollWidth), path + " at " + width).toBe(width);
    }
  }
});

test("every guide and connector asset resolves in the static build", async ({ page }) => {
  await page.goto("/docs/");
  const links = await page.locator(".manuals a").evaluateAll(anchors => anchors.map(a => a.getAttribute("href")!));
  expect(links).toHaveLength(6);
  for (const href of links) {
    const response = await page.goto(href);
    expect(response?.ok()).toBe(true);
    await expect(page.locator("article h1")).toBeVisible();
  }
  await page.goto("/connectors/");
  const more = page.getByText("Show more");
  await expect(more).toBeVisible();
  while (await more.isVisible()) await more.click();
  const logos = await page.locator(".results img").evaluateAll(images => {
    return Array.from(new Set(images.map(el => el.getAttribute("src")!)));
  });
  expect(logos.length).toBeGreaterThan(200);
  for (const logo of logos) expect((await page.request.get(logo)).ok(), logo).toBe(true);
});

test("navigating away cleans up the 3D canvas and restores it on return", async ({page}) => {
  await page.emulateMedia({reducedMotion: "no-preference"});
  await page.goto("/");
  await expect(page.locator(".crew-scene")).toHaveCount(1);
  await page.locator("nav").getByText("Bot studio").click();
  await expect(page.locator(".studio")).toBeVisible();
  await expect(page.locator(".crew-scene")).toHaveCount(0);
  await page.locator("header .wordmark").click();
  await expect(page.locator(".crew-scene")).toHaveCount(1);
});
