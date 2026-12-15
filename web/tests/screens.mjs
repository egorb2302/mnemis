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
    version: "0.5.0", seconds: 120, buffer: 1048576, queueBytes: 0, private: 2500000,
    evicted: 0, gaps: 0, jumps: 0, unidentified: 0, incomplete: 0,
    stale: false, missingRam: false, missingCpu: false, shortened: false,
    watch: { enabled: false, degraded: false, saved: 0, suppressed: 0, pending: false, last: "", lastCode: "", statuses: {} },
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
  let watchEnabled = false;
  let watchRevision = 0;
  let watchRules = [];
  let watchEvents = [];
  let watchId = 1;
  const presets = [
    ["browser-memory", "Browser group memory", "basename", "msedge.exe", "tree", "memory", 6144, 15],
    ["game-cpu", "Chosen game instance CPU", "instance", "", "instance", "cpu", 85, 10],
    ["build-tree-memory", "Build root and descendants memory", "basename", "msbuild.exe", "tree", "memory", 4096, 10],
    ["sustained-writes", "Sustained writes", "basename", "msedge.exe", "instance", "write", 50, 10],
    ["disappearance", "Observed disappearance", "instance", "", "instance", "disappear", null, 1],
  ].map(([key, title, targetKind, targetName, scope, condition, threshold, durationS]) => ({
    key,
    title,
    requiresTarget: targetKind === "instance",
    draft: {
      title, enabled: false, targetKind, targetName, targetSession: "",
      scope, condition, threshold, durationS, beforeS: 30, afterS: 10,
      cooldownMin: 5, notify: false,
    },
  }));
  const session = "0123456789abcdef0123456789abcdef";
  const watchEvent = (rule, overrides = {}) => ({
    ruleId: rule.id, ruleRevision: rule.revision, ruleTitle: rule.title,
    metric: rule.condition, scope: rule.scope, threshold: rule.threshold,
    value: rule.condition === "memory" ? 7100 : 50,
    onsetOffsetMs: 1000, detectionOffsetMs: 12000,
    shortened: false, coalesced: false, interrupted: false, truncated: false,
    snapshotId: "saved1", ordinal: 0, time: "2026-12-15 10:12:00", title: "Project build",
    jumpFrom: 8, jumpTo: 13, jumpStartMs: 8000, jumpEndMs: 13000,
    ...overrides,
  });
  function watchPayload() {
    const statuses = {};
    const rules = watchRules.map((rule) => {
      const status = !watchEnabled
        ? { state: "paused", reason: "GLOBAL_OFF", lastEvaluationAgoMs: 1000 }
        : !rule.enabled
          ? { state: "disabled", reason: "DISABLED" }
          : { state: "waiting", reason: "WAIT_TARGET", lastEvaluationAgoMs: 1000 };
      statuses[rule.id] = status;
      return { ...rule, status };
    });
    health.watch = {
      enabled: watchEnabled, degraded: false, saved: watchEvents.length ? 1 : 0,
      suppressed: 0, pending: false, last: "", lastCode: "", statuses,
    };
    return {
      degraded: false,
      config: { enabled: watchEnabled, revision: watchRevision },
      rules, presets, events: watchEvents, session,
    };
  }
  const watchView = {
    instant: false, sort: "contribution", tree: false, hits: 0,
    diagnostics: { frames: 21, ram: 21, commit: 21, io: 20, partialIo: 0, incomplete: 0, unidentified: 0, sessionErrors: 0, cpuSeconds: 20 },
    groups: [], timeline: Array.from({ length: 21 }, (_, i) => i),
    points: Array.from({ length: 21 }, (_, i) => ({
      elapsed: i, seq: i, time: 1797310000 + i, offset: 0,
      cpu: i >= 8 && i < 13 ? 90 : 20, free: 6 * 2 ** 30, total: 16 * 2 ** 30,
      io: 1, commit: 50, partial: false, gap: false,
    })),
    rows: [], count: 0, from: 0, to: 20, duration: 20, average: 35, coverage: 100,
    gaps: 0, revision: "r1",
  };
  await page.exposeFunction("bridge", async (_op, { payload }) => {
    const op = payload.op;
    watchPayload();
    const status = {
      welcome: false, paused: false, frames: 120, duration: 120, key: 8,
      configuredKey: 8, failed: false, queued: 0, completed: 2, startup: false,
      language, health, openWatch: false, session: "0123456789abcdef0123456789abcdef",
    };
    if (op === "status") return { status };
    if (op === "language") {
      language = payload.value === "ru" ? "ru" : "en";
      return { status };
    }
    if (op === "list") {
      const rows = items.map((x) =>
        x.id === "saved1" && watchEvents.length
          ? {
              ...x,
              auto: {
                reasons: "",
                gap: false,
                kept: false,
                kind: "watch",
                watch: watchEvents.filter((e) => e.snapshotId === x.id),
              },
            }
          : x,
      );
      return { status, items: rows, used: 2700000, page: 0, count: 2 };
    }
    if (op === "compare") return { status, pair: tracks };
    if (op === "startup") { status.startup = !!payload.enabled; return { status }; }
    if (op === "automatic") { health.automatic.enabled = !!payload.enabled; return { status }; }
    const watchReply = () => ({ status, watch: watchPayload() });
    if (op === "watchList") return watchReply();
    if (op === "watchConfig") {
      if (payload.expectedRevision !== watchRevision)
        return { status, code: "STALE_VIEW", error: "Watch configuration changed. Refresh the list" };
      watchEnabled = !!payload.enabled;
      watchRevision++;
      return watchReply();
    }
    if (op === "watchCreate") {
      const rule = {
        id: String(watchId++).padStart(32, "0"), revision: 1, version: 1,
        ...payload.draft,
      };
      watchRules.push(rule);
      return watchReply();
    }
    if (op === "watchUpdate") {
      const rule = watchRules.find((r) => r.id === payload.id);
      if (!rule || rule.revision !== payload.revision)
        return { status, code: "STALE_VIEW", error: "Watch rule changed or deleted. Refresh the list" };
      Object.assign(rule, payload.draft, { revision: rule.revision + 1 });
      return watchReply();
    }
    if (op === "watchEnable") {
      const rule = watchRules.find((r) => r.id === payload.id);
      if (!rule || rule.revision !== payload.revision)
        return { status, code: "STALE_VIEW", error: "Watch rule changed or deleted. Refresh the list" };
      rule.enabled = !!payload.enabled;
      rule.revision++;
      if (rule.enabled && !watchEvents.some((e) => e.ruleId === rule.id)) {
        watchEvents.push(watchEvent(rule, { ordinal: 0, coalesced: true }));
        watchEvents.push(
          watchEvent(rule, {
            ordinal: 1,
            ruleTitle: "Second coalesced rule",
            onsetOffsetMs: 15000,
            detectionOffsetMs: 17000,
            coalesced: true,
            jumpFrom: 14,
            jumpTo: 17,
            jumpStartMs: 14000,
            jumpEndMs: 17000,
          }),
        );
      }
      return watchReply();
    }
    if (op === "watchDuplicate") {
      const source = watchRules.find((r) => r.id === payload.id);
      if (!source) return { status, code: "STALE_VIEW", error: "Watch rule changed or deleted. Refresh the list" };
      watchRules.push({
        ...source, id: String(watchId++).padStart(32, "0"), revision: 1,
        enabled: false, title: ("Copy of " + source.title).slice(0, 64),
      });
      return watchReply();
    }
    if (op === "watchDelete") {
      watchRules = watchRules.filter((r) => !(r.id === payload.id && r.revision === payload.revision));
      return watchReply();
    }
    if (op === "open") {
      const events = watchEvents.filter((e) => e.snapshotId === payload.source);
      return {
        status,
        view: { ...watchView, revision: "r1" },
        watchEvents: events.map((e) => ({
          ...e,
          snapshotId: payload.source,
          ordinal: e.ordinal ?? 0,
        })),
      };
    }
    if (op === "inspect") {
      return {
        status,
        view: {
          ...watchView,
          from: payload.from ?? 0,
          to: payload.to ?? 20,
          duration: Math.max(0, (payload.to ?? 20) - (payload.from ?? 0)),
        },
      };
    }
    if (op === "whatChanged") {
      return {
        status,
        whatChanged: {
          ok: false, reason: "too_short", minimumMs: 3000,
          selection: { from: payload.from ?? 0, to: payload.to ?? 0, startMs: 0, endMs: 5000, durationMs: 5000, singlePoint: false },
          baseline: { status: "ok", availableMs: 8000, requiredMs: 5000 },
          metrics: [], observations: [],
        },
      };
    }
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
  // Watchlist: presets disabled, explicit enables, rule lifecycle, event jump.
  await page.getByRole("button", { name: "Watchlist", exact: true }).click();
  const wp = page.locator("section.watchPanel");
  await wp.getByText("Presets · editable and disabled until enabled").waitFor();
  assert.equal(await wp.locator(".watchPreset").count(), 5);
  await wp.locator(".watchPreset").first().click();
  await wp.getByText("Review preset").waitFor();
  assert.equal(await wp.getByLabel("Enable this rule (explicit activation)").isChecked(), false);
  assert.ok((await wp.locator(".watchPreview p").innerText()).includes("6,144 MiB"));
  await wp.getByRole("button", { name: "Save rule", exact: true }).click();
  await wp.locator(".watchRule").first().waitFor();
  assert.equal(await wp.locator(".watchRule").count(), 1);
  assert.ok((await wp.locator(".watchRule .watchState").first().innerText()).match(/Paused/i));
  await wp.getByLabel("Enable Process Watch").check();
  await page.waitForFunction(() => document.querySelector(".watchPanel .watchRule .watchState")?.textContent?.match(/Disabled/i));
  await wp.locator(".watchRule").first().getByRole("button", { name: "Enable", exact: true }).click();
  await page.waitForFunction(() => !document.querySelector(".watchPanel .watchRule .watchState")?.textContent?.match(/Paused|Disabled/i));
  await page.screenshot({ path: join(out, "audit-watchlist.png") });
  await wp.locator(".watchEventsForRule summary").first().click();
  await wp.getByRole("button", { name: "Open snapshot", exact: true }).first().click();
  const banner = page.locator(".watchBanner");
  await banner.waitFor();
  assert.ok((await banner.innerText()).includes("Watch"));
  assert.ok((await banner.innerText()).includes("12 s"));
  assert.ok(await page.locator(".watchMarker").first().isVisible());
  await banner.getByRole("button", { name: "Jump to watch event", exact: true }).click();
  const wcButton = banner.getByRole("button", { name: /What changed\? ·/ });
  await wcButton.waitFor();
  await wcButton.click();
  await page.locator("section.whatChanged").getByText(/Choose a range of at least 3 s/).waitFor();
  await page.locator("section.whatChanged").getByRole("button", { name: "Back", exact: true }).click();
  await page.locator("section.whatChanged").waitFor({ state: "detached" });
  // Coalesced capture: selecting the second event must bind its own banner/time/range.
  await page.getByRole("button", { name: "Watchlist", exact: true }).click();
  await wp.locator(".watchRule").first().waitFor();
  if (!(await wp.locator(".watchEventsForRule li").first().isVisible()))
    await wp.locator(".watchEventsForRule summary").first().click();
  const secondEvent = wp.locator(".watchEventsForRule li", {
    hasText: "Second coalesced rule",
  });
  await secondEvent.getByRole("button", { name: "Open snapshot", exact: true }).click();
  await banner.waitFor();
  const secondText = await banner.innerText();
  assert.ok(secondText.includes("Second coalesced rule"), secondText);
  assert.ok(secondText.includes("17 s"), secondText);
  assert.ok(!secondText.includes("12 s"), secondText);
  await banner.getByRole("button", { name: "Jump to watch event", exact: true }).click();
  const secondRange = banner.getByRole("button", { name: /What changed\?/ });
  await secondRange.waitFor();
  const secondRangeText = await secondRange.innerText();
  assert.ok(
    secondRangeText.includes("14 s") && secondRangeText.includes("17 s"),
    secondRangeText,
  );
  // Ordinary library opens default to the first event; non-watch snapshots show no banner.
  await page.getByRole("button", { name: "Saved", exact: true }).click();
  await page.locator("strong", { hasText: "Project build" }).first().waitFor();
  await page.locator("button.entry", { hasText: "Project build" }).click();
  await banner.waitFor();
  const ordinaryText = await banner.innerText();
  assert.ok(ordinaryText.includes("Browser group memory"), ordinaryText);
  assert.ok(ordinaryText.includes("12 s"), ordinaryText);
  assert.ok(!ordinaryText.includes("17 s"), ordinaryText);
  await page.getByRole("button", { name: "Saved", exact: true }).click();
  await page.locator("button.entry", { hasText: "Slow preview" }).waitFor();
  await page.locator("button.entry", { hasText: "Slow preview" }).click();
  await page.waitForFunction(() => !document.querySelector(".watchBanner"));
  // Back to Watchlist: edit, duplicate as disabled, delete with confirmation.
  await page.getByRole("button", { name: "Watchlist", exact: true }).click();
  await wp.locator(".watchRule").first().waitFor();
  await wp.locator(".watchRule").first().getByRole("button", { name: "Edit", exact: true }).click();
  await wp.getByText(/Edit rule ·/).waitFor();
  await wp.getByLabel("Title").fill("Edited browser watch");
  await wp.getByRole("button", { name: "Save changes", exact: true }).click();
  await wp.locator(".watchRule strong", { hasText: "Edited browser watch" }).waitFor();
  await wp.locator(".watchRule").first().getByRole("button", { name: "Duplicate as disabled", exact: true }).click();
  await page.waitForFunction(() => document.querySelectorAll(".watchPanel .watchRule").length === 2);
  await wp.locator(".watchRule").last().getByRole("button", { name: "Delete", exact: true }).click();
  await wp.getByRole("alertdialog").waitFor();
  await wp.getByRole("button", { name: "Delete rule", exact: true }).click();
  await page.waitForFunction(() => document.querySelectorAll(".watchPanel .watchRule").length === 1);
  for (const width of [1180, 960, 850, 640, 480]) {
    await page.setViewportSize({ width, height: 760 });
    const overflow = await page.evaluate(
      () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
    );
    assert.ok(overflow <= 2, `watchlist overflow ${overflow} at ${width}`);
  }
  await page.setViewportSize({ width: 1180, height: 780 });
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

