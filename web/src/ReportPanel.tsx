import React from "react";
import { formatNumber, translate, type Lang, unit } from "./i18n";
type N = number | null;
export type Report = {
  own: boolean;
  duration: number;
  processes: number;
  points: [number, number, N, N, N][];
  rows: [
    { id: number; parentId: N; relation: string },
    [number, N, N, N, N, N],
  ][];
  marks: [number, string][];
  gaps: [number, number, string][];
  page: number;
  count: number;
  index: number;
};
export function ReportPanel({
  data: d,
  request,
  error,
  written,
  lang = "en",
}: {
  data: Report;
  request: (op: string, fields?: Record<string, unknown>) => unknown;
  error: string;
  written: boolean;
  lang?: Lang;
}) {
  const t = (text: string, vars?: Record<string, string | number>) =>
    translate(lang, text, vars);
  const sec = (n: number) =>
    formatNumber(lang, n / 1000, 3) + " " + unit(lang, "s");
  const pct = (v: N) =>
    v == null ? "—" : formatNumber(lang, v / 100, 2) + "%";
  const [a, b, c, ram, k] = d.points[d.index];
  const page = (index: number, page = 0) =>
    request("reportPage", { index, page });
  return (
    <main className="report">
      <div className="bar">
        <h1>{d.own ? t("Export preview") : t("External report")}</h1>
        <div className="spacer" />
        {d.own ? (
          <button
            className="primary"
            disabled={written}
            onClick={() => request("reportSave")}
          >
            {t("Save JSON…")}
          </button>
        ) : (
          <button onClick={() => request("reportOpen")}>
            {t("Open another…")}
          </button>
        )}
        <button onClick={() => request("reportClose")}>{t("Close")}</button>
      </div>
      {error && (
        <div role="alert" className="error">
          {error}
        </div>
      )}
      {written && (
        <p role="status">{t("The file was saved on this computer.")}</p>
      )}
      <section className="compare">
        <p>
          {d.own
            ? t(
                "Names, PIDs, paths, absolute times, titles, notes, and personal labels are excluded. Relative timing, the process tree, and resource values can still reveal details about the computer.",
              )
            : t(
                "Read-only. Nothing was added to the library. Process numbers apply only inside the file.",
              )}
        </p>
        <strong>
          {t("{duration} · processes {processes} · intervals {intervals} · gaps {gaps}", {
            duration: sec(d.duration),
            processes: d.processes,
            intervals: d.points.length,
            gaps: d.gaps.length,
          })}
        </strong>
        <svg
          role="img"
          aria-label={t("CPU over time, 0 to 100 percent")}
          viewBox="0 0 1000 110"
          style={{ width: "100%", height: 120, background: "var(--bg)" }}
          preserveAspectRatio="none"
        >
          {d.gaps.map(([x, y]) => (
            <rect
              key={x}
              x={(x * 1000) / d.duration}
              y={0}
              width={((y - x) * 1000) / d.duration}
              height={110}
              fill="var(--soft)"
            />
          ))}
          {d.points.map(([x, y, cpu], i) =>
            cpu == null ? null : (
              <line
                key={x}
                x1={(x * 1000) / d.duration}
                x2={(y * 1000) / d.duration}
                y1={105 - cpu / 100}
                y2={105 - cpu / 100}
                stroke={i === d.index ? "var(--chart)" : "var(--series)"}
                strokeWidth={4}
              />
            ),
          )}
          <line
            x1={(b * 1000) / d.duration}
            x2={(b * 1000) / d.duration}
            y1={0}
            y2={110}
            stroke="var(--text)"
            strokeWidth={2}
          />
        </svg>
        <label>
          {t("Interval {n}", { n: d.index + 1 })}
          <input
            type="range"
            min={0}
            max={d.points.length - 1}
            value={d.index}
            onChange={(e) => page(+e.target.value)}
          />
        </label>
        <p>
          {sec(a)} — {sec(b)} · CPU {pct(c)} ·{" "}
          {t("available")}{" "}
          {ram == null ? "—" : formatNumber(lang, ram, 1, "—") + " " + unit(lang, "MiB")} ·{" "}
          {t("commit")} {pct(k)}
        </p>
        <details>
          <summary>{t("Markers and gaps")}</summary>
          {d.marks.map(([x, label], i) => (
            <p key={i}>
              {sec(x)} · {t(label)}
            </p>
          ))}
          {d.gaps.map(([x, y, label]) => (
            <p key={x}>
              {sec(x)} — {sec(y)} · {t(label)}
            </p>
          ))}
        </details>
        <div className="readings">
          <table>
            <thead>
              <tr>
                {[
                  "Process",
                  "Parent",
                  "CPU",
                  "Private, MiB",
                  "WS, MiB",
                  "Read, KiB",
                  "Write, KiB",
                ].map((x) => (
                  <th key={x}>{t(x)}</th>
                ))}
              </tr>
            </thead>
            <tbody>
              {d.rows.map(([p, row]) => (
                <tr key={p.id}>
                  <th>{p.id}</th>
                  <td>
                    {p.parentId ??
                      (p.relation === "root" ? t("Root") : t("Unknown"))}
                  </td>
                  <td>{pct(row[1])}</td>
                  {row.slice(2).map((v, i) => (
                    <td key={i}>
                      {v == null ? "—" : formatNumber(lang, v, 0, "—")}
                    </td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
        <div className="bar">
          <button disabled={!d.page} onClick={() => page(d.index, d.page - 1)}>
            {t("Back")}
          </button>
          {t("{rows} rows · page {page}", {
            rows: d.count,
            page: d.page + 1,
          })}
          <button
            disabled={100 * (d.page + 1) >= d.count}
            onClick={() => page(d.index, d.page + 1)}
          >
            {t("Next")}
          </button>
        </div>
      </section>
    </main>
  );
}
