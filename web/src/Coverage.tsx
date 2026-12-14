import React from "react";
import { formatNumber, translate, type Lang, unit } from "./i18n";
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
const seconds = (n: number, lang: Lang) =>
  n > 0 && n < 0.01
    ? "< 0.01"
    : formatNumber(lang, n, 2);
export const observed = (n: number, total: number, lang: Lang = "en") =>
  seconds(n, lang) +
  (lang === "ru" ? " из " : " of ") +
  seconds(total, lang) +
  " " +
  unit(lang, "s");
export function Coverage({
  view,
  lang = "en",
}: {
  view: {
    diagnostics: Diagnostics;
    duration: number;
    coverage: number | null;
    gaps: number;
  };
  lang?: Lang;
}) {
  const d = view.diagnostics;
  const pairs = Math.max(0, d.frames - 1);
  const t = (text: string, vars?: Record<string, string | number>) =>
    translate(lang, text, vars);
  const counts = (n: number, total = d.frames) =>
    total
      ? lang === "ru"
        ? n + " из " + total
        : n + " of " + total
      : "—";
  return (
    <details className="runs">
      <summary>
        {t("Data coverage · {n} samples", { n: d.frames })}
        {view.gaps ||
        d.incomplete ||
        d.unidentified ||
        d.partialIo ||
        d.ram < d.frames ||
        d.commit < d.frames ||
        d.io < pairs ||
        (view.coverage ?? 0) < 80
          ? t(" · Some limits apply")
          : ""}
      </summary>
      <div className="coverageGrid">
        {[
          ["System CPU", observed(d.cpuSeconds, view.duration, lang)],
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
            <small>{t(String(label))}</small>
            <strong>{value}</strong>
          </div>
        ))}
      </div>
      <p>
        {t(
          "Memory is measured in individual frames. A rate requires two adjacent samples without a gap. CPU counts only the time that overlaps the selection. Errors are counted at every poll, so one process can be counted several times. A dash means no data.",
        )}
      </p>
    </details>
  );
}
