import { expect, test } from "bun:test";
import {
  formatMetricDelta,
  formatMetricValue,
  machineContextText,
  observationDetail,
  observationTitle,
  orderedObservations,
  recoveryText,
  suppressedReason,
  type WhatChangedMetric,
  type WhatChangedObservation,
} from "../src/whatChanged";

const metric = (overrides: Partial<WhatChangedMetric> = {}): WhatChangedMetric => ({
  id: "cpu",
  unit: "%",
  deltaUnit: "pp",
  valueA: 14,
  valueB: 97,
  delta: 83,
  coverageA: 100,
  coverageB: 100,
  suppressed: false,
  reason: null,
  knownZero: false,
  ...overrides,
});

test("metric values and signed changes use locale units without infinite percentages", () => {
  expect(formatMetricValue("cpu", 97.123, "en")).toBe("97.1%");
  expect(formatMetricValue("ram", 1434, "en")).toBe("1,434 MiB");
  expect(formatMetricValue("read", 12.5, "en")).toBe("12.5 MiB/s");
  expect(formatMetricValue("processCount", 12, "en")).toBe("12");
  expect(formatMetricDelta(metric(), "en")).toBe("+83 pp");
  expect(formatMetricDelta(metric({ delta: -6758, id: "ram", unit: "MiB" }), "en")).toBe(
    "-6,758 MiB",
  );
  expect(formatMetricDelta(metric({ delta: 0, id: "read", unit: "MiB/s" }), "en")).toBe(
    "0 MiB/s",
  );
  expect(formatMetricDelta(metric({ delta: null }), "en")).toBe("—");
  expect(formatMetricDelta(metric({ delta: 5, id: "processCount", deltaUnit: "processes" }), "en")).toBe(
    "+5",
  );
  expect(formatMetricDelta(metric({ id: "ram", delta: -6758 }), "ru")).toContain("МиБ");
});

test("suppressed metrics and machine context are explains without claims", () => {
  expect(
    suppressedReason(
      metric({ delta: null, suppressed: true, reason: "coverage" }),
      "en",
    ),
  ).toBe("Coverage below 80% · comparison suppressed");
  expect(suppressedReason(metric({ delta: null, reason: "missing" }), "en")).toBe(
    "No comparable data",
  );
  expect(
    machineContextText({ cpuChange: 15.2, ramChange: null, finding: "cpu" }, "en"),
  ).toContain("+15.2 pp");
  expect(
    machineContextText({ cpuChange: null, ramChange: -6758, finding: "ram" }, "en"),
  ).toContain("6,758 MiB");
  expect(
    machineContextText({ cpuChange: 1, ramChange: 1, finding: "none" }, "en"),
  ).toBe("No large measured changes");
  expect(
    machineContextText({ cpuChange: null, ramChange: null, finding: "insufficient" }, "en"),
  ).toBe("Insufficient data");
});

test("observations preserve backend rank and deterministic wording", () => {
  const observations: WhatChangedObservation[] = [
    { kind: "memory", key: "1-2", rank: 2, a: 100, b: 500, delta: 400, coverageA: 100, coverageB: 100 },
    { kind: "cpu", key: "1-1", rank: 1, a: 4, b: 68, delta: 64, coverageA: 100, coverageB: 100 },
    { kind: "onlyInB", key: "3-3" },
  ];
  expect(orderedObservations(observations).map((o) => o.rank)).toEqual([1, 2, undefined]);
  expect(observationTitle(observations[1], "en")).toContain("+64 pp");
  expect(observationTitle(observations[0], "en")).toContain("+400 MiB");
  expect(observationDetail(observations[1], "en")).toContain("Before 4 pp");
  expect(observationTitle({ kind: "appeared", count: 2 }, "en")).toBe(
    "2 instances first seen during the interval",
  );
  expect(
    observationTitle({ kind: "disappeared", count: 1 }, "ru"),
  ).toContain("1");
  expect(
    observationDetail({ kind: "appeared", count: 2, evidence: "transition" }, "en"),
  ).toContain("No cause is implied");
});

test("recovery wording appears only when the CPU returned within five points", () => {
  const base = {
    available: true,
    cpuMean: 17,
    baselineCpu: 14,
    rose: true,
    returnedWithin5: true,
    elapsedStartMs: 30000,
    elapsedEndMs: 45000,
  };
  expect(recoveryText(base, "en")).toContain(
    "returned within 5 percentage points of baseline",
  );
  expect(recoveryText(base, "en")).toContain("17%");
  expect(recoveryText(base, "en")).toContain("14%");
  const notReturned = recoveryText({ ...base, returnedWithin5: false }, "en");
  expect(notReturned).not.toContain("returned within");
  expect(notReturned).toContain("17%");
  expect(recoveryText({ ...base, available: false }, "en")).toBe("");
});
