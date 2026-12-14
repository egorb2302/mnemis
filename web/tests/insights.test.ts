import { test, expect } from "bun:test";
import { explain } from "../src/insights";
test("unmeasured named launch prevents ranking", () => {
  const v = sample();
  const groups = [
    v.groups[0],
    { ...v.groups[1], coverage: 0, contribution: null },
  ];
  expect(explain({ ...v, groups }).some((f) => f.title.includes("contribution"))).toBe(
    false,
  );
});
function sample() {
  return {
    from: 0,
    to: 18,
    coverage: 100,
    points: Array.from({ length: 19 }, (_, seq) => ({
      seq,
      elapsed: seq,
      cpu: 96,
      free: 2 ** 30,
      total: 16 * 2 ** 30,
      commit: 10,
      gap: false,
    })),
    groups: ["A", "B"].map((label, pid) => ({
      label,
      pid,
      contribution: 25,
      partial: false,
      coverage: 90,
    })),
  };
}
test("ties, sustained CPU and exact bounds", () => {
  const v = sample();
  v.from = 4;
  const facts = explain(v);
  expect(facts).toHaveLength(3);
  expect(facts[0].from).toBe(4);
  expect(facts[0].to).toBe(14);
  expect(facts[1].limit).toContain("A (PID 0), B (PID 1)");
});
test("gap breaks sustained load and insufficient data hides ranking", () => {
  const v = sample();
  v.coverage = 79;
  v.points[9].gap = true;
  const facts = explain(v);
  expect(facts[0].from).toBe(8);
  expect(facts[0].to).toBe(9);
  expect(
    facts.some(
      (f) => f.title.includes("at or above") || f.title.includes("contribution"),
    ),
  ).toBe(false);
});
test("memory needs both thresholds and 15 seconds", () => {
  const v = sample();
  v.points.forEach((x) => {
    x.free = 100;
    x.cpu = 5;
  });
  v.groups[0].partial = true;
  expect(explain(v)[0].to).toBe(15);
  v.to = 14;
  expect(
    explain(v).some(
      (f) => f.title.includes("Available") || f.title.includes("contribution"),
    ),
  ).toBe(false);
});
