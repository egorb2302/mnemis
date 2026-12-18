import assert from "node:assert/strict";
import { createRequire } from "node:module";
import { existsSync, mkdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const site = join(here, "..");
const root = join(site, "..");
const dist = join(site, "dist");
const shots = join(site, "shots");
const require = createRequire(join(root, "web", "package.json"));
const { chromium } = require("playwright-core");
mkdirSync(shots, { recursive: true });

const fileUrl = (rel) => pathToFileURL(join(dist, rel)).href;
const normalize = (text) => text.replace(/\s+/g, " ").trim();

for (const rel of [
  "index.html",
  "viewer.html",
  "demos/build-spike.html",
  "demos/memory-growth.html",
  "demos/missing-data.html",
  "assets/landing.css",
  "assets/demo.css",
  "assets/landing.js",
  "assets/demo.js",
  "assets/fonts.css",
  "assets/og.png",
  "assets/favicon.svg",
  "docs/README.md",
]) {
  assert.ok(existsSync(join(dist, rel)), `missing build output ${rel}; run bun site/build.mjs`);
}
const landingCss = readFileSync(join(dist, "assets", "landing.css"), "utf8");
assert.ok(landingCss.includes("::-webkit-scrollbar"), "custom webkit scrollbar styles present");

const browser = await chromium.launch({ channel: "msedge", headless: true });

async function openPage(rel, viewport = { width: 1440, height: 900 }, beforeGoto) {
  const page = await browser.newPage({ viewport, deviceScaleFactor: 1 });
  const pageErrors = [];
  const external = [];
  page.setDefaultTimeout(15000);
  page.on("pageerror", (error) => pageErrors.push(error.message));
  page.on("console", (message) => {
    if (message.type() === "error") pageErrors.push("console: " + message.text());
  });
  page.on("request", (request) => {
    const url = request.url();
    if (!url.startsWith("file:") && !url.startsWith("data:") && !url.startsWith("blob:")) {
      external.push(url);
    }
  });
  if (beforeGoto) beforeGoto(page);
  await page.goto(fileUrl(rel), { waitUntil: "load" });
  return { page, pageErrors, external };
}

async function waitPreloader(page) {
  const start = Date.now();
  await page.locator("#preloader").waitFor({ state: "hidden", timeout: 5000 });
  return Date.now() - start;
}

async function assertNoTrailingPeriods(page, label) {
  const bad = await page.evaluate(() => {
    const items = Array.from(
      new Set([
        ...Array.from(document.querySelectorAll("h1, h2, h3, h4, button, .btn")),
      ]),
    );
    const found = [];
    for (const el of items) {
      const text = (el.innerText || el.textContent || "").replace(/\s+/g, " ").trim();
      if (text.endsWith(".")) found.push(text.slice(0, 80));
    }
    const metas = [
      document.title,
      document.querySelector('meta[name="description"]')?.getAttribute("content") || "",
      document.querySelector('meta[property="og:title"]')?.getAttribute("content") || "",
      document.querySelector('meta[property="og:description"]')?.getAttribute("content") || "",
      document.querySelector('meta[name="twitter:title"]')?.getAttribute("content") || "",
      document.querySelector('meta[name="twitter:description"]')?.getAttribute("content") || "",
    ];
    for (const text of metas) {
      if (text.trim().endsWith(".")) found.push("meta: " + text.slice(0, 80));
    }
    return found;
  });
  assert.deepEqual(bad, [], `${label} has no trailing periods in headings, buttons, or meta`);
}

async function overflowAt(page, widths, label) {
  for (const width of widths) {
    await page.setViewportSize({ width, height: 900 });
    await page.waitForTimeout(40);
    const overflow = await page.evaluate(
      () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
    );
    assert.ok(overflow <= 1, `${label}: horizontal overflow ${overflow}px at ${width}px`);
  }
}

let passed = 0;
try {
  /* ---------------- Landing page ---------------- */
  {
    const { page, pageErrors, external } = await openPage("index.html");
    const preloaderMs = await waitPreloader(page);
    assert.ok(preloaderMs < 4000, `preloader took ${preloaderMs}ms`);

    assert.match(await page.title(), /Mnemis/);
    const meta = async (selector) => (await page.locator(selector).getAttribute("content")) || "";
    assert.ok((await meta('meta[name="description"]')).length > 40, "meta description present");
    assert.ok((await meta('meta[property="og:title"]')).includes("Mnemis"), "og:title");
    assert.ok((await meta('meta[property="og:description"]')).length > 20, "og:description");
    assert.ok((await meta('meta[property="og:image"]')).includes("og.png"), "og:image");
    assert.ok((await meta('meta[name="twitter:card"]')).includes("summary"), "twitter card");
    assert.ok((await meta('meta[name="twitter:image"]')).includes("og.png"), "twitter image");
    const icon = (await page.locator('link[rel="icon"]').getAttribute("href")) || "";
    assert.ok(icon.includes("favicon"), "favicon link present");
    assert.equal(
      await page.evaluate(() => getComputedStyle(document.documentElement).scrollbarColor),
      "auto",
      "html scrollbar-color stays auto",
    );

    const rawText = await page.locator("body").innerText();
    const proseText = await page.evaluate(() => {
      const clone = document.body.cloneNode(true);
      clone.querySelectorAll("code, pre").forEach((node) => node.remove());
      return clone.innerText;
    });
    const text = normalize(rawText);
    assert.ok(text.toLowerCase().includes("rewind the last 20 minutes") && text.includes("Find what slowed down your PC"), "hero tagline");
    assert.ok(!/[—–]/.test(proseText), "no em or en dashes in landing copy");
    assert.ok(!/[А-Яа-яЁё]/.test(proseText), "no Cyrillic in landing copy");
    assert.ok(!proseText.includes("--"), "no double hyphen in landing copy");
    await assertNoTrailingPeriods(page, "landing");

    for (const id of ["how-it-works", "demos", "screens", "privacy", "measurements", "download", "changelog", "faq"]) {
      assert.ok(await page.locator(`#${id}`).count(), `section #${id} exists`);
    }
    for (const phrase of [
      "local performance recorder",
      "151 s",
      "0.138",
      "0.195",
      "0.391",
      "Windows 10",
      "Windows 11",
      "WebView2",
      "x64",
      "target/Mnemis-*.zip",
      "five pilot working sessions",
      "0 of 5",
      "once per second",
      "short-lived",
      "0.4.0",
      "Download installer",
      "unsigned",
      "Portable ZIP",
    ]) {
      assert.ok(text.toLowerCase().includes(phrase.toLowerCase()), `landing copy mentions "${phrase}"`);
    }

    const hrefs = await page.locator("a").evaluateAll((els) => els.map((el) => el.getAttribute("href") || ""));
    const hasHref = (part) => hrefs.some((href) => href.includes(part));
    assert.ok(hasHref("https://github.com/egorb2302/mnemis"), "GitHub link");
    assert.ok(hasHref("demos/build-spike.html"), "build-spike demo link");
    assert.ok(hasHref("demos/memory-growth.html"), "memory-growth demo link");
    assert.ok(hasHref("demos/missing-data.html"), "missing-data demo link");
    assert.ok(hasHref("viewer.html"), "viewer link");
    assert.ok(hasHref("docs/README.md"), "local README link");
    assert.ok(hasHref("START.md"), "START.md link");
    assert.ok(hasHref("MVP-ACCEPTANCE.md"), "MVP-ACCEPTANCE.md link");
    assert.ok(hasHref("MEASUREMENTS.md"), "MEASUREMENTS.md link");
    assert.ok(hasHref("releases/download/v0.4.0-alpha/Mnemis-0.4.0-x64-setup.exe"), "installer download link");
    assert.ok(hasHref("releases/download/v0.4.0-alpha/Mnemis-0.4.0-x64-portable.zip"), "portable download link");
    assert.ok(hasHref("releases/download/v0.4.0-alpha/Mnemis-0.4.0-x64-setup.sha256"), "checksum download link");

    await page.locator("footer").evaluate(el=>el.scrollIntoView({block:"end"}));
    await page.locator(".valley img").evaluate(img=>img.decode());
    assert.equal(await page.locator(".valley img").evaluate(img=>img.naturalWidth),2172);

    // Real screenshots load.
    for (const shot of ["app-history.png", "app-welcome.png", "app-960.png"]) {
      const img = page.locator(`img[src="assets/shots/${shot}"]`);
      assert.equal(await img.count(), 1, `${shot} on landing`);
      await img.scrollIntoViewIfNeeded();
      await page.waitForFunction(
        (name) => {
          const el = document.querySelector(`img[src="assets/shots/${name}"]`);
          return !!el && el.complete && el.naturalWidth > 100;
        },
        shot,
        { timeout: 5000 },
      );
    }

    for (const [width,height] of [[375,812],[1440,900]]) {
      await page.setViewportSize({width,height});
      const showStage = async (position, fromEnd = false) => page.evaluate(async ({position, fromEnd}) => {
        const rect = document.querySelector(".walk").getBoundingClientRect();
        scrollTo(0,scrollY+(fromEnd ? rect.bottom : rect.top)+position*innerHeight);
        await new Promise(resolve => requestAnimationFrame(()=>requestAnimationFrame(resolve)));
        const machine = document.querySelector(".laptop");
        return {
          angle: parseFloat(machine.style.getPropertyValue("--lid")),
          screen: machine.querySelector(".active img")?.getAttribute("src"),
          spatial: getComputedStyle(machine).transformStyle
        };
      },{position,fromEnd});
      const entry = await showStage(-.72);
      assert.equal(entry.spatial,"preserve-3d");
      if(width===375)assert.equal(await page.locator(".stage").evaluate(el=>getComputedStyle(el).pointerEvents),"auto");
      assert.ok(entry.angle < -110,"laptop arrives closed");
      const halfway = await showStage(-.32);
      assert.ok(halfway.angle > -115 && halfway.angle < -10,"lid follows scroll");
      for(const [offset,name] of [[-.08,"welcome"],[.38,"960"],[.88,"history"]]){
        const stage = await showStage(offset);
        assert.equal(stage.screen, "assets/shots/app-"+name+".png");
        assert.ok(stage.angle > -8,"screen is open for each step");
      }
      assert.ok((await showStage(-.55,true)).angle < -110,"lid closes on exit");
    }

    // Hero fits 100svh at 1440x900 and works.
    await page.evaluate(() => window.scrollTo(0, 0));
    await page.waitForTimeout(100);
    const heroMetrics = await page.evaluate(() => {
      const hero = document.querySelector(".hero");
      const note = document.getElementById("hero-note");
      const cta = hero.querySelector(".btn-primary");
      return {
        heroHeight: hero.getBoundingClientRect().height,
        noteBottom: note.getBoundingClientRect().bottom,
        ctaBottom: cta.getBoundingClientRect().bottom,
        viewport: window.innerHeight,
      };
    });
    assert.ok(heroMetrics.heroHeight <= heroMetrics.viewport + 2, `hero height ${heroMetrics.heroHeight} exceeds ${heroMetrics.viewport}`);
    assert.ok(heroMetrics.noteBottom <= heroMetrics.viewport + 2, `hero note bottom ${heroMetrics.noteBottom} below fold`);
    assert.ok(heroMetrics.ctaBottom <= heroMetrics.viewport + 2, "hero CTA above fold");

    const plot = page.locator("[data-hero-plot]");
    const marker = page.locator(".marker");
    const startX = (await marker.boundingBox()).x;
    await page.waitForFunction(x => Math.abs(document.querySelector(".marker").getBoundingClientRect().x-x) > 5,startX);
    const motion = page.locator(".motion");
    await motion.click();
    await page.waitForTimeout(300);
    const pausedAt = await marker.boundingBox();
    await page.waitForTimeout(250);
    assert.deepEqual(await marker.boundingBox(), pausedAt);
    await motion.click();
    await page.waitForFunction(x => Math.abs(document.querySelector(".marker").getBoundingClientRect().x-x) > 5,pausedAt.x);
    for(const mode of ["dark","system","light"]) {
      const button = page.locator(`header [data-mode="${mode}"]`);
      await button.click();
      assert.equal(await button.getAttribute("aria-pressed"),"true");
      assert.equal(await page.locator("html").getAttribute("data-appearance"),mode);
    }
    const initialTime = await page.locator("[data-hero-time]").innerText();
    const plotBox = await plot.boundingBox();
    assert.ok(plotBox && plotBox.width > 200, "hero plot has width");
    await page.mouse.move(plotBox.x + plotBox.width * 0.14, plotBox.y + plotBox.height * 0.45);
    await page.waitForFunction(
      (previous) => document.querySelector("[data-hero-time]").textContent !== previous,
      initialTime,
    );
    const laterTime = await page.locator("[data-hero-time]").innerText();
    await page.waitForTimeout(1700);
    assert.equal(await page.locator("[data-hero-time]").innerText(), laterTime, "hover keeps the selected sample");
    assert.ok(/^−?\d\d:\d\d$/.test(laterTime), `hero time format ${laterTime}`);
    assert.match(await page.locator("[data-hero-running]").innerText(), /^[a-z]+\.exe$/, "synthetic process label");
    await plot.focus();
    await page.keyboard.press("Home");
    const first = Number(await plot.getAttribute("aria-valuemin"));
    assert.equal(Number(await plot.getAttribute("aria-valuenow")), first);
    await page.keyboard.press("ArrowRight");
    assert.equal(await plot.getAttribute("aria-valuenow"), String(first + 1));
    await page.keyboard.press("End");
    assert.equal(await plot.getAttribute("aria-valuenow"), await plot.getAttribute("aria-valuemax"));
    await page.keyboard.press("Escape");
    assert.equal(await page.locator("[data-hero-running]").innerText(), "worker.exe");
    await page.locator("#snap-key").click();
    const snapNote = await page.locator("[data-hero-note]").innerText();
    assert.ok(snapNote.includes("Snapshot captured"), "keycap updates hero note");

    await page.evaluate(() => window.scrollTo(0, 0));
    await page.waitForTimeout(100);
    // Header backing after scroll.
    assert.ok(!(await page.locator("#site-header").evaluate((el) => el.classList.contains("scrolled"))));
    await page.evaluate(() => window.scrollTo(0, 700));
    await page.waitForTimeout(150);
    assert.ok(await page.locator("#site-header").evaluate((el) => el.classList.contains("scrolled")));
    const headerBg = await page.locator("#site-header").evaluate((el) => getComputedStyle(el).backgroundColor);
    assert.ok(headerBg !== "rgba(0, 0, 0, 0)" && headerBg !== "transparent", `header backing ${headerBg}`);
    await page.evaluate(() => window.scrollTo(0, 0));

    // FAQ accordion opens and closes smoothly.
    const faqButton = page.locator("#faq-q1");
    assert.equal(await faqButton.getAttribute("aria-expanded"), "false");
    await faqButton.click();
    assert.equal(await faqButton.getAttribute("aria-expanded"), "true");
    await page.waitForTimeout(400);
    let faqHeight = await page.locator("#faq-a1").evaluate((el) => el.getBoundingClientRect().height);
    assert.ok(faqHeight > 20, `FAQ panel height ${faqHeight}`);
    assert.ok((await page.locator("#faq-a1").innerText()).includes("offline"));
    await faqButton.click();
    assert.equal(await faqButton.getAttribute("aria-expanded"), "false");
    await page.waitForTimeout(420);
    faqHeight = await page.locator("#faq-a1").evaluate((el) => el.getBoundingClientRect().height);
    assert.ok(faqHeight < 2, `FAQ panel collapsed height ${faqHeight}`);

    // Mobile burger menu.
    await page.setViewportSize({ width: 375, height: 812 });
    await page.waitForTimeout(100);
    const burger = page.locator("#burger");
    assert.ok(await burger.isVisible(), "burger visible at 375");
    await burger.click();
    assert.equal(await burger.getAttribute("aria-expanded"), "true");
    assert.ok(await page.locator("#mobile-menu").evaluate((el) => el.classList.contains("open")));
    await page.waitForTimeout(260);
    assert.ok(await page.locator("#mobile-menu a").first().isVisible(), "mobile menu links visible");
    await page.keyboard.press("Escape");
    assert.equal(await burger.getAttribute("aria-expanded"), "false");
    await page.waitForTimeout(260);
    assert.ok(!(await page.locator("#mobile-menu").evaluate((el) => el.classList.contains("open"))));

    for (const [width, height] of [[568,320], [640,360], [680,414]]) {
      await page.setViewportSize({width, height});
      assert.ok(await page.locator(".intro").evaluate(el => el.getBoundingClientRect().right <= innerWidth), "landscape text fits");
    }

    // Clean screenshots from fresh loads.
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto(fileUrl("index.html"), { waitUntil: "load" });
    await waitPreloader(page);
    await page.waitForTimeout(280);
    await page.screenshot({ path: join(shots, "landing-1440.png") });
    await page.screenshot({ path: join(shots, "landing-full.png"), fullPage: true });
    await page.setViewportSize({ width: 375, height: 812 });
    await page.goto(fileUrl("index.html"), { waitUntil: "load" });
    await waitPreloader(page);
    await page.waitForTimeout(280);
    await page.screenshot({ path: join(shots, "landing-375.png") });
    await page.screenshot({ path: join(shots, "landing-full-375.png"), fullPage: true });
    await page.locator("#burger").click();
    await page.waitForTimeout(300);
    await page.screenshot({ path: join(shots, "landing-menu-375.png") });
    await page.keyboard.press("Escape");

    // No horizontal overflow from 320 to 1440.
    await overflowAt(page, [320, 360, 375, 480, 640, 768, 900, 1024, 1280, 1440], "landing");

    assert.deepEqual(pageErrors, [], "landing page errors");
    assert.deepEqual(external, [], "landing external requests");
    await page.close();
    passed++;
    console.log(`PASS landing (preloader hidden in ${preloaderMs} ms)`);
  }

  /* ---------------- Demos ---------------- */
  for (const slug of ["build-spike", "memory-growth", "missing-data"]) {
    const { page, pageErrors, external } = await openPage(`demos/${slug}.html`);
    await waitPreloader(page);
    const config = JSON.parse(await page.locator("#demo-config").textContent());
    const report = JSON.parse(await page.locator("#report-data").textContent());
    assert.equal(report.format, "mnemis-report", `${slug} report format`);
    assert.equal(report.version, 1, `${slug} report version`);

    // Header stays on one line, theme controls live in the header, not the footer.
    assert.equal(await page.locator(".demoFooter select").count(), 0, `${slug} footer has no theme select`);
    const githubLink = page.locator('.demoNav a[href*="github.com"]');
    const githubBox = await githubLink.boundingBox();
    assert.ok(githubBox && githubBox.height <= 24, `${slug} GitHub link stays on one line: ${githubBox?.height}`);
    const demoTheme = page.locator(".demoHeader .themes");
    assert.ok(await demoTheme.isVisible(), `${slug} header theme switch visible`);
    await page.locator('.demoHeader [data-mode="dark"]').click();
    assert.equal(await page.locator("html").getAttribute("data-appearance"), "dark", `${slug} dark theme`);
    assert.equal(await page.locator('.demoHeader [data-mode="dark"]').getAttribute("aria-pressed"), "true", `${slug} dark pressed`);
    await page.locator('.demoHeader [data-mode="light"]').click();
    assert.equal(await page.locator("html").getAttribute("data-appearance"), "light", `${slug} light theme`);
    assert.equal(
      await page.evaluate(() => getComputedStyle(document.body).fontVariantNumeric),
      "normal",
      `${slug} body keeps proportional punctuation`,
    );

    // Synthetic label, question, options.
    const synthetic = await page.locator("[data-synthetic]").textContent();
    assert.ok(synthetic.toLowerCase().includes("synthetic data"), `${slug} synthetic label`);
    const question = normalize(await page.locator("#q-title").innerText());
    assert.equal(question, normalize(config.question), `${slug} question`);
    for (const part of config.parts) {
      const count = await page.locator(`input[name="${part.id}"]`).count();
      assert.equal(count, part.options.length, `${slug} options for ${part.id}`);
    }

    // Timeline rendered and interactive.
    await page.locator("[data-timeline] svg polyline").first().waitFor();
    const playback = page.locator("[data-play]");
    const scrubber = page.locator("[data-scrubber]");
    await scrubber.press("End");
    assert.equal(await playback.innerText(), "Replay");
    await playback.click();
    assert.equal(await playback.innerText(), "Pause");
    await page.waitForFunction(() => Number(document.querySelector("[data-scrubber]").value) > 0, null, {timeout: 4000});
    await playback.click();
    assert.equal(await playback.innerText(), "Play");
    await playback.click();
    await scrubber.press("Home");
    assert.equal(await playback.innerText(), "Play");
    await playback.click();
    await page.locator("[data-process-body] tr[data-process-id]").first().focus();
    assert.equal(await playback.innerText(), "Play");
    const beforeLabel = await page.locator("[data-sample-label]").innerText();
    await page.locator("[data-timeline]").scrollIntoViewIfNeeded();
    await page.waitForTimeout(100);
    const tlBox = await page.locator("[data-plot]").boundingBox();
    assert.ok(tlBox && tlBox.width > 150, `${slug} timeline width`);
    await page.locator("[data-plot]").click({ position: { x: tlBox.width * 0.7, y: tlBox.height * 0.5 } });
    await page.waitForFunction(
      (previous) => document.querySelector("[data-sample-label]").textContent !== previous,
      beforeLabel,
    );
    const nowText = await page.locator("[data-now]").innerText();
    assert.ok(nowText.includes("Selected"), `${slug} timeline readout`);

    // Summary and gaps.
    const gapsText = await page.locator("[data-summary-gaps]").innerText();
    if (slug === "missing-data") {
      assert.ok(gapsText.includes("30 s missing"), "missing-data gap summary");
      const gapNote = page.locator("[data-gap-note]");
      assert.ok(await gapNote.isVisible(), "gap note visible");
      assert.ok((await gapNote.innerText()).includes("40 s to 70 s"), "gap note range");
      await page.locator('[data-jump="gap"]').click();
      const gapLabel = await page.locator("[data-sample-label]").innerText();
      assert.ok(gapLabel.includes("Sample 40 of 60"), `jump to gap label: ${gapLabel}`);
      assert.ok(gapLabel.includes("39 s to 40 s"), `jump to gap interval: ${gapLabel}`);
      await playback.click();
      await page.getByText("Skipped 30 s of missing data").waitFor({timeout:4000});
      assert.match(await page.locator("[data-sample-label]").innerText(), /70 s to 71 s/);
      await playback.click();
    } else {
      assert.equal(gapsText.trim(), "0", `${slug} has no gaps`);
      assert.ok(!(await page.locator("[data-gap-note]").isVisible()), `${slug} gap note hidden`);
    }

    // Process table: at sample, whole recording, inspector.
    const tableBody = page.locator("[data-process-body]");
    const sampleRows = await tableBody.locator("tr[data-process-id]").count();
    assert.ok(sampleRows >= 2, `${slug} sample rows`);
    await page.locator('[data-mode="whole"]').click();
    assert.equal(
      await tableBody.locator("tr[data-process-id]").count(),
      report.processes.length,
      `${slug} whole recording rows`,
    );
    const wholeText = normalize(await tableBody.innerText());
    for (const proc of report.processes) {
      const label = config.labels[String(proc.id)];
      assert.ok(wholeText.includes(`Process ${proc.id}`), `${slug} table process ${proc.id}`);
      if (label) assert.ok(wholeText.includes(label.name), `${slug} table name ${label.name}`);
    }
    if (slug === "build-spike") {
      const row1 = normalize(await tableBody.locator('tr[data-process-id="1"]').innerText());
      assert.ok(row1.includes("0 to 32 s"), `build-spike process 1 visible range: ${row1}`);
      assert.ok(row1.includes("32 / 60"), `build-spike process 1 observed count: ${row1}`);
    }
    if (slug === "memory-growth") {
      const row1 = normalize(await tableBody.locator('tr[data-process-id="1"]').innerText());
      assert.ok(row1.includes("+760"), `memory-growth process 1 change: ${row1}`);
    }
    if (slug === "missing-data") {
      const row1 = normalize(await tableBody.locator('tr[data-process-id="1"]').innerText());
      const row2 = normalize(await tableBody.locator('tr[data-process-id="2"]').innerText());
      const row3 = normalize(await tableBody.locator('tr[data-process-id="3"]').innerText());
      assert.ok(row1.includes("0 to 40 s") && row1.includes("40 / 60"), `missing-data process 1: ${row1}`);
      assert.ok(row2.includes("70 to 90 s") && row2.includes("20 / 60"), `missing-data process 2: ${row2}`);
      assert.ok(row3.includes("0 to 40 s") && row3.includes("70 to 90 s"), `missing-data process 3: ${row3}`);
    }

    // At sample mode after scrubbing to the end on build-spike hides run 1.
    if (slug === "build-spike") {
      await page.locator('[data-mode="sample"]').click();
      await page.locator("[data-scrubber]").evaluate((el) => {
        el.value = el.max;
        el.dispatchEvent(new Event("input", { bubbles: true }));
      });
      await page.waitForFunction(() =>
        document.querySelector("[data-sample-label]").textContent.includes("Sample 60 of 60"),
      );
      assert.equal(await tableBody.locator('tr[data-process-id="1"]').count(), 0, "run 1 gone at end");
      assert.equal(await tableBody.locator('tr[data-process-id="3"]').count(), 1, "run 2 present at end");
    }

    // Sort select works.
    const sort = page.locator("[data-sort]");
    await sort.selectOption("id");
    const firstProcessId = await tableBody.locator("tr[data-process-id]").first().getAttribute("data-process-id");
    assert.equal(
      firstProcessId,
      slug === "build-spike" ? "3" : "1",
      `${slug} sort by process number`,
    );
    await sort.selectOption("cpu");

    // Row click opens inspector, close button closes it.
    await tableBody.locator("tr[data-process-id]").first().click();
    const inspector = page.locator("[data-inspector]");
    assert.ok(await inspector.isVisible(), `${slug} inspector visible`);
    assert.ok((await inspector.innerText()).includes("Process"), `${slug} inspector heading`);
    await page.locator("[data-close-inspector]").click();
    assert.ok(!(await inspector.isVisible()), `${slug} inspector closed`);

    // Hint reveals on click and collapses again.
    const hint = page.locator("[data-hint]");
    const hintToggle = page.locator("[data-hint-toggle]");
    assert.ok(!(await hint.evaluate((el) => el.classList.contains("open"))), `${slug} hint starts collapsed`);
    assert.equal(await hintToggle.getAttribute("aria-expanded"), "false");
    assert.ok((await hint.innerText()).includes(config.hint.slice(0, 40)), `${slug} hint text present`);
    await hintToggle.click();
    assert.equal(await hintToggle.getAttribute("aria-expanded"), "true");
    assert.ok(await hint.evaluate((el) => el.classList.contains("open")), `${slug} hint open class`);
    await page.waitForTimeout(350);
    const hintHeight = await hint.evaluate((el) => el.getBoundingClientRect().height);
    assert.ok(hintHeight > 20, `${slug} hint height ${hintHeight}`);
    assert.equal(normalize(await hintToggle.innerText()), "Hide hint");

    // Limitations are visible.
    const limits = page.locator(".limitations");
    await limits.scrollIntoViewIfNeeded();
    assert.ok(await limits.isVisible(), `${slug} limitations visible`);
    assert.ok((await limits.locator("li").count()) >= 4, `${slug} limitation items`);
    assert.ok((await limits.innerText()).includes("Synthetic data"), `${slug} synthetic limitation`);
    if (slug === "memory-growth") {
      assert.ok((await limits.innerText()).includes("2-minute rise does not prove a memory leak"));
    }
    if (slug === "missing-data") {
      assert.ok((await limits.innerText()).includes("gap from 40 s to 70 s contains no samples"));
    }

    // Viewer and fixture links resolve to real build files.
    const viewerLink = await page.locator("[data-viewer-link]").getAttribute("href");
    assert.ok(viewerLink.endsWith("../viewer.html"), `${slug} viewer link ${viewerLink}`);
    assert.ok(existsSync(join(dist, "viewer.html")), "viewer.html exists");
    const fixtureHref = await page.locator('a[href^="data/"]').getAttribute("href");
    const fixturePath = join(dist, "demos", fixtureHref);
    assert.ok(existsSync(fixturePath), `${slug} fixture download exists`);
    const fixtureJson = JSON.parse(readFileSync(fixturePath, "utf8"));
    assert.equal(fixtureJson.format, "mnemis-report");
    assert.equal(fixtureJson.version, 1);
    assert.ok(existsSync(join(site, "demos", "data", config.fixture)), `${slug} generated fixture exists`);

    // Wrong answer rejected, hint stays open, then correct answer accepted.
    const choose = async (pickCorrect) => {
      for (const part of config.parts) {
        const correct = config.correct[part.id];
        const wrong = part.options.find((o) => o.value !== correct).value;
        const value = pickCorrect ? correct : wrong;
        await page.locator(`input[name="${part.id}"][value="${value}"]`).check({ force: true });
      }
    };
    await choose(false);
    await page.locator("[data-check]").click();
    await page.waitForFunction(
      () => document.querySelector("[data-result]").getAttribute("data-result") === "wrong",
    );
    const wrongText = await page.locator("[data-result]").innerText();
    assert.ok(wrongText.includes("Not quite"), `${slug} wrong feedback: ${wrongText}`);
    assert.ok(!wrongText.includes("Correct."), `${slug} wrong feedback is not accepted`);

    await choose(true);
    await page.locator("[data-check]").click();
    await page.waitForFunction(
      () => document.querySelector("[data-result]").getAttribute("data-result") === "correct",
    );
    const correctText = normalize(await page.locator("[data-result]").innerText());
    assert.ok(correctText.includes("Correct"), `${slug} correct feedback`);
    assert.ok(correctText.includes(normalize(config.explanation).slice(0, 50)), `${slug} explanation shown`);
    await page.locator("[data-result]").scrollIntoViewIfNeeded();

    // Copy checks.
    const demoText = await page.locator("body").innerText();
    assert.ok(!/[—–]/.test(demoText), `${slug} no em or en dashes`);
    assert.ok(!/[А-Яа-яЁё]/.test(demoText), `${slug} no Cyrillic`);
    assert.ok(demoText.includes("Synthetic data"));
    await assertNoTrailingPeriods(page, `demo ${slug}`);

    // Clean screenshots from fresh loads.
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto(fileUrl(`demos/${slug}.html`), { waitUntil: "load" });
    await waitPreloader(page);
    await page.locator("[data-timeline] svg polyline").first().waitFor();
    await page.waitForTimeout(250);
    await page.screenshot({ path: join(shots, `demo-${slug}-1440.png`) });
    await page.screenshot({ path: join(shots, `demo-${slug}-full.png`), fullPage: true });
    await page.setViewportSize({ width: 375, height: 812 });
    await page.goto(fileUrl(`demos/${slug}.html`), { waitUntil: "load" });
    await waitPreloader(page);
    await page.locator("[data-timeline] svg polyline").first().waitFor();
    await page.waitForTimeout(250);
    await page.screenshot({ path: join(shots, `demo-${slug}-375.png`) });

    const menuButton = page.locator(".demoMenu");
    const nav = page.locator(".demoNav");
    for (const width of [375,320]) {
      await page.setViewportSize({width, height: 812});
      assert.ok(await page.locator(".presenceRow").evaluateAll(rows => rows.every(row =>
        row.querySelector(".presenceName").getBoundingClientRect().height <= row.getBoundingClientRect().height
      )), "process labels fit their tracks");
      const themeBox = await page.locator(".demoHeader .themes").boundingBox();
      const menuBox = await page.locator(".demoMenu").boundingBox();
      assert.ok(themeBox && menuBox && themeBox.x < menuBox.x, `theme switch sits before menu at ${width}`);
      assert.ok(!(await nav.isVisible()));
      await menuButton.click();
      assert.equal(await nav.locator("a:visible").count(), 3);
      await page.keyboard.press("Tab");
      await page.keyboard.press("Escape");
      assert.ok(!(await nav.isVisible()));
      assert.ok(await menuButton.evaluate(el => document.activeElement === el));
    }
    await overflowAt(page, [320, 360, 375, 480, 640, 768, 900, 1024, 1280, 1440], `demo ${slug}`);

    assert.deepEqual(pageErrors, [], `${slug} page errors`);
    assert.deepEqual(external, [], `${slug} external requests`);
    await page.close();
    passed++;
    console.log(`PASS demo ${slug}`);
  }

  /* ---------------- Standalone viewer with a demo fixture ---------------- */
  {
    let workers = 0;
    const { page, pageErrors, external } = await openPage(
      "viewer.html",
      { width: 1180, height: 800 },
      (p) => p.on("worker", () => workers++),
    );
    await page.getByText("Read a Mnemis report").waitFor();
    const fixture = join(dist, "demos", "data", "memory-growth.mnemis.json");
    await page.locator('input[type="file"]').setInputFiles(fixture);
    await page.getByText("External report", { exact: true }).waitFor();
    assert.ok(workers >= 1, "viewer validates in a Web Worker");
    assert.ok(
      (await page.locator(".summary").innerText()).toLowerCase().includes("average"),
      "viewer rendered report",
    );
    await overflowAt(page, [320, 480, 760, 1180], "viewer");
    assert.deepEqual(pageErrors, [], "viewer page errors");
    assert.deepEqual(external, [], "viewer external requests");
    await page.close();
    passed++;
    console.log("PASS viewer with synthetic fixture");
  }

  /* ---------------- Fixtures exist in source and dist ---------------- */
  for (const slug of ["build-spike", "memory-growth", "missing-data"]) {
    const source = join(site, "demos", "data", `${slug}.mnemis.json`);
    const copy = join(dist, "demos", "data", `${slug}.mnemis.json`);
    assert.ok(existsSync(source), `source fixture ${slug}`);
    assert.ok(existsSync(copy), `dist fixture ${slug}`);
    assert.equal(readFileSync(source, "utf8"), readFileSync(copy, "utf8"), `${slug} fixture copy matches`);
    const report = JSON.parse(readFileSync(source, "utf8"));
    assert.equal(report.format, "mnemis-report");
    assert.equal(report.version, 1);
    assert.ok(Array.isArray(report.samples) && report.samples.length > 0);
  }

  /* ---------------- prefers-reduced-motion ---------------- */
  {
    const reduced = await browser.newPage({
      viewport: { width: 1440, height: 900 },
      reducedMotion: "reduce",
    });
    const errors = [];
    const externalRequests = [];
    reduced.on("pageerror", (error) => errors.push(error.message));
    reduced.on("request", (request) => {
      const url = request.url();
      if (!url.startsWith("file:") && !url.startsWith("data:") && !url.startsWith("blob:")) {
        externalRequests.push(url);
      }
    });
    await reduced.goto(fileUrl("index.html"), { waitUntil: "load" });
    assert.ok(await reduced.locator(".motion").isHidden());
    await reduced.evaluate(()=>document.fonts.ready);
    await reduced.waitForTimeout(200);
    const resting = await reduced.locator(".marker").boundingBox();
    await reduced.waitForTimeout(300);
    assert.deepEqual(await reduced.locator(".marker").boundingBox(),resting);
    assert.ok(await reduced.locator("#preloader").isHidden(), "preloader hidden with reduced motion");
    await reduced.locator(".walk").evaluate(el => scrollTo(0,el.getBoundingClientRect().top + scrollY - innerHeight*.4));
    await reduced.waitForFunction(()=>document.querySelector(".laptop").style.getPropertyValue("--lid")==="0deg");
    const durations = await reduced.locator(".btn-primary").first().evaluate((el) =>
      getComputedStyle(el).transitionDuration.split(",").map((v) => parseFloat(v)),
    );
    assert.ok(durations.every((v) => v < 0.01), `reduced motion disables transitions: ${durations}`);
    assert.deepEqual(errors, []);
    assert.deepEqual(externalRequests, []);
    await reduced.close();
    passed++;
    console.log("PASS prefers-reduced-motion");
  }

  console.log(`Site checks passed (${passed} page groups). Screenshots written to site/shots`);
} finally {
  await browser.close();
}
