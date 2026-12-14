import React from "react";
export type Diagnostics = {
  frames: number;
  ram: number;
  commit: number;
  io: number;
  partialIo: number;
  incomplete: number;
  unidentified: number;
  sessionErrors: number;
  cpuSeconds: number;
};
const seconds = (n: number) =>
  n > 0 && n < 0.01
    ? "< 0.01"
    : n.toLocaleString("en-US", { maximumFractionDigits: 2 });
export const observed = (n: number, total: number) =>
  seconds(n) + " of " + seconds(total) + " s";
export function Coverage({
  view,
}: {
  view: {
    diagnostics: Diagnostics;
    duration: number;
    coverage: number | null;
    gaps: number;
  };
}) {
  const d = view.diagnostics;
  const pairs = Math.max(0, d.frames - 1);
  const counts = (n: number, total = d.frames) =>
    total ? n + " of " + total : "—";
  return (
    <details className="runs">
      <summary>
        Data coverage · {d.frames} samples
        {view.gaps ||
        d.incomplete ||
        d.unidentified ||
        d.partialIo ||
        d.ram < d.frames ||
        d.commit < d.frames ||
        d.io < pairs ||
        (view.coverage ?? 0) < 80
          ? " · Some limits apply"
          : ""}
      </summary>
      <div className="coverageGrid">
        {[
          ["System CPU", observed(d.cpuSeconds, view.duration)],
          ["Available RAM", counts(d.ram)],
          ["Commit", counts(d.commit)],
          ["I/O · sample pairs", counts(d.io, pairs)],
          ["With incomplete data", counts(d.partialIo, d.io)],
          ["Incomplete process lists", counts(d.incomplete)],
          ["Run could not be distinguished", d.unidentified],
          ["Session detection errors", d.sessionErrors],
          ["History gaps", view.gaps],
        ].map(([label, value]) => (
          <div key={label}>
            <small>{label}</small>
            <strong>{value}</strong>
          </div>
        ))}
      </div>
      <p>
        Memory is measured in individual frames. A rate requires two adjacent
        samples without a gap. CPU counts only the time that overlaps the
        selection. Errors are counted at every poll, so one process can be
        counted several times. A dash means no data.
      </p>
    </details>
  );
}
