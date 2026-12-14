import { spawn, spawnSync } from "node:child_process";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { readFileSync } from "node:fs";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..", "..");
const ui = resolve(root, "target/release/mnemis-ui.exe");
const session = "0123456789abcdef0123456789abcdef";
const out = resolve(root, ".impeccable/shots/real-window.png");
function frame(value) {
  const body = Buffer.from(JSON.stringify(value), "utf8");
  const header = Buffer.alloc(4);
  header.writeUInt32LE(body.length, 0);
  return Buffer.concat([header, body]);
}
const child = spawn(ui, [], { stdio: ["pipe", "pipe", "inherit"] });
let buffer = Buffer.alloc(0);
let pending = false;
let sawFont = false;
child.stdout.on("data", (chunk) => {
  buffer = Buffer.concat([buffer, chunk]);
  while (buffer.length >= 4) {
    const length = buffer.readUInt32LE(0);
    if (buffer.length < 4 + length) break;
    const message = JSON.parse(buffer.subarray(4, 4 + length).toString("utf8"));
    buffer = buffer.subarray(4 + length);
    if (message.requestId === 0) continue;
    const op = message.payload?.op || "status";
    const status = {
      welcome: true,
      paused: true,
      language: "en",
      frames: 0,
      duration: 120,
      key: 8,
      configuredKey: 8,
      failed: false,
      queued: 0,
      completed: 0,
      startup: false,
    };
    child.stdin.write(
      frame({ version: 1, requestId: message.requestId, session, payload: { status } }),
    );
    pending = true;
  }
});
child.stdin.write(frame({ version: 1, requestId: 0, session, payload: {} }));
setTimeout(() => {
  const shot = spawnSync(
    "powershell.exe",
    [
      "-NoProfile",
      "-ExecutionPolicy",
      "Bypass",
      "-File",
      resolve(root, ".impeccable/capture-window.ps1"),
      out,
    ],
    { stdio: "inherit" },
  );
  child.kill();
  if (shot.status !== 0) process.exit(1);
  console.log("Captured production WebView2 window:", out, pending ? "(bridge responded)" : "(no requests!)");
}, 3500);
