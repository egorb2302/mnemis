import { expect, test } from "bun:test";
import {
  buildCardLayout,
  cardDimensions,
  formatDuration,
  relativeTicks,
  wrapText,
  type CardProjection,
} from "../src/incidentCardLayout";

const measure = (text: string, font: string) => {
  const size = Number(/(\d+(?:\.\d+)?)px/.exec(font)?.[1] ?? 14);
  return [...text].length * size * 0.56;
};

function sample(overrides: Partial<CardProjection> = {}): CardProjection {
  return {
    format: "mnemis-incident-card",
    version: 1,
    scope: "selection",
    durationMs: 15000,
    selectedRange: null,
    highlight: { startMs: 1000, endMs: 2000, kind: "peak" },
    intervals: [
      { startMs: 0, endMs: 5000, cpu: 14, gap: false },
      { startMs: 5000, endMs: 8000, cpu: null, gap: true },
      { startMs: 8000, endMs: 10000, cpu: 97, gap: false },
      { startMs: 10000, endMs: 15000, cpu: 20, gap: false },
    ],
    stats: {
      cpuPeak: 97,
      ramMinMiB: 1434,
      ioPeakMiBps: 12.5,
      cpuCoverage: 80,
      ramCoverage: 100,
      ioCoverage: 80,
      ioPartial: false,
      gaps: 1,
      singleSample: false,
    },
    processes: [
      { alias: "Process 1", name: "Очень длинное имя исполняемого файла.exe", cpuContributionPp: 62, coverage: 90, partial: false },
      { alias: "Process 2", cpuContributionPp: 4.5, coverage: 60, partial: true },
    ],
    processLabel: "top",
    ranked: true,
    rankReason: null,
    warnings: { lowCoverage: false, gaps: true, partialProcesses: true },
    namesHidden: true,
    ...overrides,
  };
}

test("card geometry and text stay inside both formats and palettes", () => {
  for (const format of ["landscape", "square"] as const) {
    expect(cardDimensions(format)).toEqual(
      format === "square" ? { width: 1080, height: 1080 } : { width: 1200, height: 630 },
    );
    for (const mode of ["light", "dark"] as const) {
      for (const lang of ["en", "ru"] as const) {
        const layout = buildCardLayout(sample(), format, mode, lang, measure);
        expect(layout.width).toBe(cardDimensions(format).width);
        expect(layout.height).toBe(cardDimensions(format).height);
        expect(layout.gapRects).toHaveLength(1);
        expect(layout.highlightRect).not.toBeNull();
        const plot = layout.plot;
        expect(layout.highlightRect!.x).toBeGreaterThanOrEqual(plot.x);
        expect(layout.highlightRect!.x + layout.highlightRect!.w).toBeLessThanOrEqual(
          plot.x + plot.w + 1,
        );
        for (const command of layout.commands) {
          if (command.kind === "text") {
            expect(command.x).toBeGreaterThanOrEqual(0);
            expect(command.x).toBeLessThanOrEqual(layout.width);
            expect(command.y).toBeGreaterThan(0);
            expect(command.y).toBeLessThan(layout.height);
            expect(measure(command.text, command.font)).toBeLessThanOrEqual(
              layout.width + 1,
            );
          }
        }
      }
    }
  }
});

test("hidden card layout never contains a name; visible mode does", () => {
  const hidden = buildCardLayout(
    sample({
      processes: [
        { alias: "Process 1", cpuContributionPp: 62, coverage: 90, partial: false },
        { alias: "Process 2", cpuContributionPp: 4.5, coverage: 60, partial: true },
      ],
    }),
    "landscape",
    "light",
    "en",
    measure,
  );
  const hiddenText = hidden.commands
    .filter((c) => c.kind === "text")
    .map((c) => (c.kind === "text" ? c.text : ""))
    .join(" ");
  expect(hiddenText).not.toContain("Очень длинное");
  const visible = buildCardLayout(
    sample({ namesHidden: false }),
    "landscape",
    "light",
    "ru",
    measure,
  );
  const visibleText = visible.commands
    .filter((c) => c.kind === "text")
    .map((c) => (c.kind === "text" ? c.text : ""))
    .join(" ");
  expect(visibleText).toContain("Очень длинное");
});

test("single sample and empty processes render an explicit explanation", () => {
  const layout = buildCardLayout(
    sample({
      durationMs: 0,
      intervals: [{ startMs: 0, endMs: 0, cpu: null, gap: true }],
      highlight: null,
      stats: {
        ...sample().stats,
        cpuPeak: null,
        ioPeakMiBps: null,
        singleSample: true,
      },
      processes: [],
      processLabel: "observed",
      ranked: false,
      rankReason: "no_process_cpu_pairs",
    }),
    "square",
    "dark",
    "en",
    measure,
  );
  const text = layout.commands
    .filter((c) => c.kind === "text")
    .map((c) => (c.kind === "text" ? c.text : ""))
    .join(" ");
  expect(text).toContain("Single sample");
  expect(text).toContain("No process CPU pairs");
});

test("wrapping, ticks and durations are deterministic", () => {
  const long = "word ".repeat(40).trim();
  const lines = wrapText(measure, long, "500 14px Schibsted", 120, 2);
  expect(lines).toHaveLength(2);
  for (const line of lines) {
    expect(measure(line, "500 14px Schibsted")).toBeLessThanOrEqual(120);
  }
  expect(relativeTicks(15000, 4)).toEqual([0, 3750, 7500, 11250, 15000]);
  expect(formatDuration(15000, "en")).toBe("15 s");
  expect(formatDuration(65000, "en")).toBe("1:05");
});
