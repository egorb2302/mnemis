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

/* The report viewer is part of the site too; build it if it is missing. */
const viewerHtml = join(root, "viewer", "dist", "viewer.html");
if (!existsSync(viewerHtml)) {
  console.log("viewer/dist/viewer.html missing, building viewer with Bun...");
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
copyFileSync(join(assets, "og.png"), join(dist, "assets", "og.png"));
copyFileSync(join(assets, "favicon.svg"), join(dist, "assets", "favicon.svg"));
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

/* Hero tape data: the built-in demo recording from the app's demo generator.
   Source: src/bin/mnemis-recorder/desktop/demo.rs
   - 1 s frames, 60 s shown
   - system load: busy frames 16..32 use 96 + seq % 4, others 14 + seq % 7
   - runner.exe 4100 (labeled Build) and its child worker.exe 4101 disappear
     after sequence 32; runner.exe 5200 (labeled Preview) stays
   - answer selection 15..33 s matches the demo selection used by the app */
function heroData() {
  const names = { 1: "Build", 2: "worker.exe", 3: "Preview" };
  const samples = [];
  for (let i = 0; i < 60; i++) {
    const busy = i >= 16 && i <= 32;
    const cpu = busy ? 96 + (i % 4) : 14 + (i % 7);
    samples.push({ c: cpu, active: i <= 32 ? [1, 2, 3] : [3] });
  }
  return {
    duration: 60,
    selection: [15, 33],
    samples,
    lanes: [
      { id: 1, label: "Build", role: "runner.exe", start: 0, end: 33, through: 32 },
      { id: 2, label: "worker.exe", role: "child process", start: 0, end: 33, through: 32 },
      { id: 3, label: "Preview", role: "runner.exe", start: 0, end: 60, through: 59 },
    ],
    names,
  };
}

/* Small inline sparkline for the landing demo list, drawn from the fixture. */
function sparkline(report, metric, stroke) {
  const duration = report.durationMs;
  const samples = report.samples;
  const gapRanges = report.gaps || [];
  let max = 1;
  if (metric === "memory") {
    for (const s of samples) {
      if (s[3] != null && s[3] > max) max = s[3];
    }
  }
  const W = 112;
  const H = 48;
  const top = 5;
  const bottom = 43;
  const runs = [];
  let current = [];
  let prev = null;
  for (const s of samples) {
    const v = metric === "memory" ? s[3] : s[2] == null ? null : s[2] / 100;
    const connected = prev && prev[1] === s[0];
    if (v == null) {
      if (current.length) runs.push(current);
      current = [];
    } else {
      if (current.length && !connected) {
        runs.push(current);
        current = [];
      }
      const scale = metric === "memory" ? max : 100;
      const x1 = (s[0] / duration) * W;
      const x2 = (s[1] / duration) * W;
      const y = bottom - (v / scale) * (bottom - top);
      current.push(
        `${x1.toFixed(2)},${y.toFixed(2)} ${x2.toFixed(2)},${y.toFixed(2)}`,
      );
    }
    prev = s;
  }
  if (current.length) runs.push(current);
  const lines = runs
    .map(
      (run) =>
        `<polyline points="${run.join(" ")}" fill="none" stroke="${stroke}" stroke-width="1.6" stroke-linejoin="miter" vector-effect="non-scaling-stroke"/>`,
    )
    .join("");
  const gapId = `spark-gap-${metric}-${report.durationMs}`;
  const defs = gapRanges.length
    ? `<defs><pattern id="${gapId}" width="6" height="6" patternUnits="userSpaceOnUse" patternTransform="rotate(45)"><line x1="0" y1="0" x2="0" y2="6" stroke="#ffffff26" stroke-width="2"/></pattern></defs>`
    : "";
  const gaps = gapRanges
    .map(
      ([a, b]) =>
        `<rect x="${((a / duration) * W).toFixed(2)}" y="0" width="${(((b - a) / duration) * W).toFixed(2)}" height="${H}" fill="url(#${gapId})"/>`,
    )
    .join("");
  return `<svg viewBox="0 0 ${W} ${H}" preserveAspectRatio="none" aria-hidden="true">${defs}${gaps}${lines}</svg>`;
}

const sparkMeta = {
  "build-spike": ["cpu", "#d6ff3f"],
  "memory-growth": ["memory", "#b9b9b9"],
  "missing-data": ["cpu", "#8a8a8a"],
};
const arrow =
  '<svg class="icon" viewBox="0 0 16 16" aria-hidden="true"><path d="M3 8h9M8.5 4l4 4-4 4" fill="none" stroke="currentColor" stroke-width="1.6"/></svg>';
const demoRows = demos
  .map((demo) => {
    const report = reports[demo.slug];
    const [metric, stroke] = sparkMeta[demo.slug];
    return `<a class="demo-row" href="demos/${demo.slug}.html">
  <span class="demo-thumb" aria-hidden="true">${sparkline(report, metric, stroke)}</span>
  <span class="demo-main">
    <span class="demo-meta">${esc(demo.meta)}</span>
    <h3>${esc(demo.title)}</h3>
    <p>${esc(demo.question)}</p>
  </span>
  <span class="demo-go">Open demo ${arrow}</span>
</a>`;
  })
  .join("\n");

/* Landing page. */
let landing = readFileSync(join(here, "src", "index.html"), "utf8");
landing = render(landing, {
  DEMO_ROWS: demoRows,
  HERO_DATA: JSON.stringify(heroData()).replace(/</g, "\\u003c"),
});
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
