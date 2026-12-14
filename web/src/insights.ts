type Point = {
  seq: number;
  elapsed: number;
  cpu: number | null;
  free: number | null;
  total: number | null;
  commit: number | null;
  gap: boolean;
};
type Input = {
  from: number;
  to: number;
  points: Point[];
  coverage: number | null;
  groups: {
    label: string | null;
    pid: number | null;
    coverage: number;
    partial: boolean;
    contribution: number | null;
  }[];
};
export type Fact = { title: string; limit: string; from: number; to: number };
const n = (x: number) =>
  x.toLocaleString("en-US", { maximumFractionDigits: 1 });
export function explain(v: Input): Fact[] {
  const p = v.points.filter((x) => x.seq >= v.from && x.seq <= v.to);
  if (!p.length) return [];
  const facts: Fact[] = [];
  function add(title: string, limit: string, a = 0, b = p.length - 1) {
    facts.push({ title, limit, from: p[a].seq, to: p[b].seq });
  }
  const gaps = p.flatMap((x, i) => (i && x.gap ? [i] : []));
  if (gaps.length) {
    const i = gaps.reduce((a, b) =>
      p[b].elapsed - p[b - 1].elapsed > p[a].elapsed - p[a - 1].elapsed ? b : a,
    );
    add(
      "Recording gaps — " + gaps.length,
      "Between adjacent samples " +
        n(p[i].elapsed - p[i - 1].elapsed) +
        " s. What happened inside is unknown.",
      i - 1,
      i,
    );
  }
  const low = (v.coverage ?? 0) < 80;
  if (low)
    add(
      "Not enough CPU data to compare",
      "CPU coverage — " +
        n(v.coverage ?? 0) +
        "%. Choose a range without gaps.",
    );
  function sustained(
    valid: (x: Point) => boolean,
    seconds: number,
    cpu: boolean,
    title: string,
    limit: string,
  ) {
    let start = -1;
    for (let i = 0; i < p.length; i++) {
      if (p[i].gap) start = -1;
      if (!valid(p[i]) || (cpu && (i === 0 || p[i].gap))) {
        start = -1;
        continue;
      }
      if (start < 0) start = cpu ? i - 1 : i;
      const dt = p[i].elapsed - p[start].elapsed;
      if (dt >= seconds) {
        add(title + " · " + n(dt) + " s", limit, start, i);
        return;
      }
    }
  }
  sustained(
    (x) => x.cpu != null && x.cpu >= 95,
    10,
    true,
    "CPU at or above 95%",
    "Whole-machine load. The tree covers only the processes available in the session.",
  );
  sustained(
    (x) =>
      x.free != null &&
      x.total != null &&
      x.free < 2 ** 30 &&
      x.free < x.total * 0.05,
    15,
    false,
    "Available RAM below 5% and 1 GiB",
    "Process private memory and used physical memory are measured differently.",
  );
  sustained(
    (x) => x.commit != null && x.commit >= 95,
    15,
    false,
    "Committed at least 95% of the commit limit",
    "The limit includes physical memory and the page file.",
  );

  const named = v.groups.filter((g) => g.label);
  if (
    !low &&
    named.length &&
    named.every(
      (g) => g.contribution != null && !g.partial && g.coverage >= 80,
    ) &&
    named[0].contribution! > 0
  ) {
    const best = named[0].contribution!;
    const tied = named.filter(
      (g) => Math.abs(g.contribution! - best) < 0.000001,
    );
    if (tied.length <= 3)
      add(
        "CPU contribution among labeled runs · " + n(best) + " pp",
        tied.map((g) => g.label + " (PID " + g.pid + ")").join(", ") +
          ". The measured contribution does not prove the cause of the slowdown.",
      );
    else
      add(
        "The same CPU contribution in " + tied.length + " runs",
        "By " + n(best) + " pp each. See the contribution table for details.",
      );
  }
  let peak = -1,
    min = -1;
  p.forEach((x, i) => {
    if (i > 0 && x.cpu != null && !x.gap && (peak < 0 || x.cpu > p[peak].cpu!))
      peak = i;
    if (x.free != null && (min < 0 || x.free < p[min].free!)) min = i;
  });
  if (peak >= 0)
    add(
      "Peak CPU load · " + n(p[peak].cpu!) + "%",
      "The peak covers the whole machine. Network, driver, and GPU latency are not measured here.",
      peak - 1,
      peak,
    );
  if (min >= 0)
    add(
      "Lowest available RAM · " + n(p[min].free! / 2 ** 20) + " MiB",
      "A single sample cannot establish the cause of the memory change.",
      min,
      min,
    );
  return facts.slice(0, 3);
}
