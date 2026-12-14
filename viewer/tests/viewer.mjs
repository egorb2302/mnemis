import assert from "node:assert/strict";
import { createRequire } from "node:module";
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const root = join(here, "..", "..");
const require = createRequire(join(root, "web", "package.json"));
const { chromium } = require("playwright-core");
const tmp = join(here, "tmp");
mkdirSync(tmp, { recursive: true });
const sample = join(root, "web", "tests", "sample.mnemis.json");
const viewer = pathToFileURL(join(root, "viewer", "dist", "viewer.html")).href;
const good = JSON.parse((await import("node:fs")).readFileSync(sample, "utf8"));
const respond = (file, code, message) => {
  writeFileSync(join(tmp, file), JSON.stringify({ error: code, message }));
};
const invalid = (text) => writeFileSync(join(tmp, "bad.json"), text);
const big = Buffer.alloc(33 * 1024 * 1024, 0x20);
writeFileSync(join(tmp, "big.json"), big);

const browser = await chromium.launch({ channel: "msedge", headless: true });
const failedRequests = [];
const pageErrors = [];
let workers = 0;
try {
  const page = await browser.newPage({ viewport: { width: 1180, height: 800 } });
  page.setDefaultTimeout(15000);
  page.on("pageerror", (e) => pageErrors.push(e.message));
  page.on("worker", () => workers++);
  page.on("request", (request) => {
    const url = request.url();
    if (!url.startsWith("file:") && !url.startsWith("data:") && !url.startsWith("blob:"))
      failedRequests.push(url);
  });
  await page.goto(viewer);
  await page.getByText("Read a Mnemis report").waitFor();
  const input = page.locator('input[type="file"]');
  await input.setInputFiles(sample);
  await page.getByText("External report", { exact: true }).waitFor();
  await page.locator("details summary").click();
  await page.getByText("Mark 2 s · manual").waitFor();
  assert.equal(workers, 1, "parsing runs in a web worker");
  const firstRow = page.locator("tbody tr").first();
  await firstRow.click();
  await page.getByText("Process 1", { exact: true }).waitFor();
  await page.locator("section.inspector").getByText("Root", { exact: true }).waitFor();
  await page.getByRole("button", { name: "Close process" }).click();
  const chart = page.locator('svg[aria-label^="System CPU over time"]');
  await chart.focus();
  await page.keyboard.press("Home");
  await page.keyboard.press("ArrowRight");
  await page.getByText("Selected interval 2 of 2").waitFor();
  // Error states, all without modifying the source file
  const checkError = async (text, expected) => {
    invalid(text);
    await input.setInputFiles(join(tmp, "bad.json"));
    await page.getByRole("alert").waitFor();
    const alert = await page.getByRole("alert").textContent();
    assert.ok(alert.includes(expected), `${expected} in ${alert}`);
  };
  await page.getByRole("button", { name: "Close file" }).click();
  await checkError(
    JSON.stringify(good).replace('"version":1', '"version":2'),
    "REPORT_NEWER",
  );
  await checkError('{"format":"mnemis-report","version":1,"version":1}', "REPORT_INVALID");
  await checkError(
    JSON.stringify({ ...good, processes: [{ ...good.processes[0], name: "private" }] }),
    "REPORT_INVALID",
  );
  await checkError("{broken", "REPORT_INVALID");
  const many = {
    format: "mnemis-report",
    version: 1,
    durationMs: 1501,
    processes: [{ id: 1, parentId: null, relation: "root" }],
    samples: Array.from({ length: 1501 }, (_, i) => [i, i + 1, 100, 1, 100, []]),
    gaps: [],
    marks: [],
  };
  await checkError(JSON.stringify(many), "REPORT_TOO_LARGE");
  await input.setInputFiles(join(tmp, "big.json"));
  await page.getByRole("alert").waitFor();
  assert.ok(
    (await page.getByRole("alert").textContent()).includes("REPORT_TOO_LARGE"),
  );
  await input.setInputFiles(sample);
  await page.getByText("External report", { exact: true }).waitFor();
  for (const width of [1180, 760, 480, 320]) {
    await page.setViewportSize({ width, height: 800 });
    const overflow = await page.evaluate(
      () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
    );
    assert.ok(overflow <= 2, `overflow ${overflow} at ${width}`);
  }
  assert.deepEqual(pageErrors, []);
  assert.deepEqual(failedRequests, []);
  assert.ok(workers >= 1);
  console.log("Viewer checks passed");
} finally {
  await browser.close();
}
