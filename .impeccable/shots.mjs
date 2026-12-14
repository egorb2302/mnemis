import { createRequire } from "node:module";
import { pathToFileURL } from "node:url";
import fs from "node:fs";

const require = createRequire("D:/projwcts/mnemis/web/package.json");
const { chromium } = require("playwright-core");

const root = "D:/projwcts/mnemis/.impeccable";
const out = root + "/shots";
fs.mkdirSync(out, { recursive: true });

// usage: node .impeccable/shots.mjs comp <name...> | node .impeccable/shots.mjs sheet
const [mode, ...names] = process.argv.slice(2);
const browser = await chromium.launch({ channel: "msedge", headless: true });

async function shoot(url, file, viewport, dpr) {
  const page = await browser.newPage({ viewport, deviceScaleFactor: dpr });
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  page.on("console", (m) => { if (m.type() === "error") errors.push(m.text()); });
  await page.goto(url, { waitUntil: "load" });
  await page.evaluate(() => document.fonts.ready);
  await page.waitForTimeout(400);
  await page.screenshot({ path: file, fullPage: mode === "sheet" });
  const box = await page.evaluate(() => ({
    w: document.documentElement.scrollWidth,
    h: document.documentElement.scrollHeight,
    overflow: document.body.scrollWidth - window.innerWidth,
  }));
  console.log(file.split("/").pop(), JSON.stringify(box), errors.length ? "ERRORS: " + errors.join("; ") : "clean");
  await page.close();
}

if (mode === "sheet") {
  await shoot(pathToFileURL(root + "/sheet.html").href, out + "/sheet.png", { width: 1240, height: 900 }, 1);
} else {
  for (const name of names) {
    await shoot(pathToFileURL(`${root}/comps/${name}.html`).href, `${out}/${name}.png`, { width: 1440, height: 880 }, 2);
  }
}
await browser.close();
