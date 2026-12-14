import { existsSync, mkdirSync, writeFileSync, copyFileSync, cpSync } from "node:fs";
const ico = Buffer.alloc(22 + 40 + 4096 + 128);
ico.writeUInt16LE(1, 2);
ico.writeUInt16LE(1, 4);
ico[6] = ico[7] = 32;
ico.writeUInt16LE(1, 10);
ico.writeUInt16LE(32, 12);
ico.writeUInt32LE(ico.length - 22, 14);
ico.writeUInt32LE(22, 18);
ico.writeUInt32LE(40, 22);
ico.writeUInt32LE(32, 26);
ico.writeUInt32LE(64, 30);
ico.writeUInt16LE(1, 34);
ico.writeUInt16LE(32, 36);
for (let y = 0; y < 32; y++)
  for (let x = 0; x < 32; x++) {
    const d = (n: number) => Math.max(8 - n, n - 23, 0);
    const on = d(x) ** 2 + d(y) ** 2 <= 64;
    const stripe =
      x >= 5 &&
      x < 27 &&
      (x + 3) % 6 < 4 &&
      Math.abs(y - 16) <= [5, 10, 7, 3][x >> 3]!;
    ico.writeUInt32LE(
      !on ? 0 : stripe ? 0xffd6ff3f : 0xff0f0f0f,
      62 + 4 * ((31 - y) * 32 + x),
    );
  }
if (!existsSync("../desktop/icons"))
  mkdirSync("../desktop/icons", { recursive: true });
writeFileSync("../desktop/icons/icon.ico", ico);
copyFileSync("index.html", "dist/index.html");
cpSync("src/fonts", "dist/fonts", { recursive: true });
