// Build script for the Mnemis static site and its three synthetic demos.
// Run with Bun from the repository root or the site directory:
//   bun site/build.mjs
// Outputs go to site/dist. No deployment and no external resources.
import {
  copyFileSync,
  existsSync,
  mkdirSync,
  readFileSync,
  readdirSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { generateDemos, DEMO_SLUGS } from "./generate-demos.mjs";
import { demos } from "./src/demo-config.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const root = join(here, "..");
const dist = join(here, "dist");

function fail(message) {
  throw new Error(message);
}

function esc(value) {
  return String(value)
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

function render(template, tokens) {
  let out = template;
  for (const [key, value] of Object.entries(tokens)) {
    out = out.replaceAll(`{{${key}}}`, () => value);
  }
  if (/\{\{[A-Z_]+\}\}/.test(out)) {
    fail(`Unreplaced template token: ${out.match(/\{\{[A-Z_]+\}\}/)[0]}`);
  }
  return out;
}

/* site/node_modules -> ../web/node_modules, same convention as viewer/build.mjs */
const modules = join(here, "node_modules");
if (!existsSync(modules)) {
  try {
    symlinkSync(join(root, "web", "node_modules"), modules, "junction");
  } catch {
    try {
      symlinkSync(join(root, "web", "node_modules"), modules, "dir");
    } catch {}
  }
}

const viewerHtml = join(root, "viewer", "dist", "viewer.html");
{
  const result = Bun.spawnSync([process.execPath, "viewer/build.mjs"], {
    cwd: root,
    stdout: "inherit",
    stderr: "inherit",
  });
  if (result.exitCode !== 0 || !existsSync(viewerHtml)) {
    fail("Could not build viewer/dist/viewer.html");
  }
}

/* Generate and strictly validate the three synthetic report fixtures. */
const reports = await generateDemos();

/* Clean rebuild of dist. */
rmSync(dist, { recursive: true, force: true });
for (const dir of ["assets/shots", "demos/data", "docs"]) {
  mkdirSync(join(dist, dir), { recursive: true });
}

/* Static assets. */
const assets = join(here, "assets");
for (const file of readdirSync(join(assets, "shots"))) {
  if (file.endsWith(".png")) {
    copyFileSync(join(assets, "shots", file), join(dist, "assets", "shots", file));
  }
}
if (!existsSync(join(assets, "og.png"))) {
  fail("site/assets/og.png is missing. Run node site/src/make-og.mjs first.");
}
for (const name of ["og.png", "iris-valley.webp"])
  copyFileSync(join(assets, name), join(dist, "assets", name));
for (const file of ["theme.css", "theme.js"])
  copyFileSync(join(root, "brand", file), join(dist, "assets", file));
copyFileSync(join(root, "brand", "pulse-iris.svg"), join(dist, "assets", "favicon.svg"));
copyFileSync(viewerHtml, join(dist, "viewer.html"));
copyFileSync(join(root, "README.md"), join(dist, "docs", "README.md"));

/* Fonts inlined as base64 data URLs so the site works from file:// offline. */
const fonts = [
  ["Schibsted", "schibsted.woff2", "400 900"],
  ["Martian", "martian.woff2", "300 800"],
];
const fontCss =
  fonts
    .map(([family, file, weight]) => {
      const path = join(root, "web", "src", "fonts", file);
      if (!existsSync(path)) fail(`Missing font ${path}`);
      const data = `data:font/woff2;base64,${readFileSync(path).toString("base64")}`;
      return `@font-face{font-family:"${family}";src:url("${data}") format("woff2");font-weight:${weight};font-style:normal;font-display:swap}`;
    })
    .join("\n") + "\n";
writeFileSync(join(dist, "assets", "fonts.css"), fontCss);

for (const file of ["landing.css", "landing.js", "demo.css", "demo.js"]) {
  copyFileSync(join(here, "src", file), join(dist, "assets", file));
}


for (const file of readdirSync(join(assets, "fonts")))
  copyFileSync(join(assets, "fonts", file), join(dist, "assets", file));

const demoRows = demos.map(demo => {
  const report = reports[demo.slug];
  const memory = demo.slug === "memory-growth";
  const series = Array(report.durationMs / 1000).fill(null);
  for (const sample of report.samples) series[sample[0] / 1000] = memory ? sample[5].find(row => row[0] === 1)[2] : sample[2];
  return `<a class="demo-row" href="demos/${demo.slug}.html">
    <div><h3>${esc(demo.title)}</h3><span>${series.length} s</span></div>
    <canvas data-series="${JSON.stringify(series)}" aria-hidden="true"></canvas>
    <svg aria-hidden="true" viewBox="0 0 32 32"><path d="M7 25 25 7M8 7H25V24" fill="none" stroke="currentColor" stroke-width="2.4"/></svg>
  </a>`;
}).join("\n");

const GITHUB = readFileSync(join(assets, "github.svg"), "utf8").trim()
  .replace("<svg ", '<svg aria-hidden="true" class="github" fill="currentColor" ');
copyFileSync(join(assets, "octicons-LICENSE.txt"), join(dist, "assets", "octicons-LICENSE.txt"));

const keyboard = [
  "esc F1 F2 F3 F4 F5 F6 F7 F8 F9 F10 F11 F12 •",
  "~ 1 2 3 4 5 6 7 8 9 0 - = back",
  "tab Q W E R T Y U I O P [ ] |",
  "caps A S D F G H J K L : ' enter",
  "shift Z X C V B N M , . / shift",
  "fn ctrl ⊞ alt space alt ctrl ← ↑ ↓ →",
];
const keys = keyboard.map(row => "<div>" + row.split(" ").map(key =>
  '<i class="' + (key === "space" ? "space" : key.length > 2 ? "wide" : "") + '">' +
  (key === "space" ? "" : esc(key)) + "</i>").join("") + "</div>").join("");

const landing = render(readFileSync(join(here, "src", "index.html"), "utf8"), { DEMO_ROWS: demoRows, GITHUB, KEYS: keys });
writeFileSync(join(dist, "index.html"), landing);

/* Demo pages, their shared assets, and downloadable fixtures. */
const demoTemplate = readFileSync(join(here, "src", "demo.html"), "utf8");
for (const slug of DEMO_SLUGS) {
  const demo = demos.find((d) => d.slug === slug);
  if (!demo) fail(`No demo config for ${slug}`);
  const report = reports[slug];
  const fixture = join(here, "demos", "data", demo.fixture);
  if (!existsSync(fixture)) fail(`Missing fixture ${fixture}`);
  copyFileSync(fixture, join(dist, "demos", "data", demo.fixture));
  const parts = demo.parts
    .map(
      (part) =>
        `<fieldset class="qPart"><legend>${esc(part.legend)}</legend>${part.options
          .map(
            (opt) =>
              `<label class="option"><input type="radio" name="${esc(part.id)}" value="${esc(opt.value)}"><span class="radio" aria-hidden="true"></span><span class="optionText">${esc(opt.label)}</span></label>`,
          )
          .join("")}</fieldset>`,
    )
    .join("\n");
  const limits = demo.limitations.map((item) => `<li>${esc(item)}</li>`).join("\n");
  const page = render(demoTemplate, {
    GITHUB,
    SLUG: slug,
    TITLE: esc(demo.title),
    TAGLINE: esc(demo.tagline),
    META: esc(demo.meta),
    DESCRIPTION: esc(demo.metaDescription),
    QUESTION: esc(demo.question),
    PARTS: parts,
    HINT: esc(demo.hint),
    LIMITATIONS: limits,
    FIXTURE: esc(demo.fixture),
    CONFIG: JSON.stringify(demo).replace(/</g, "\\u003c"),
    REPORT: JSON.stringify(report).replace(/</g, "\\u003c"),
  });
  writeFileSync(join(dist, "demos", `${slug}.html`), page);
}

const outputs = [
  "index.html",
  "viewer.html",
  "demos/build-spike.html",
  "demos/memory-growth.html",
  "demos/missing-data.html",
].map((file) => `${file} ${readFileSync(join(dist, file)).length} bytes`);
console.log("Built site/dist:");
for (const line of outputs) console.log("  " + line);
console.log(`  assets: ${readdirSync(join(dist, "assets")).join(", ")}`);
