import React, { useState } from "react";
import { formatNumber, translate, type Lang, unit } from "./i18n";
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
  lang = "en",
}: {
  series: Series;
  select: (a: number, b: number) => void;
  lang?: Lang;
}) {
  const t = (text: string, vars?: Record<string, string | number>) =>
    translate(lang, text, vars);
  const [metric, setMetric] = useState<Metric>("cpu");
  const p = series.samples;
  const [cursor, setCursor] = useState(p.length - 1);
  const now = p[cursor];
  const memory = metric === "private" || metric === "working";
  const fmt = (v: number | null) =>
    v == null
      ? "—"
      : formatNumber(lang, v / (memory ? 1048576 : 1), 2) +
        (memory
          ? " " + unit(lang, "MiB")
          : metric === "cpu"
            ? "%"
            : " " + unit(lang, "MiB") + "/" + unit(lang, "s"));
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
        aria-label={t("Process metric")}
        value={metric}
        onChange={(e) => setMetric(e.target.value as Metric)}
      >
        {Object.entries(labels).map(([k, name]) => (
          <option key={k} value={k}>
            {t(name)}
          </option>
        ))}
      </select>
      <svg
        viewBox="0 0 320 100"
        role="img"
        aria-label={t(labels[metric]) + " · process visibility"}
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
        <path d="M4 82H316" stroke="var(--line)" />
        <path
          d={path}
          fill="none"
          stroke="var(--chart)"
          strokeWidth="2"
          strokeLinecap="round"
        />
        <path d={active} stroke="var(--chart)" strokeWidth="3" />
        <path
          d={"M" + x(now) + " 1V99"}
          stroke="var(--muted)"
          strokeDasharray="3 3"
        />
      </svg>
      <input
        aria-label={t("Process sample")}
        type="range"
        min={0}
        max={p.length - 1}
        value={cursor}
        onChange={(e) => setCursor(Number(e.target.value))}
      />
      <b>
        +{now.seconds.toFixed(1)} {unit(lang, "s")} · {fmt(now[metric])}
      </b>
      <small>
        {!now.present
          ? t("Process was not observed")
          : now[metric] == null
            ? memory
              ? t("Memory unavailable")
              : t("No comparable counter pair")
            : t("Process is visible")}{" "}
        · {t("the strip below shows visibility")}
      </small>
      {values.length > 0 && (
        <small>
          {t("Min.")} {fmt(Math.min(...values))} · {t("Max.")}{" "}
          {fmt(Math.max(...values))}
        </small>
      )}
      {seen.length > 0 && (
        <button onClick={() => select(seen[0].seq, seen[seen.length - 1].seq)}>
          {t("Show observation period")}
        </button>
      )}
      {series.count > 0 && (
        <details>
          <summary>
            {t("Direct children · {n}", { n: series.count })}
          </summary>
          {series.children.map((name, i) => (
            <p key={i}>{name}</p>
          ))}
          {series.count > 50 && t("The first 50. The rest are available in the tree.")}
        </details>
      )}
    </section>
  );
}
