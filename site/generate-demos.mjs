// Deterministic synthetic datasets for the three public demos.
// Every dataset is written in Mnemis anonymous report format v1 and validated
// with the same strict parser the standalone viewer uses (viewer/src/strict.ts).
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const root = join(here, "..");
export const DATA_DIR = join(here, "demos", "data");
export const DEMO_SLUGS = ["build-spike", "memory-growth", "missing-data"];

const rootProcess = (id) => ({ id, parentId: null, relation: "root" });

function buildSpike() {
  // 60 s, two build runs. Run 1 (process 1) and its observed child worker.exe
  // (process 2) spike from 20 s to 32 s and are gone from sample 32 onward.
  // Run 2 (process 3) and the editor (process 4) stay visible to the end.
  const processes = [
    rootProcess(1),
    { id: 2, parentId: 1, relation: "observed" },
    rootProcess(3),
    rootProcess(4),
  ];
  const samples = [];
  for (let i = 0; i < 60; i++) {
    const spike = i >= 20 && i <= 31;
    const run1Present = i <= 31;
    const cpu = spike ? 7450 + (i % 5) * 90 : i < 20 ? 1480 + (i % 6) * 35 : 1320 + (i % 6) * 30;
    const available = spike
      ? 7520 - (i - 20) * 7 + (i % 3) * 8
      : i < 20
        ? 7960 - (i % 4) * 10
        : 7890 - (i - 32) * 2 + (i % 4) * 6;
    const commit = spike ? 4750 + (i % 5) * 20 : i < 20 ? 4200 + (i % 5) * 10 : 4150 + (i % 5) * 12;
    const rows = [];
    if (run1Present) {
      const c1 = spike ? 4200 + (i % 4) * 120 : 110 + (i % 3) * 15;
      const p1 = spike ? 214 + (i - 20) * 10 : 180 + (i % 5) * 3;
      rows.push([
        1,
        c1,
        p1,
        p1 + 70 + (i % 4) * 2,
        spike ? 1350 + (i % 5) * 80 : 40 + (i % 3) * 6,
        spike ? 620 + (i % 4) * 55 : 12 + (i % 3) * 3,
      ]);
      const c2 = spike ? 2200 + (i % 3) * 110 : 70 + (i % 4) * 10;
      const p2 = 86 + (i % 4) * 2 + (spike ? (i - 20) * 4 : 0);
      rows.push([
        2,
        c2,
        p2,
        p2 + 40 + (i % 3),
        spike ? 1900 + (i % 4) * 110 : 28 + (i % 3) * 5,
        spike ? 380 + (i % 3) * 40 : 9 + (i % 2) * 3,
      ]);
    }
    const p3 = 152 + (i % 7) * 3;
    rows.push([
      3,
      250 + (i % 5) * 15,
      p3,
      p3 + 62 + (i % 3) * 2,
      120 + (i % 4) * 9,
      34 + (i % 3) * 5,
    ]);
    const p4 = 418 + (i % 5) * 2;
    rows.push([4, 60 + (i % 3) * 8, p4, p4 + 90 + (i % 3), 8 + (i % 4) * 2, 4 + (i % 2) * 2]);
    samples.push([i * 1000, (i + 1) * 1000, cpu, available, commit, rows]);
  }
  return {
    format: "mnemis-report",
    version: 1,
    durationMs: 60000,
    processes,
    samples,
    gaps: [],
    marks: [],
  };
}

function buildMemoryGrowth() {
  // 120 s. Process 1 grows gradually from 420 MiB to 1180 MiB of private
  // memory while available RAM falls from about 2.1 GiB to near 180 MiB.
  const processes = [rootProcess(1), rootProcess(2), rootProcess(3), rootProcess(4)];
  const samples = [];
  for (let i = 0; i < 120; i++) {
    const baseAvailable = Math.round(2138 - (i * (2138 - 182)) / 119);
    const wobble = Math.round((((i % 7) - 3) * 4 * (119 - i)) / 119);
    const available = baseAvailable + wobble;
    const commit = 5400 + Math.round((i * 1350) / 119);
    const cpu = 1850 + (i % 9) * 35 + Math.round((i * 120) / 119);
    const p1 = 420 + Math.round((i * 760) / 119) + (i % 6 === 0 && i > 0 && i < 119 ? 1 : 0);
    const p2 = 304 + Math.round((i * 36) / 119);
    const p3 = 528 + Math.round((i * 18) / 119);
    const p4 = 94 + Math.round((i * 8) / 119);
    samples.push([
      i * 1000,
      (i + 1) * 1000,
      cpu,
      available,
      commit,
      [
        [
          1,
          240 + (i % 10) * 18,
          p1,
          p1 + 95 + (i % 7) * 2,
          260 + (i % 5) * 25,
          780 + (i % 7) * 70,
        ],
        [2, 130 + (i % 5) * 14, p2, p2 + 72, 90 + (i % 4) * 8, 180 + (i % 3) * 12],
        [3, 360 + (i % 7) * 22, p3, p3 + 118, 140 + (i % 4) * 10, 88 + (i % 3) * 6],
        [4, 68 + (i % 4) * 9, p4, p4 + 38, 26 + (i % 3) * 4, 12 + (i % 2) * 3],
      ],
    ]);
  }
  return {
    format: "mnemis-report",
    version: 1,
    durationMs: 120000,
    processes,
    samples,
    gaps: [],
    marks: [],
  };
}

function buildMissingData() {
  // 90 s with no samples between 40 s and 70 s. Process 1 is seen only before
  // the gap, process 2 only after it, and process 3 on both sides.
  const processes = [rootProcess(1), rootProcess(2), rootProcess(3)];
  const samples = [];
  for (let i = 0; i < 40; i++) {
    const p1 = 240 + (i % 7) * 5;
    const p3 = 318 + (i % 5) * 2;
    samples.push([
      i * 1000,
      (i + 1) * 1000,
      2320 + (i % 6) * 45,
      4280 + (i % 5) * 18,
      5580 + (i % 5) * 14,
      [
        [1, 860 + (i % 5) * 70, p1, p1 + 68, 380 + (i % 4) * 32, 720 + (i % 5) * 65],
        [3, 100 + (i % 3) * 10, p3, p3 + 78, 18 + (i % 3) * 3, 8 + (i % 2) * 2],
      ],
    ]);
  }
  for (let i = 70; i < 90; i++) {
    const j = i - 70;
    const p2 = 136 + (j % 6) * 3;
    const p3 = 319 + (i % 5) * 2;
    samples.push([
      i * 1000,
      (i + 1) * 1000,
      1760 + (i % 5) * 32,
      4160 + (i % 4) * 12,
      5720 + (i % 4) * 10,
      [
        [2, 280 + (j % 4) * 35, p2, p2 + 52, 110 + (j % 4) * 9, 210 + (j % 3) * 14],
        [3, 90 + (i % 3) * 8, p3, p3 + 76, 16 + (i % 3) * 3, 7 + (i % 2) * 2],
      ],
    ]);
  }
  return {
    format: "mnemis-report",
    version: 1,
    durationMs: 90000,
    processes,
    samples,
    gaps: [[40000, 70000, "missed"]],
    marks: [],
  };
}

export function buildReports() {
  const reports = {
    "build-spike": buildSpike(),
    "memory-growth": buildMemoryGrowth(),
    "missing-data": buildMissingData(),
  };
  // Scenario guarantees, checked at generation time.
  const s1 = reports["build-spike"];
  const atEnd = Object.fromEntries(s1.samples[59][5].map((r) => [r[0], r]));
  const atSpike = Object.fromEntries(s1.samples[25][5].map((r) => [r[0], r]));
  if (!atSpike[1] || atSpike[1][1] < 4000 || atEnd[1] || atEnd[2] || !atEnd[3]) {
    throw new Error("build-spike scenario invariant failed");
  }
  if (s1.samples[31][5].some((r) => r[0] === 1) === false) {
    throw new Error("build-spike run 1 must be visible through 32 s");
  }
  const s2 = reports["memory-growth"].samples;
  const delta = (id) => {
    const first = s2[0][5].find((r) => r[0] === id);
    const last = s2[119][5].find((r) => r[0] === id);
    return last[2] - first[2];
  };
  const deltas = [1, 2, 3, 4].map(delta);
  if (deltas[0] <= Math.max(...deltas.slice(1))) {
    throw new Error("memory-growth process 1 must grow most");
  }
  const lastAvailable = s2[119][3];
  if (lastAvailable < 170 || lastAvailable > 190) {
    throw new Error(`memory-growth final available memory ${lastAvailable} is not near 180 MiB`);
  }
  const s3 = reports["missing-data"];
  const before = s3.samples.filter((s) => s[1] <= 40000);
  const after = s3.samples.filter((s) => s[0] >= 70000);
  if (before.some((s) => s[5].some((r) => r[0] === 2)) || after.some((s) => s[5].some((r) => r[0] === 1))) {
    throw new Error("missing-data process visibility invariant failed");
  }
  const gap = s3.gaps[0];
  if (gap[0] !== 40000 || gap[1] !== 70000 || gap[1] - gap[0] !== 30000) {
    throw new Error("missing-data gap invariant failed");
  }
  return reports;
}

export async function generateDemos() {
  const strictUrl = pathToFileURL(join(root, "viewer", "src", "strict.ts")).href;
  const { parseReport } = await import(strictUrl);
  const reports = buildReports();
  mkdirSync(DATA_DIR, { recursive: true });
  for (const slug of DEMO_SLUGS) {
    const report = reports[slug];
    const text = JSON.stringify(report, null, 2) + "\n";
    const model = parseReport(new TextEncoder().encode(text));
    if (model.duration !== report.durationMs) throw new Error(`${slug}: duration mismatch`);
    writeFileSync(join(DATA_DIR, `${slug}.mnemis.json`), text);
  }
  return reports;
}

if (import.meta.main) {
  await generateDemos();
  console.log(`Generated and validated ${DEMO_SLUGS.length} synthetic reports in site/demos/data`);
}
