import { createRequire } from "node:module";
import { spawn } from "node:child_process";
import { createInterface } from "node:readline";
import { resolve } from "node:path";
import fs from "node:fs";

const require = createRequire("D:/projwcts/mnemis/web/package.json");
const { chromium } = require("playwright-core");

const root = "D:/projwcts/mnemis";
const out = root + "/.impeccable/shots";
fs.mkdirSync(out, { recursive: true });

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
    cwd: root + "/web",
    env: { ...process.env, MNEMIS_DEMO_TEST: "1" },
    stdio: ["pipe", "pipe", "inherit"],
  },
);
const replies = createInterface({ input: rust.stdout })[Symbol.asyncIterator]();
const failed = [];

try {
  const page = await browser.newPage({
    viewport: { width: 1440, height: 880 },
    deviceScaleFactor: 2,
  });
  page.setDefaultTimeout(60000);
  page.on("pageerror", (err) => failed.push(err.message));
  await page.route("**/*", (route) => {
    const url = new URL(route.request().url());
    if (url.host === "mnemis.test") {
      if (url.pathname === "/" || url.pathname === "/index.html")
        return route.fulfill({ path: resolve(root, "web/dist/index.html") });
      return route.fulfill({ path: resolve(root, "web/dist", url.pathname.slice(1)) });
    }
    failed.push(url.origin);
    return route.abort();
  });
  await page.exposeFunction("bridge", async (op, { payload }) => {
    if (payload.op === "reportOpen")
      payload.file = resolve(root, "web/tests/sample.mnemis.json");
    rust.stdin.write(JSON.stringify(payload) + "\n");
    for (;;) {
      const { value, done } = await replies.next();
      if (done) throw Error("demo bridge stopped");
      const prefix = "MNEMIS_REPLY ";
      const at = value.indexOf(prefix);
      if (at >= 0) return JSON.parse(value.slice(at + prefix.length));
    }
  });
  await page.addInitScript(
    () => (window.__TAURI__ = { core: { invoke: window.bridge } }),
  );
  await page.goto("https://mnemis.test/index.html");
  await page.evaluate(() => document.fonts.ready);
  await page.waitForTimeout(300);

  const button = (name) => page.getByRole("button", { name, exact: true });
  const shot = async (name) => {
    await page.waitForTimeout(350);
    await page.screenshot({ path: `${out}/${name}.png` });
    console.log(name);
  };

  await shot("app-welcome");
  await button("Explore the demo").click();
  await page.getByText("Demo · recording off").waitFor();
  await shot("app-demo");
  await button("Show answer").click();
  await page.getByText(/disappeared between/).waitFor();
  await shot("app-history");
  await page.setViewportSize({ width: 960, height: 620 });
  await shot("app-960");
  await page.setViewportSize({ width: 1440, height: 880 });
} finally {
  await browser.close();
  rust.kill();
  console.log(failed.length ? "blocked or broken: " + failed.join(", ") : "clean");
}
