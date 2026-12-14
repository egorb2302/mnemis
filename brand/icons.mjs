import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
const { chromium } = createRequire(new URL("../web/package.json", import.meta.url))("playwright-core");
const logo = readFileSync(new URL("pulse-iris.svg", import.meta.url), "utf8");
const browser = await chromium.launch({ channel: "msedge" });
try {
  const page = await browser.newPage();
  const sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256];
  for (const name of ["icon", "paused"]) {
    const svg = name === "icon" ? logo : logo.replace(/ d="[^"]+"/, ' d="M29 26H44V74H29ZM56 26H71V74H56Z"');
    const header = Buffer.alloc(6 + sizes.length * 16);
    header.writeUInt16LE(1, 2);
    header.writeUInt16LE(sizes.length, 4);
    let offset = header.length;
    const entries = [header];
    for (const [index, size] of sizes.entries()) {
      const data = await page.evaluate(async ({ svg, size }) => {
        const image = new Image();
        image.src = "data:image/svg+xml," + encodeURIComponent(svg);
        await image.decode();
        const canvas = document.createElement("canvas");
        canvas.width = canvas.height = size;
        canvas.getContext("2d").drawImage(image, 0, 0, size, size);
        return canvas.toDataURL().split(",")[1];
      }, { svg, size });
      const png = Buffer.from(data, "base64");
      const at = 6 + index * 16;
      header[at] = header[at + 1] = size % 256;
      header.writeUInt16LE(1, at + 4);
      header.writeUInt16LE(32, at + 6);
      header.writeUInt32LE(png.length, at + 8);
      header.writeUInt32LE(offset, at + 12);
      entries.push(png);
      offset += png.length;
    }
    writeFileSync(new URL("../desktop/icons/" + name + ".ico", import.meta.url), Buffer.concat(entries));
  }
} finally {
  await browser.close();
}
