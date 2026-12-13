export type Point = {
  t: number;
  cpu: number | null;
  ram: number | null;
  commit: number | null;
  io: number | null;
  gap: boolean;
  partial: boolean;
  cores: number;
  total: number | null;
  process: number | null;
};
export type Track = {
  points: Point[];
  marker: number | null;
  choices: [string, string][];
  key: string;
};
export type Metric = {
  name: string;
  value: number | null;
  unit: string;
  coverage: number;
};
export function overlap(pair: Track[], marks: boolean) {
  const tracks = pair.map((s) =>
    s.points.map((p) => ({ ...p, t: p.t - (marks ? (s.marker ?? 0) : 0) })),
  );
  return {
    tracks,
    left: Math.max(...tracks.map((t) => t[0].t)),
    right: Math.min(...tracks.map((t) => t.at(-1)!.t)),
  };
}
export function measures(points: Point[], from: number, to: number) {
  let cpu = 0,
    c = 0,
    ram = Infinity,
    r = 0,
    commit = -Infinity,
    k = 0,
    io = 0,
    j = 0,
    known = false,
    observed = 0,
    proc = 0,
    p = 0;
  const duration = to - from;
  for (const sample of points) {
    if (sample.t < from || sample.t > to) continue;
    if (sample.ram != null) ram = Math.min(ram, sample.ram);
    if (sample.commit != null) commit = Math.max(commit, sample.commit);
  }
  for (let i = 1; i < points.length; i++) {
    const b = points[i],
      a = points[i - 1];
    const dt = Math.min(to, b.t) - Math.max(from, a.t);
    if (dt <= 0 || b.gap) continue;
    observed += dt;
    if (b.cpu != null) {
      cpu += b.cpu * dt;
      c += dt;
    }
    if (b.process != null) {
      proc += b.process * dt;
      p += dt;
    }
    if (b.io != null) {
      known = true;
      io += (b.io * dt) / (b.t - a.t);
      if (!b.partial) j += dt;
    }
    if (b.t <= to && b.ram != null) {
      r += dt;
    }
    if (b.t <= to && b.commit != null) {
      k += dt;
    }
  }
  const metric = (
    name: string,
    value: number,
    unit: string,
    dt: number,
  ): Metric => ({
    name,
    value: Number.isFinite(value) ? value : null,
    unit,
    coverage: duration > 0 ? Math.min(1, dt / duration) : 0,
  });
  return [
    metric("Наблюдение", observed, "с", observed),
    metric("CPU системы", cpu / c, "%", c),
    metric("Минимум доступной RAM", ram, "МиБ", r),
    metric("Пик commit", commit, "%", k),
    metric("Известный ввод-вывод", known ? io : NaN, "МиБ", j),
    metric("Разрывы", (100 * (duration - observed)) / duration, "%", duration),
    metric("CPU выбранного процесса", proc / p, "%", p),
  ];
}
export function difference(a: Metric, b: Metric) {
  if (
    a.coverage < 0.8 ||
    b.coverage < 0.8 ||
    a.value == null ||
    b.value == null
  )
    return null;
  return b.value - a.value;
}
