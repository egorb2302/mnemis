import assert from "node:assert/strict";
import { createRequire } from "node:module";
import { mkdirSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const root = join(here, "..", "..");
const require = createRequire(join(root, "web", "package.json"));
const { chromium } = require("playwright-core");
const out = join(root, ".impeccable", "shots");
mkdirSync(out, { recursive: true });
const dist = join(root, "web", "dist");
const browser = await chromium.launch({ channel: "msedge", headless: true });
const failed = [];
try {
  const page = await browser.newPage({ viewport: { width: 1180, height: 780 } });
  page.setDefaultTimeout(20000);
  page.on("pageerror", (e) => failed.push(e.message));
  await page.route("**/*", (route) => {
    const url = new URL(route.request().url());
    if (url.origin === "https://mnemis.test") {
      if (url.pathname === "/" || url.pathname === "/index.html")
        return route.fulfill({ path: resolve(dist, "index.html") });
      return route.fulfill({ path: resolve(dist, url.pathname.slice(1)) });
    }
    failed.push(url.origin);
    return route.abort();
  });
  let language = "en";
  const health = {
    automatic: { enabled: false, saved: 0, pending: 0, suppressed: 0, last: "", lastCode: "" },
    version: "0.3.0", seconds: 120, buffer: 1048576, queueBytes: 0, private: 2500000,
    evicted: 0, gaps: 0, jumps: 0, unidentified: 0, incomplete: 0,
    stale: false, missingRam: false, missingCpu: false, shortened: false,
  };
  const items = [
    {
      id: "saved1", title: "Project build", time: "2026-12-15 10:12:00",
      from: 0, to: 120, bytes: 1800000, gaps: 0, note: "Two runs",
      auto: { reasons: "CPU", gap: false, kept: false },
    },
    {
      id: "saved2", title: "Slow preview", time: "2026-12-15 11:02:00",
      from: 5, to: 95, bytes: 900000, gaps: 1, note: "",
    },
  ];
  const tracks = [
    {
      key: "", marker: null, choices: [["", "Choose a process manually"]],
      points: Array.from({ length: 10 }, (_, i) => ({
        t: i * 10, cpu: 20 + i * 4, ram: 2000, commit: 50, io: 2,
        partial: false, gap: false, cores: 8, total: 16384, process: null,
      })),
    },
    {
      key: "", marker: null, choices: [["", "Choose a process manually"]],
      points: Array.from({ length: 10 }, (_, i) => ({
        t: i * 10, cpu: 15 + i * 3, ram: 1800, commit: 55, io: 1,
        partial: false, gap: false, cores: 8, total: 16384, process: null,
      })),
    },
  ];
  await page.exposeFunction("bridge", async (_op, { payload }) => {
    const op = payload.op;
    const status = {
      welcome: false, paused: false, frames: 120, duration: 120, key: 8,
      configuredKey: 8, failed: false, queued: 0, completed: 2, startup: false,
      language, health,
    };
    if (op === "status") return { status };
    if (op === "language") {
      language = payload.value === "ru" ? "ru" : "en";
      return { status };
    }
    if (op === "list") return { status, items, used: 2700000, page: 0, count: 2 };
    if (op === "compare") return { status, pair: tracks };
    if (op === "startup") { status.startup = !!payload.enabled; return { status }; }
    if (op === "automatic") { health.automatic.enabled = !!payload.enabled; return { status }; }
    if (op === "live") {
      return {
        status,
        view: {
          instant: false, sort: "contribution", tree: false, hits: 1,
          diagnostics: { frames: 120, ram: 120, commit: 120, io: 119, partialIo: 0, incomplete: 0, unidentified: 0, sessionErrors: 0, cpuSeconds: 120 },
          groups: [], timeline: [0, 1],
          points: [0, 1].map((i) => ({
            elapsed: i * 1_000_000, seq: i, time: 1797310000 + i, offset: 0,
            cpu: 20, free: 2e9, total: 8e9, io: 1, commit: 50, partial: false, gap: false,
          })),
          rows: [], count: 0, from: 0, to: 1, duration: 1, average: 20, coverage: 100, gaps: 0, revision: "r1",
        },
      };
    }
    return { status };
  });
  await page.addInitScript(() => (window.__TAURI__ = { core: { invoke: window.bridge } }));
  await page.goto("https://mnemis.test/index.html");
  await page.getByRole("button", { name: "Saved", exact: true }).click();
  await page.locator("strong", { hasText: "Project build" }).first().waitFor();
  await page.screenshot({ path: join(out, "audit-saved.png") });
  // Open properties editor
  await page.getByRole("button", { name: "Properties Project build" }).click();
  await page.getByText("Snapshot properties").waitFor();
  await page.screenshot({ path: join(out, "audit-editor.png") });
  await page.getByRole("button", { name: "Cancel" }).click();
  // Compare two snapshots
  await page.getByRole("checkbox", { name: "Compare Project build" }).check();
  await page.getByRole("checkbox", { name: "Compare Slow preview" }).check();
  await page.getByRole("button", { name: "Compare · 2/2" }).click();
  await page.getByText("Comparison A and B").waitFor();
  await page.screenshot({ path: join(out, "audit-compare.png") });
  // Settings screen
  await page.getByRole("button", { name: "Settings", exact: true }).click();
  await page.getByText("Mnemis diagnostics").waitFor();
  await page.screenshot({ path: join(out, "audit-settings.png") });
  const appearance = page.getByLabel("Theme", { exact: true });
  const theme = () => page.locator("html").getAttribute("data-theme");
  await page.emulateMedia({ colorScheme: "dark" });
  assert.equal(await theme(), "light");
  await appearance.selectOption("system");
  assert.equal(await theme(), "dark");
  await page.emulateMedia({ colorScheme: "light" });
  await page.waitForSelector('html[data-theme="light"]');
  await appearance.selectOption("dark");
  await page.reload();
  assert.equal(await theme(), "dark");
  await page.getByRole("button", { name: "Settings", exact: true }).click();
  assert.equal(await appearance.inputValue(), "dark");
  await page.screenshot({ path: join(out, "audit-dark.png") });
  await appearance.selectOption("light");
  // Switch to Russian and verify the preference call is sent and labels change
  await page.getByLabel("Language").selectOption("ru");
  await page.getByText("Диагностика Mnemis").waitFor();
  assert.equal(await page.getByLabel("Тема").inputValue(), "light");
  await page.getByRole("button", { name: "Сохранённое", exact: true }).click();
  await page.locator("strong", { hasText: "Project build" }).first().waitFor();
  await page.getByRole("button", { name: "Настройки", exact: true }).waitFor();
  await page.screenshot({ path: join(out, "audit-settings-ru.png") });
  await page.getByRole("button", { name: "Сохранённое", exact: true }).click();
  await page.screenshot({ path: join(out, "audit-saved-ru.png") });
  for (const width of [1180, 960, 850, 640]) {
    await page.setViewportSize({ width, height: 640 });
    const overflow = await page.evaluate(
      () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
    );
    assert.ok(overflow <= 2, `overflow ${overflow} at ${width}`);
  }
  assert.deepEqual(failed, []);
  console.log("Screen audit checks passed");
} finally {
  await browser.close();
}
