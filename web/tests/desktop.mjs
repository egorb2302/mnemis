import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { createInterface } from "node:readline";
import { resolve } from "node:path";
import { chromium } from "playwright-core";

const browser = await chromium.launch({ channel: "msedge", headless: true });
const rust = spawn(
  "cargo",
  [
    "test",
    "--locked",
    "--bin",
    "mnemis-recorder",
    "demo_bridge",
    "--",
    "--ignored",
    "--nocapture",
  ],
  {
    cwd: "..",
    env: { ...process.env, MNEMIS_DEMO_TEST: "1" },
    stdio: ["pipe", "pipe", "inherit"],
  },
);
const replies = createInterface({ input: rust.stdout })[Symbol.asyncIterator]();
const failed = [];
let wait = false,
  release,
  live = false;
try {
  const page = await browser.newPage({ viewport: { width: 960, height: 600 } });
  page.setDefaultTimeout(180000);
  page.on("pageerror", (err) => failed.push(err.message));
  await page.route("**/*", (route) => {
    const url = new URL(route.request().url());
    if (
      url.origin === "https://mnemis.test" &&
      ["/index.html", "/main.css", "/main.js"].includes(url.pathname)
    )
      return route.fulfill({ path: resolve("dist", url.pathname.slice(1)) });
    failed.push(url.origin);
    return route.abort();
  });
  const calls = [];
  await page.exposeFunction("bridge", async (op, { payload }) => {
    assert.equal(op, "request");
    if (payload.op === "reportOpen")
      payload.file = resolve("tests/sample.mnemis.json");
    calls.push(payload);
    if (wait) await new Promise((resolve) => (release = resolve));
    rust.stdin.write(JSON.stringify(payload) + "\n");
    for (;;) {
      const { value, done } = await replies.next();
      if (done) throw Error("Rust demo bridge stopped");
      const prefix = "MNEMIS_REPLY ";
      const at = value.indexOf(prefix);
      if (at >= 0) {
        const reply = JSON.parse(value.slice(at + prefix.length));
        if (live) reply.status = { paused: false, frames: 0, queued: 0 };
        return reply;
      }
    }
  });
  await page.addInitScript(
    () => (window.__TAURI__ = { core: { invoke: window.bridge } }),
  );
  await page.goto("https://mnemis.test/index.html");
  const button = (name) => page.getByRole("button", { name, exact: true });
  await button("Просмотреть отчёт…").click();
  await page.getByText("Внешний отчёт", { exact: true }).waitFor();
  assert.equal(await button("Сохранить JSON…").count(), 0);
  await page.getByText("512", { exact: true }).waitFor();
  await button("Закрыть").click();
  await button("Разобрать пример").press("Enter");
  page.setDefaultTimeout(8000);
  await button("Показать ответ").click();
  await page.getByText(/исчезла между/).waitFor();
  const worker = page
    .locator("button.row")
    .filter({ hasText: "worker.exe" })
    .first();
  await worker.press("Enter");
  await page.locator("aside .processChart").first().waitFor();
  assert.ok(
    await button("Закрыть карточку").evaluate(
      (e) => e === document.activeElement,
    ),
  );
  await page.keyboard.press("Escape");
  await page.locator("dialog").waitFor({ state: "detached" });
  assert.ok(await worker.evaluate((e) => e === document.activeElement));
  await button("В точке").click();
  await button("За период").waitFor();
  assert.equal(
    await page.locator("button.row").filter({ hasText: "worker.exe" }).count(),
    0,
  );
  await button("За период").click();
  await worker.waitFor();
  const scrub = page.locator(".scrub");
  await scrub.press("Home");
  await scrub.press("Shift+ArrowRight");
  await page.waitForFunction(
    () =>
      document.querySelector(".scrub").getAttribute("aria-valuenow") === "1",
  );
  await button("Показать ответ").click();
  await page.getByText(/исчезла между/).waitFor();
  for (const width of [1180, 960, 850, 640, 480]) {
    await page.setViewportSize({ width, height: 600 });
    await page.emulateMedia({
      forcedColors: width === 640 ? "active" : "none",
    });
    const overflow = await page.evaluate(() =>
      [
        document.documentElement,
        ...document.querySelectorAll("section,.track,.bar,.zoom,.row"),
      ]
        .filter((e) => e.scrollWidth > e.clientWidth + 2)
        .map((e) => [e.className, e.scrollWidth, e.clientWidth]),
    );
    console.log(width, overflow);
    assert.deepEqual(overflow, []);
  }
  const observations = page.locator("details.runs:has(.finding)");
  await observations.locator("summary").click();
  const facts = observations.locator(".finding button");
  const count = await facts.count();
  assert.ok(count > 0);
  for (let i = 0; i < count; i++) {
    const start = calls.length;
    await facts.nth(i).click();
    await button("В точке").waitFor();
    await page.waitForFunction(
      () => !document.querySelector(".demoBar button").disabled,
    );
    assert.ok(calls.slice(start).some((q) => q.op === "inspect"));
    await button("Показать ответ").click();
    await page.getByText(/исчезла между/).waitFor();
  }
  console.log("Facts:", count);
  live = true;
  await page.reload();
  await page.getByText("Идёт запись", { exact: true }).waitFor();
  wait = true;
  await page
    .getByRole("alert")
    .filter({ hasText: "Регистратор не отвечает" })
    .waitFor();
  await page.getByText("Нет связи", { exact: true }).waitFor();
  assert.ok(await page.getByTitle("Пауза").isDisabled());
  wait = false;
  release();
  await page.getByRole("alert").waitFor({ state: "detached" });
  await page.getByText("Идёт запись", { exact: true }).waitFor();
  assert.ok(calls.some((q) => q.op === "inspect" && q.to - q.from === 1));
  assert.ok(
    calls.every((q) =>
      [
        "open",
        "inspect",
        "live",
        "status",
        "series",
        "reportOpen",
        "reportClose",
      ].includes(q.op),
    ),
  );
  assert.deepEqual(failed, []);
  console.log("Desktop checks passed");
} finally {
  rust.stdin.end();
  await browser.close();
}
