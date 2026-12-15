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
  live = false,
  lost = false;
try {
  const page = await browser.newPage({ viewport: { width: 960, height: 600 } });
  page.setDefaultTimeout(180000);
  page.on("pageerror", (err) => failed.push(err.message));
  await page.route("**/*", (route) => {
    const url = new URL(route.request().url());
    if (
      url.origin === "https://mnemis.test" &&
      ["/index.html", "/main.css", "/main.js", "/theme.js", "/theme.css", "/pulse-iris.svg"].includes(url.pathname)
    )
      return route.fulfill({ path: resolve("dist", url.pathname.slice(1)) });
    failed.push(url.origin);
    return route.abort();
  });
  const calls = [];
  const savedPngs = [];
  let savePngMode = "ok";
  let savePngCalls = 0;
  await page.exposeFunction("bridge", async (op, args) => {
    if (op === "save_png") {
      savePngCalls++;
      if (savePngMode === "cancel") return { cancelled: true };
      if (savePngMode === "fail")
        return { code: "PNG_WRITE_FAILED", error: "Could not write the PNG file" };
      savedPngs.push(Buffer.from(args));
      return { saved: true };
    }
    assert.equal(op, "request");
    const { payload } = args;
    if (payload.op === "reportOpen")
      payload.file = resolve("tests/sample.mnemis.json");
    calls.push(payload);
    if (lost)
      return {
        code: "CONNECTION_LOST",
        error: "Lost connection to the recorder. Start it again.",
      };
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
    () =>
      (window.__TAURI__ = {
        core: {
          invoke: (cmd, args) =>
            cmd === "save_png"
              ? window.bridge(cmd, Array.from(args))
              : window.bridge(cmd, args),
        },
      }),
  );
  await page.goto("https://mnemis.test/index.html");
  const button = (name) => page.getByRole("button", { name, exact: true });
  await button("View report…").click();
  await page.getByText("External report", { exact: true }).waitFor();
  assert.equal(await button("Save JSON…").count(), 0);
  await page.getByText("512", { exact: true }).waitFor();
  await button("Close").click();
  await button("Explore the demo").press("Enter");
  page.setDefaultTimeout(8000);
  await button("Show answer").click();
  await page.getByText(/disappeared between/).waitFor();
  // Incident card export sheet: hidden default, formats, visible-name confirmation, PNG bytes.
  const cardCanvas = page.locator(".cardPreview canvas");
  const waitCardReady = () =>
    page.waitForFunction(
      () =>
        document.querySelector(".cardPreview canvas") &&
        document.querySelector(".cardSheet button.primary") &&
        !document.querySelector(".cardSheet button.primary").disabled,
      null,
      { timeout: 20000 },
    );
  await button("Image card").click();
  await page.locator("dialog.cardSheet").waitFor();
  await waitCardReady();
  assert.deepEqual(await cardCanvas.evaluate((c) => [c.width, c.height]), [1200, 630]);
  assert.equal(calls.at(-1).op, "cardProject");
  assert.equal(calls.at(-1).names, false);
  // Cancel and write failure keep the sheet and the preview for a retry.
  savePngMode = "cancel";
  await button("Save PNG").click();
  await page.waitForTimeout(100);
  assert.equal(savedPngs.length, 0);
  assert.ok(await page.locator("dialog.cardSheet").isVisible());
  savePngMode = "fail";
  await button("Save PNG").click();
  await page.getByText("Could not write the PNG file").waitFor();
  assert.ok(await cardCanvas.isVisible());
  savePngMode = "ok";
  await button("Square 1080×1080").click();
  await page.waitForFunction(
    () => {
      const c = document.querySelector(".cardPreview canvas");
      return c && c.width === 1080 && c.height === 1080;
    },
    null,
    { timeout: 20000 },
  );
  await waitCardReady();
  await button("Dark", { exact: true }).click();
  await waitCardReady();
  await page.getByLabel("Show executable names").check();
  await page.waitForFunction(
    () => {
      const text = document.querySelector(".cardFacts")?.textContent || "";
      return text.includes("runner.exe") || text.includes("worker.exe");
    },
    null,
    { timeout: 12000 },
  );
  await waitCardReady();
  await button("Save PNG").click();
  await page.getByRole("alertdialog").waitFor();
  const callsBeforeSave = savePngCalls;
  await page.locator(".cardSheet").evaluate((el) => {
    const b = [...el.querySelectorAll("button")].find((x) =>
      x.textContent.includes("Save identified PNG"),
    );
    b.click();
    b.click();
  });
  await page.getByText("The PNG was saved on this computer.").waitFor();
  assert.equal(savePngCalls - callsBeforeSave, 1, "double click saves once");
  assert.equal(savedPngs.length, 1);
  const png = savedPngs[0];
  assert.equal(png.subarray(0, 8).toString("hex"), "89504e470d0a1a0a");
  assert.equal(png.readUInt32BE(16), 1080);
  assert.equal(png.readUInt32BE(20), 1080);
  // The preview canvas holds pixels from the exact encoded PNG bytes.
  const samePixels = await page.evaluate(async (base64) => {
    const bytes = Uint8Array.from(atob(base64), (c) => c.charCodeAt(0));
    const bitmap = await createImageBitmap(new Blob([bytes], { type: "image/png" }));
    const check = document.createElement("canvas");
    check.width = bitmap.width;
    check.height = bitmap.height;
    const ctx = check.getContext("2d");
    ctx.drawImage(bitmap, 0, 0);
    const saved = ctx.getImageData(0, 0, check.width, check.height).data;
    const preview = document.querySelector(".cardPreview canvas");
    const pctx = preview.getContext("2d");
    const shown = pctx.getImageData(0, 0, preview.width, preview.height).data;
    if (preview.width !== check.width || preview.height !== check.height)
      return false;
    let diff = 0;
    for (let i = 0; i < saved.length; i += 17) {
      if (saved[i] !== shown[i]) {
        diff++;
        break;
      }
    }
    return diff === 0;
  }, png.toString("base64"));
  assert.equal(samePixels, true, "preview matches saved PNG pixels");
  await button("Close", { exact: true }).click();
  await page.locator("dialog.cardSheet").waitFor({ state: "detached" });
  // Reopening hides names again.
  await button("Image card").click();
  await page.locator("dialog.cardSheet").waitFor();
  assert.equal(await page.getByLabel("Show executable names").isChecked(), false);
  await waitCardReady();
  assert.equal(calls.at(-1).op, "cardProject");
  assert.equal(calls.at(-1).names, false);
  await button("Cancel", { exact: true }).click();
  await page.locator("dialog.cardSheet").waitFor({ state: "detached" });
  const worker = page
    .locator("button.row")
    .filter({ hasText: "worker.exe" })
    .first();
  await worker.press("Enter");
  await page.locator("aside .processChart").first().waitFor();
  assert.ok(
    await button("Close panel").evaluate(
      (e) => e === document.activeElement,
    ),
  );
  await page.keyboard.press("Escape");
  await page.locator("dialog").waitFor({ state: "detached" });
  assert.ok(await worker.evaluate((e) => e === document.activeElement));
  await button("At a point").click();
  await button("Over the interval").waitFor();
  assert.equal(
    await page.locator("button.row").filter({ hasText: "worker.exe" }).count(),
    0,
  );
  await button("Over the interval").click();
  await worker.waitFor();
  const scrub = page.locator(".scrub");
  await scrub.press("Home");
  await scrub.press("Shift+ArrowRight");
  await page.waitForFunction(
    () =>
      document.querySelector(".scrub").getAttribute("aria-valuenow") === "1",
  );
  await button("Show answer").click();
  await page.getByText(/disappeared between/).waitFor();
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
    await button("At a point").waitFor();
    await page.waitForFunction(
      () => !document.querySelector(".demoBar button").disabled,
    );
    assert.ok(calls.slice(start).some((q) => q.op === "inspect"));
    await button("Show answer").click();
    await page.getByText(/disappeared between/).waitFor();
  }
  console.log("Facts:", count);
  live = true;
  await page.reload();
  await page.getByText("Recording", { exact: true }).waitFor();
  wait = true;
  await page
    .getByRole("alert")
    .filter({ hasText: "Recorder is not responding" })
    .waitFor();
  await page.getByText("No connection", { exact: true }).waitFor();
  assert.ok(await page.getByTitle("Pause").isDisabled());
  wait = false;
  release();
  await page.getByRole("alert").waitFor({ state: "detached" });
  await page.getByText("Recording", { exact: true }).waitFor();
  lost = true;
  await page
    .getByRole("alert")
    .filter({ hasText: "Lost connection to the recorder" })
    .waitFor();
  await page.getByText("No connection", { exact: true }).waitFor();
  assert.ok(await page.getByTitle("Pause").isDisabled());
  lost = false;
  await page.getByRole("alert").waitFor({ state: "detached" });
  await page.getByText("Recording", { exact: true }).waitFor();
  assert.ok(await page.getByTitle("Pause").isEnabled());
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
        "cardProject",
      ].includes(q.op),
    ),
  );
  assert.deepEqual(failed, []);
  console.log("Desktop checks passed");
} finally {
  rust.stdin.end();
  await browser.close();
}
