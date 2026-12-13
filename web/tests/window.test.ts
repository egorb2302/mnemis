import { test, expect } from "bun:test";
import { fit, zoom, startTime } from "../src/window";
test("launch stays in UTC across selections with changing offsets", () => {
  const started = Date.UTC(2026, 9, 25, 1, 30);
  const samples = [
    { started, offset: 120 },
    { started, offset: 60 },
  ];
  expect(samples.map((p) => startTime(p.started, true))).toEqual([
    "01:30:00",
    "01:30:00",
  ]);
});
const full = Array.from({ length: 1200 }, (_, i) => i + 300);
test("move inside retained bounds", () => {
  expect(fit(full, 0, 60)).toEqual([300, 360]);
  expect(fit(full, 1500, 60)).toEqual([1439, 1499]);
  expect(fit(full, 300, 1200)).toEqual([300, 1499]);
});
test("cursor remains anchored", () => {
  expect(zoom(full, [600, 900], 0.5, 0.2)).toEqual([630, 780]);
});
test("missing and single frames", () => {
  expect(zoom([1, 2, 100], [100, 100], 2, 0.5)).toEqual([2, 100]);
  expect(fit([70], 0, 600)).toEqual([70, 70]);
  expect(fit([10, 11, 100, 101], 26, 40)).toEqual([11, 100]);
  expect(fit([10, 11, 100, 101], 50, 12)).toEqual([11, 100]);
});
