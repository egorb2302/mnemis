import { test, expect } from "bun:test";
import { overlap, measures, difference } from "../src/compare";
const track = (seconds: number, marker: number, cpu: number) => ({
  marker,
  key: "",
  choices: [],
  points: Array.from({ length: seconds + 1 }, (_, t) => ({
    t,
    cpu,
    ram: 100 - t,
    commit: 70,
    io: 2,
    partial: false,
    gap: false,
    cores: 4,
    total: 200,
    process: null,
  })),
});
test("different lengths share seconds and marker offsets", () => {
  const a = track(5, 3, 40),
    b = track(8, 6, 65);
  const { tracks, left, right } = overlap([a, b], true);
  expect([left, right]).toEqual([-3, 2]);
  const [x, y] = tracks.map((t) => measures(t, left, right));
  expect(difference(x[1], y[1])).toBe(25);
  expect(x[4].value).toBe(10);
  expect(y[2].value).toBe(92);
  expect(overlap([a, b], false).right).toBe(5);
});
test("extrema include initial and post-gap samples", () => {
  const a = track(5, 0, 70);
  a.points[0].ram = 3;
  a.points[2].gap = true;
  a.points[2].commit = 97;
  a.points[3].gap = true;
  const m = measures(a.points, 0, 5);
  expect(m[2].value).toBe(3);
  expect(m[3].value).toBe(97);
  expect(difference(m[0], m[0])).toBeNull();
});
test("gaps and partial I/O exclude differences below 80 percent", () => {
  const a = track(5, 4, 50);
  a.points[2].gap = true;
  const good = measures(a.points, 0, 5);
  expect(good[1].coverage).toBe(0.8);
  a.points[3].partial = true;
  const b = measures(a.points, 0, 5);
  expect(difference(good[4], b[4])).toBeNull();
  expect(difference(good[1], b[1])).toBe(0);
  a.points[4].gap = true;
  expect(difference(good[1], measures(a.points, 0, 5)[1])).toBeNull();
});
