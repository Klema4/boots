import { test, expect } from "@playwright/test";
import { readFile } from "node:fs/promises";

test("the crew tracks every scroll step at simulated 120 Hz", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await page.setViewportSize({ width: 1280, height: 800 });
  // Give callbacks on the same display frame the same timestamp. This guards
  // against JS frame caps independently of the test machine's display rate.
  await page.addInitScript(() => {
    const raf = window.requestAnimationFrame.bind(window);
    let previous = -1, now = 0;
    window.requestAnimationFrame = fn => raf(stamp => {
      if (stamp !== previous) {
        previous = stamp;
        now += 1000 / 120;
      }
      fn(now);
    });
  });
  await page.goto("/");
  await expect(page.locator("html")).toHaveClass(/live/);
  const positions = await page.locator(".portrait").first().evaluate(async portrait => {
    const samples = new Set<string>();
    for (let step = 1; step <= 24; step++) {
      scrollTo({ top: step * 5, behavior: "instant" });
      await new Promise(requestAnimationFrame);
      samples.add(portrait.style.transform);
    }
    return samples.size;
  });
  expect(positions).toBe(24);
});

test("touching the lineup triggers a blink, a trick and a wave that respect reduced motion", async ({ browser, baseURL }) => {
  const page = await browser.newPage({ baseURL, hasTouch: true, reducedMotion: "no-preference", viewport: { width: 390, height: 844 } });
  await page.goto("/");
  await expect(page.locator("html")).toHaveClass(/live/);
  const bunny = page.locator('[data-member="bunny"]');
  await bunny.evaluate(el => el.scrollIntoView({ block: "center", behavior: "instant" }));
  await expect(bunny).toHaveCSS("opacity", "1");
  const eyeHeight = () => bunny.locator(".eyes").evaluate(el => new DOMMatrixReadOnly(getComputedStyle(el).transform).d);
  await bunny.tap();
  await expect(bunny.locator(".performer")).not.toHaveCSS("transform", "none");
  await expect.poll(eyeHeight, { intervals: [16, 32, 48] }).toBeLessThan(.95);
  await expect(page.locator('[data-member="heart"] .chorus')).not.toHaveCSS("transform", "none");
  await page.emulateMedia({ reducedMotion: "reduce" });
  await expect(bunny.locator(".performer")).toHaveCSS("transform", "none");
  await expect(page.locator('[data-member="heart"] .chorus')).toHaveCSS("transform", "none");
  await expect.poll(eyeHeight).toBe(1);
  await page.close();
});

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

test("a pulled guide springs home and can also be activated by keyboard", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await page.goto("/");
  const guide = page.getByRole("button", { name: "Animate Nova" });
  await expect(guide).toBeEnabled();
  await guide.evaluate(el => el.scrollIntoView({ block: "center", behavior: "instant" }));
  await expect(page.locator('.portrait path:not([visibility="hidden"])')).toHaveCount(0);
  const { x, y, width, height } = (await guide.boundingBox())!;
  const portrait = page.locator(".portrait").nth(1);
  await page.mouse.move(x + width / 2, y + height / 2);
  await page.mouse.down();
  await page.mouse.move(x + width * 1.2, y);
  await expect(portrait).not.toHaveCSS("translate", "none");
  await page.mouse.up();
  await expect(portrait).toHaveCSS("translate", "none");
  const heart = portrait.locator("path").first();
  await expect(heart).toHaveAttribute("stroke-dashoffset", "-1");
  await guide.press("Enter");
  await expect(heart).toHaveAttribute("visibility", "visible");
  await expect(heart).toHaveAttribute("stroke-dashoffset", "-1");
  await expect(portrait.locator('path:not([visibility="hidden"])')).toHaveCount(0);
  await page.emulateMedia({ reducedMotion: "reduce" });
  await expect(guide).toBeDisabled();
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
  await expect(page.locator(".command")).toContainText("~/boots/boots pair");
});

test("no horizontal overflow on small phones, tablet or desktop", async ({page}) => {
  for (const path of ["/", "/connectors/", "/studio/", "/docs/", "/docs/start/", "/docs/development/", "/docs/computers/"]) {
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
  expect(links).toHaveLength(9);
  expect(links).toEqual(expect.arrayContaining(["/docs/computers/", "/docs/memory/", "/docs/vault/"]));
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

test("the skill cards update Nova's reply on desktop and on a phone", async ({ page }) => {
  for (const width of [1440, 360]) {
    await page.setViewportSize({ width, height: 844 });
    await page.goto("/");
    const skills = page.locator(".skill");
    await expect(skills).toHaveCount(4);
    await expect(page.locator('.inline-example[data-expanded="true"]')).toHaveCount(0);
    for (const [index, topic] of ["subject lines", "Friday", "pottery class", "new mugs"].entries()) {
      await skills.nth(index).click();
      await expect(skills.nth(index)).toHaveAttribute("aria-pressed", "true");
      await expect(page.locator('.skill[aria-pressed="true"]')).toHaveCount(1);
      await expect(page.locator("#nova-example")).toContainText(topic);
      if (width < 640) {
        await expect(skills.nth(index).locator(".inline-example")).toBeVisible();
        await expect(skills.nth(index).locator(".inline-example")).toContainText(topic);
      }
    }
  }
});

test("inside each scene, motion finishes and honors a live change to reduced motion", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await page.goto("/");
  await expect(page.locator("html")).toHaveClass(/live/);
  const hands = page.locator(".dial i").last();
  await expect(hands).not.toHaveCSS("transform", "none");
  await hands.evaluate(el => el.scrollIntoView({ block: "center", behavior: "instant" }));
  await expect.poll(() => hands.evaluate(el => new DOMMatrixReadOnly(getComputedStyle(el).transform).isIdentity)).toBe(true);
  await page.locator(".night").evaluate(el => el.scrollIntoView({ block: "center", behavior: "instant" }));
  await expect(page.locator(".discord span")).toHaveCSS("opacity", "1");
  await page.emulateMedia({ reducedMotion: "reduce" });
  for (const selector of [".dial i:last-child", ".meter i:last-child", ".discord span", ".command", ".horizon i:first-child"]) {
    await expect(page.locator(selector)).toHaveCSS("transform", "none");
    await expect(page.locator(selector)).toHaveCSS("opacity", "1");
  }
  await page.locator(".steps button").nth(1).click();
  await expect(page.locator(".app-choices a")).toHaveCount(6);
  await expect(page.locator(".app-choices a").first()).toHaveCSS("transform", "none");
});

test("every lineup blink stays centered on the eyes while the bot moves", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await page.goto("/");
  const lineup = page.locator(".lineup");
  await expect(lineup.locator("button").first()).toBeEnabled();
  await lineup.evaluate(el => el.scrollIntoView({ block: "center", behavior: "instant" }));
  await expect(lineup.locator("button").first()).toHaveCSS("opacity", "1");
  const samples = await lineup.evaluate(async row => {
    const groups = Array.from(row.querySelectorAll<SVGGElement>(".eyes, .lids"));
    const samples = groups.map(() => ({ minScale: 1, maxDrift: 0 }));
    row.querySelectorAll("button").forEach(button => button.click());
    for (let frame = 0; frame < 18; frame++) {
      await new Promise(requestAnimationFrame);
      groups.forEach((eyes, i) => {
        // Remove the bot's own tilt and translation before comparing eye centers.
        const face = eyes.parentNode as SVGGElement;
        const local = face.getScreenCTM()!.inverse().multiply(eyes.getScreenCTM()!);
        const box = eyes.getBBox();
        const y = box.y + box.height / 2;
        const drift = Math.abs(new DOMPoint(0, y).matrixTransform(local).y - y);
        samples[i].minScale = Math.min(samples[i].minScale, local.d);
        samples[i].maxDrift = Math.max(samples[i].maxDrift, drift);
      });
    }
    return samples;
  });
  expect(samples).toHaveLength(7);
  for (const { minScale, maxDrift } of samples) {
    expect(minScale).toBeLessThan(.8);
    expect(maxDrift).toBeLessThan(.01);
  }
});

test("the hero reveals the crew in order and leaves deep links ready", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await page.goto("/");
  const crew = page.locator(".portrait");
  await expect(page.locator("html")).toHaveClass(/live/);
  const opacities = () => crew.evaluateAll(nodes => nodes.map(n => Number(getComputedStyle(n).opacity)));
  await expect.poll(async () => {
    const [first, second, third, fourth] = await opacities();
    return first > second && second > 0 && second >= third && fourth === 0;
  }, { intervals: [24, 50] }).toBe(true);
  await expect.poll(opacities).toEqual([1, 1, 1, 1]);
  await page.goto("/?direct#features");
  await expect(page.locator("html")).toHaveClass(/live/);
  expect(await opacities()).toEqual([1, 1, 1, 1]);
});

test("the entire demo stays legible before, during and after its entrance", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await page.setViewportSize({ width: 1228, height: 620 });
  await page.goto("/");
  await expect(page.locator("html")).toHaveClass(/live/);
  const dimmed = await page.evaluate(async () => {
    const targets = document.querySelectorAll("#demo :is(button, .bubble, .schedule li, .chat-head span, .details p)");
    for (const top of [0, 360, 1130, 0, 360]) {
      scrollTo({ top, behavior: "instant" });
      await new Promise(requestAnimationFrame);
      for (const target of targets) {
        if (getComputedStyle(target).opacity !== "1") return target.className;
      }
    }
    return null;
  });
  expect(dimmed).toBeNull();
  await page.getByRole("button", { name: "Library" }).click();
  await expect(page.locator(".memory-note")).toHaveCSS("opacity", "1");
});

test("chat details slide both ways and switching bots cancels a typing reply", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await page.goto("/");
  const toggle = page.getByRole("button", { name: "Chat details" });
  await toggle.evaluate(el => el.scrollIntoView({ block: "center", behavior: "instant" }));
  const drawer = page.locator("#chat-details");
  const x = () => drawer.evaluate(el => new DOMMatrixReadOnly(getComputedStyle(el).transform).m41);
  await toggle.click();
  await expect.poll(x, { intervals: [16, 24] }).toBeGreaterThan(1);
  expect(await x()).toBeLessThan((await drawer.boundingBox())!.width);
  await expect(drawer).toBeHidden();
  await toggle.click();
  await expect.poll(x).toBe(0);
  await page.getByRole("button", { name: "Library" }).press("Escape");
  await expect(drawer).toBeHidden();
  await expect(toggle).toBeFocused();
  await toggle.click();
  await expect.poll(x).toBe(0);
  await toggle.evaluate(button => {
    for (let i = 0; i < 5; i++) (button as HTMLButtonElement).click();
  });
  await expect(drawer).toBeHidden();
  await toggle.click();
  await expect(drawer).toBeVisible();
  await page.locator(".composer").click();
  await expect(page.locator(".typing")).toBeVisible();
  await page.locator(".pinned").getByText("Nova").click();
  await expect(page.locator(".typing, .follow-up")).toHaveCount(0);
  await page.locator(".composer").click();
  await expect(page.locator(".reply.follow-up")).toBeVisible();
});

test("FAQ expands, reverses in flight and keeps native keyboard behavior", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await page.clock.install();
  await page.goto("/#faq");
  const summary = page.locator("summary").first();
  const answer = page.locator(".answer").first();
  await expect(page.locator("html")).toHaveClass(/live/);
  await page.clock.pauseAt(new Date(Date.now() + 1000));
  const fraction = () => answer.evaluate(el => parseFloat(el.style.getPropertyValue("--answer-size")));
  await summary.press("Enter");
  await page.clock.runFor(150);
  expect(await fraction()).toBeGreaterThan(.1);
  expect(await fraction()).toBeLessThan(1);
  await summary.press("Space");
  await page.clock.runFor(400);
  await expect(answer).toBeHidden();
  await summary.press("Enter");
  await page.clock.runFor(400);
  expect(await fraction()).toBe(1);
  await summary.press("Space");
  await page.clock.runFor(150);
  expect(await fraction()).toBeLessThan(.9);
  expect(await fraction()).toBeGreaterThan(0);
  await summary.press("Enter");
  await page.clock.runFor(400);
  expect(await fraction()).toBe(1);
  await page.clock.resume();
  await page.emulateMedia({ reducedMotion: "reduce" });
  await expect(answer).toBeVisible();
  await summary.press("Enter");
  await expect(answer).toBeHidden();
});

test("studio can undo and redo a shuffle and export while moving", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await page.goto("/studio/");
  const button = (name: string) => page.getByRole("button", { name, exact: true });
  const caption = page.locator(".preview p");
  await button("cat").click();
  await button("Shuffle").click();
  const after = await caption.innerText();
  await button("Undo").click();
  await expect(caption).toHaveText("Amber · cat · classic");
  await button("Redo").click();
  expect(await caption.innerText()).toBe(after);
  await button("Undo").click();
  await button("Violet").click();
  await expect(button("Redo")).toBeDisabled();
  const download = page.waitForEvent("download");
  await button("Save SVG").click();
  const svg = await readFile(await (await download).path(), "utf8");
  expect(svg).toContain('fill="#9353f8"');
  expect(svg).not.toMatch(/style=|scale\(|rotate\(|<animate/);
  await button("Pause preview").click();
  await expect(page.locator(".preview .floating")).toHaveCSS("transform", "none");
  await page.emulateMedia({ reducedMotion: "reduce" });
  await expect(button("Play preview")).toBeHidden();
});

test("host examples support manual browsing with reduced motion", async ({ page }) => {
  await page.goto("/");
  const models = page.getByRole("group", { name: "Hosting examples" });
  await expect(models.getByLabel("Pause hosts")).toBeHidden();
  await models.getByLabel("Next host").click();
  await expect(models).toContainText("Mac mini");
  await models.getByLabel("Next host").click();
  await expect(models).toContainText("VPS");
  await models.getByLabel("Next host").click();
  await expect(models).toContainText("Pi board");
  await models.getByLabel("Previous host").click();
  await expect(models).toContainText("VPS");
});

test("host rotation only runs in view and stops on manual selection", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await page.clock.install();
  await page.goto("/");
  const models = page.getByRole("group", { name: "Hosting examples" });
  await expect(page.locator("html")).toHaveClass(/live/);
  await page.clock.fastForward(6000);
  await expect(models).toContainText("Pi board");
  await models.evaluate(el => el.scrollIntoView({ block: "center", behavior: "instant" }));
  await expect(models).toBeInViewport({ ratio: .5 });
  await page.clock.fastForward(6000);
  await expect(models).toContainText("Mac mini");
  await models.getByLabel("Next host").click();
  await page.clock.fastForward(6000);
  await expect(models).toContainText("VPS");
  await expect(models.getByLabel("Play hosts")).toBeVisible();
});
