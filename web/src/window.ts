export type Bounds = [number, number];
export function startTime(
  ms: number,
  timeOnly: boolean,
  locale = "en-US",
) {
  const date = new Date(ms);
  return timeOnly
    ? date.toISOString().slice(11, 19)
    : date.toLocaleString(locale, { timeZone: "UTC" });
}

export function nearest(values: number[], x: number) {
  let l = 0,
    r = values.length - 1;
  while (l < r) {
    const mid = (l + r) >>> 1;
    if (values[mid] < x) l = mid + 1;
    else r = mid;
  }
  return l > 0 && x - values[l - 1] < values[l] - x ? l - 1 : l;
}
export function fit(values: number[], start: number, span: number): Bounds {
  const first = values[0],
    last = values[values.length - 1];
  const width = Math.min(Math.max(1, Math.round(span)), last - first);
  const left = Math.max(first, Math.min(last - width, start));
  let a = nearest(values, left),
    b = nearest(values, left + width);
  if (a === b && values.length > 1) {
    if (a === 0 || (b < values.length - 1 && left + width / 2 >= values[a]))
      b++;
    else a--;
  }
  return [values[a], values[b]];
}
export function zoom(
  values: number[],
  range: Bounds,
  factor: number,
  pivot: number,
): Bounds {
  const width = range[1] - range[0];
  const target = Math.max(2, Math.round(width * factor));
  return fit(values, range[0] + (width - target) * pivot, target);
}
