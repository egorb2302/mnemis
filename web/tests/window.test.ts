import { test, expect } from "bun:test";
import { fit, zoom } from "../src/window";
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
