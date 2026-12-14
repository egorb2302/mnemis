import React, { useState } from "react";
const labels = {
  cpu: "CPU",
  private: "Private memory",
  working: "Working set",
  read: "Read",
  write: "Write",
};
type Metric = keyof typeof labels;
type Point = Record<Metric, number | null> & {
  seconds: number;
  seq: number;
  present: boolean;
  gap: boolean;
};
export type Series = { samples: Point[]; children: string[]; count: number };
export function ProcessChart({
  series,
  select,
}: {
  series: Series;
  select: (a: number, b: number) => void;
}) {
  const [metric, setMetric] = useState<Metric>("cpu");
  const p = series.samples;
  const [cursor, setCursor] = useState(p.length - 1);
  const now = p[cursor];
  const memory = metric === "private" || metric === "working";
  const fmt = (v: number | null) =>
    v == null
      ? "—"
      : (v / (memory ? 1048576 : 1)).toLocaleString("en-US", {
          maximumFractionDigits: 2,
        }) + (memory ? " MiB" : metric === "cpu" ? "%" : " MiB/s");
  const values = p.flatMap((x) => x[metric] ?? []);
  const max = Math.max(...values, 0) || 1;
  const x = (t: Point) =>
    p.length === 1 ? 160 : 4 + (312 * t.seconds) / p[p.length - 1].seconds;
  let path = "",
    active = "",
    last = false;
  p.forEach((t) => {
    const value = t[metric];
    if (t.present) active += "M" + x(t) + " 91v5";
    if (value != null) {
      const pt = x(t) + " " + (82 - (value * 75) / max);
      path += (last && !t.gap ? "L" : "M") + pt + "l0.01 0";
    }
    last = value != null;
  });
  const seen = p.filter((t) => t.present);
  return (
    <section className="processChart">
      <select
        aria-label="Process metric"
        value={metric}
        onChange={(e) => setMetric(e.target.value as Metric)}
      >
        {Object.entries(labels).map(([k, name]) => (
          <option key={k} value={k}>
            {name}
          </option>
        ))}
      </select>
      <svg
        viewBox="0 0 320 100"
        role="img"
        aria-label={labels[metric] + " and the process visibility strip"}
        onPointerMove={(e) => {
          const box = e.currentTarget.getBoundingClientRect();
          const target = ((e.clientX - box.left) * 320) / box.width;
          setCursor(
            p.reduce(
              (a, t, i) =>
                Math.abs(x(t) - target) < Math.abs(x(p[a]) - target) ? i : a,
              0,
            ),
          );
        }}
      >
        <path d="M4 82H316" stroke="#ffffff1f" />
        <path
          d={path}
          fill="none"
          stroke="#d6ff3f"
          strokeWidth="2"
          strokeLinecap="round"
        />
        <path d={active} stroke="#d6ff3f" strokeWidth="3" />
        <path
          d={"M" + x(now) + " 1V99"}
          stroke="#8a8a8a"
          strokeDasharray="3 3"
        />
      </svg>
      <input
        aria-label="Process sample"
        type="range"
        min={0}
        max={p.length - 1}
        value={cursor}
        onChange={(e) => setCursor(Number(e.target.value))}
      />
      <b>
        +{now.seconds.toFixed(1)} s · {fmt(now[metric])}
      </b>
      <small>
        {!now.present
          ? "Process was not observed"
          : now[metric] == null
            ? memory
              ? "Memory unavailable"
              : "No comparable counter pair"
            : "Process is visible"}{" "}
        · the strip below shows visibility
      </small>
      {values.length > 0 && (
        <small>
          Min. {fmt(Math.min(...values))} · Max. {fmt(Math.max(...values))}
        </small>
      )}
      {seen.length > 0 && (
        <button onClick={() => select(seen[0].seq, seen[seen.length - 1].seq)}>
          Show observation period
        </button>
      )}
      {series.count > 0 && (
        <details>
          <summary>Direct children · {series.count}</summary>
          {series.children.map((name, i) => (
            <p key={i}>{name}</p>
          ))}
          {series.count > 50 &&
            "The first 50. The rest are available in the tree."}
        </details>
      )}
    </section>
  );
}
