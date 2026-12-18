import React, { useEffect, useRef } from "react";
import { formatNumber, translate, unit, type Lang } from "./i18n";
import {
  formatClockMs,
  formatDurationMs,
  formatMetricDelta,
  formatMetricValue,
  machineContextText,
  metricDisplayName,
  observationDetail,
  observationTitle,
  orderedObservations,
  recoveryText,
  suppressedReason,
  type ObservationInstance,
  type WhatChangedObservation,
  type WhatChangedResult,
} from "./whatChanged";

export function WhatChangedPanel({
  result,
  loading,
  error,
  lang,
  synthetic,
  onBack,
  onRetryAlternative,
  onSelectObservation,
}: {
  result?: WhatChangedResult;
  loading: boolean;
  error: string;
  lang: Lang;
  synthetic?: boolean;
  onBack: () => void;
  onRetryAlternative: (alt: { from: number; to: number; durationMs: number }) => void;
  onSelectObservation: (obs: WhatChangedObservation) => void;
}) {
  const t = (text: string, vars?: Record<string, string | number>) =>
    translate(lang, text, vars);
  const backRef = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    backRef.current?.focus();
  }, []);
  const n = (v: number | null | undefined, digits = 1) =>
    formatNumber(lang, v ?? null, digits);
  const shownError = error
    ? error.includes("Refresh the snapshot") ||
      error.includes("WHAT_CHANGED_STALE")
      ? t("The snapshot changed. Reopen the comparison to refresh.")
      : error.includes("Save the selection first")
        ? t("Save the selection first to compare what changed.")
        : translate(lang, error)
    : "";
  const metrics = result?.metrics ?? [];
  const suppressed = metrics.filter((m) => m.suppressed && m.delta == null && (m.valueA != null || m.valueB != null || m.coverageA > 0 || m.coverageB > 0));
  const timeline = result?.timeline;
  const hasGaps = !!timeline && [...timeline.a, ...timeline.b, ...(timeline.c ?? [])].some((p) => p.gap);
  const windows = result?.windows;
  const aWindow = windows?.a;
  const bWindow = windows?.b;
  const cWindow = windows?.c ?? undefined;
  const minMs = Math.min(
    aWindow?.startMs ?? result?.selection?.startMs ?? 0,
    bWindow?.startMs ?? result?.selection?.startMs ?? 0,
  );
  const maxMs = Math.max(
    cWindow?.endMs ?? bWindow?.endMs ?? result?.selection?.endMs ?? 1,
    aWindow?.endMs ?? 1,
    1,
  );
  const observations = orderedObservations(result?.observations ?? []);
  const width = 1000;
  const height = 228;
  const left = 44;
  const right = 14;
  const top = 26;
  const bottom = 34;
  const plotW = width - left - right;
  const plotH = height - top - bottom;
  const x = (ms: number) =>
    left + ((Math.max(minMs, Math.min(maxMs, ms)) - minMs) / Math.max(1, maxMs - minMs)) * plotW;
  const y = (cpu: number) =>
    top + plotH - (Math.max(0, Math.min(100, cpu)) / 100) * plotH;
  const renderSeries = (
    points: { startMs: number; endMs: number; cpu: number | null; gap: boolean }[] | undefined,
    stroke: string,
    pattern: string | undefined,
  ) =>
    (points ?? []).map((p, i) => {
      if (p.gap) {
        return (
          <rect
            key={pattern + "-gap-" + i}
            x={x(p.startMs)}
            y={top}
            width={Math.max(1, x(p.endMs) - x(p.startMs))}
            height={plotH}
            fill="url(#wc-gap)"
          />
        );
      }
      if (p.cpu == null) {
        return (
          <line
            key={pattern + "-null-" + i}
            x1={x(p.startMs)}
            x2={x(p.endMs)}
            y1={top + plotH}
            y2={top + plotH}
            stroke="var(--line)"
            strokeWidth={1}
          />
        );
      }
      return (
        <line
          key={pattern + "-cpu-" + i}
          x1={x(p.startMs)}
          x2={x(p.endMs)}
          y1={y(p.cpu)}
          y2={y(p.cpu)}
          stroke={stroke}
          strokeWidth={2.4}
          strokeDasharray={pattern}
        />
      );
    });
  const instanceList = (
    items: ObservationInstance[] | undefined,
    direction: "b" | "a",
  ) =>
    (items ?? []).slice(0, 6).map((item) => (
      <li key={item.key}>
        <span className="wcInstance">{item.key}</span>
        {direction === "b" && item.contributionB != null && (
          <span>
            {" "}
            · {n(item.contributionB, 1)} {unit(lang, "pp")}{" "}
            <em className="wcBadge">{t("new instance")}</em>
          </span>
        )}
        {direction === "a" && item.contributionA != null && (
          <span>
            {" "}
            · {n(item.contributionA, 1)} {unit(lang, "pp")}
          </span>
        )}
      </li>
    ));
  return (
    <section className="whatChanged" aria-label={t("What changed?")}>
      <div className="wcHead">
        <button ref={backRef} className="primary" onClick={onBack}>
          {t("Back")}
        </button>
        <h2>{t("What changed?")}</h2>
        {synthetic && <span className="wcBadge">{t("Synthetic demo")}</span>}
        <div className="spacer" />
        {loading && <span role="status">{t("Comparing windows…")}</span>}
      </div>
      {shownError && (
        <p role="alert" className="error">
          {shownError}
        </p>
      )}
      {result && !result.ok && (
        <div className="wcNotice" role="status">
          {result.reason === "single_point" ? (
            <p>
              {t(
                "A single point has no duration. Drag across a range of at least 3 seconds, or use Shift with the arrow keys on the chart, then choose What changed? again.",
              )}
            </p>
          ) : result.reason === "insufficient_history" ? (
            <>
              <p>
                {t(
                  "Only {available} of history exists before this range, but the comparison needs {required}. Choose a shorter During window beginning at the same start:",
                  {
                    available: formatDurationMs(result.baseline?.availableMs, lang),
                    required: formatDurationMs(result.baseline?.requiredMs, lang),
                  },
                )}
              </p>
              <div className="wcActions">
                {result.baseline?.alternative && (
                  <button
                    className="primary"
                    onClick={() => {
                      const alt = result.baseline!.alternative!;
                      onRetryAlternative(alt);
                    }}
                  >
                    {t("Use shorter window · {duration}", {
                      duration: formatDurationMs(
                        result.baseline?.alternative?.durationMs,
                        lang,
                      ),
                    })}
                  </button>
                )}
                <button onClick={onBack}>
                  {t("View current interval observations")}
                </button>
              </div>
            </>
          ) : (
            <p>
              {t("Choose a range of at least {minimum} and try again.", {
                minimum: formatDurationMs(result.minimumMs ?? 3000, lang),
              })}
            </p>
          )}
          {result.note === "interval_observations_available" && (
            <p className="wcHint">
              {t("The current interval observations remain available behind this panel.")}
            </p>
          )}
        </div>
      )}
      {result?.ok && (
        <>
          {(suppressed.length > 0 || hasGaps) && (
            <div className="wcWarning" role="alert">
              {suppressed.map((m, i) => (
                <p key={i}>
                  {metricDisplayName(m.id, lang)}: {suppressedReason(m, lang)} ·{" "}
                  {t("Coverage Before {ca}% · During {cb}%", {
                    ca: n(m.coverageA, 0),
                    cb: n(m.coverageB, 0),
                  })}
                </p>
              ))}
              {hasGaps && (
                <p>
                  {t(
                    "Gaps interrupt measurements; lines are not drawn across gaps.",
                  )}
                </p>
              )}
            </div>
          )}
          <figure className="wcFigure">
            <svg
              viewBox={"0 0 " + width + " " + height}
              role="img"
              aria-label={t(
                "CPU over elapsed recorder time. Before precedes During; the optional After window follows.",
              )}
            >
              <defs>
                <pattern id="wc-hatch" width="8" height="8" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
                  <line x1="0" y1="0" x2="0" y2="8" stroke="var(--series)" strokeWidth="1.5" opacity="0.5" />
                </pattern>
                <pattern id="wc-gap" width="6" height="6" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
                  <line x1="0" y1="0" x2="0" y2="6" stroke="var(--line)" strokeWidth="2" />
                </pattern>
              </defs>
              {[0, 50, 100].map((pct) => (
                <g key={pct}>
                  <line
                    x1={left}
                    x2={width - right}
                    y1={y(pct)}
                    y2={y(pct)}
                    stroke="var(--line)"
                    strokeWidth={1}
                    strokeDasharray={pct === 50 ? "3 3" : undefined}
                  />
                  <text x={left - 6} y={y(pct) + 4} textAnchor="end" className="wcAxis">
                    {pct}%
                  </text>
                </g>
              ))}
              {aWindow && (
                <rect
                  x={x(aWindow.startMs)}
                  y={top}
                  width={Math.max(1, x(aWindow.endMs) - x(aWindow.startMs))}
                  height={plotH}
                  fill="var(--surface)"
                  stroke="var(--muted)"
                  strokeWidth={1.5}
                  strokeDasharray="6 4"
                />
              )}
              {bWindow && (
                <rect
                  x={x(bWindow.startMs)}
                  y={top}
                  width={Math.max(1, x(bWindow.endMs) - x(bWindow.startMs))}
                  height={plotH}
                  fill="var(--selection)"
                  stroke="var(--chart)"
                  strokeWidth={2}
                />
              )}
              {cWindow && (
                <rect
                  x={x(cWindow.startMs)}
                  y={top}
                  width={Math.max(1, x(cWindow.endMs) - x(cWindow.startMs))}
                  height={plotH}
                  fill="url(#wc-hatch)"
                  stroke="var(--series)"
                  strokeWidth={1.5}
                  strokeDasharray="2 3"
                />
              )}
              {renderSeries(timeline?.a, "var(--muted)", "5 3")}
              {renderSeries(timeline?.b, "var(--chart)", undefined)}
              {renderSeries(timeline?.c ?? undefined, "var(--series)", "2 2")}
              {aWindow && (
                <text x={x((aWindow.startMs + aWindow.endMs) / 2)} y={top - 8} textAnchor="middle" className="wcLabel muted">
                  {t("Before A")}
                </text>
              )}
              {bWindow && (
                <text x={x((bWindow.startMs + bWindow.endMs) / 2)} y={top - 8} textAnchor="middle" className="wcLabel">
                  {t("During B")}
                </text>
              )}
              {cWindow && (
                <text x={x((cWindow.startMs + cWindow.endMs) / 2)} y={top - 8} textAnchor="middle" className="wcLabel muted">
                  {t("After C")}
                </text>
              )}
              {[minMs, maxMs].map((tick, i) => (
                <text
                  key={i}
                  x={x(tick)}
                  y={height - 10}
                  textAnchor={i === 0 ? "start" : "end"}
                  className="wcAxis"
                >
                  {formatClockMs(tick, lang)}
                </text>
              ))}
            </svg>
            <figcaption className="wcLegend">
              <span><i className="wcSwatch before" />{t("Before · muted outline, dashed line")}</span>
              <span><i className="wcSwatch during" />{t("During · solid Iris line")}</span>
              {cWindow && (
                <span><i className="wcSwatch after" />{t("After · hatched pattern")}</span>
              )}
              {hasGaps && (
                <span><i className="wcSwatch gap" />{t("Gap")}</span>
              )}
            </figcaption>
          </figure>
          {aWindow && bWindow && (
            <details className="wcBounds">
              <summary>{t("Actual boundaries and coverage")}</summary>
              <p>
                {t("Before A: {start}–{end} · duration {duration}", {
                  start: formatClockMs(aWindow.startMs, lang),
                  end: formatClockMs(aWindow.endMs, lang),
                  duration: formatDurationMs(aWindow.durationMs, lang),
                })}
              </p>
              <p>
                {t("During B: {start}–{end} · duration {duration}", {
                  start: formatClockMs(bWindow.startMs, lang),
                  end: formatClockMs(bWindow.endMs, lang),
                  duration: formatDurationMs(bWindow.durationMs, lang),
                })}
              </p>
              {cWindow && (
                <p>
                  {t("After C: {start}–{end} · duration {duration}", {
                    start: formatClockMs(cWindow.startMs, lang),
                    end: formatClockMs(cWindow.endMs, lang),
                    duration: formatDurationMs(cWindow.durationMs, lang),
                  })}
                </p>
              )}
              <table className="readings">
                <thead>
                  <tr>
                    <th>{t("Metric")}</th>
                    <th>{t("Coverage Before")}</th>
                    <th>{t("Coverage During")}</th>
                  </tr>
                </thead>
                <tbody>
                  {metrics.map((m) => (
                    <tr key={m.id}>
                      <th>{metricDisplayName(m.id, lang)}</th>
                      <td>{n(m.coverageA, 0)}%</td>
                      <td>{n(m.coverageB, 0)}%</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </details>
          )}
          <table className="readings wcMetrics">
            <caption>{t("Comparison of Before and During")}</caption>
            <thead>
              <tr>
                <th>{t("Metric")}</th>
                <th>{t("Before")}</th>
                <th>{t("During")}</th>
                <th>{t("Signed change")}</th>
              </tr>
            </thead>
            <tbody>
              {metrics.map((m) => (
                <tr key={m.id} className={m.suppressed ? "suppressed" : ""}>
                  <th>
                    {metricDisplayName(m.id, lang)}
                    <small>
                      {t("Coverage {ca}% / {cb}%", {
                        ca: n(m.coverageA, 0),
                        cb: n(m.coverageB, 0),
                      })}
                    </small>
                  </th>
                  <td>
                    {formatMetricValue(m.id, m.valueA, lang)}
                    {m.knownZero && (
                      <small>{t("measured zero")}</small>
                    )}
                  </td>
                  <td>
                    {formatMetricValue(m.id, m.valueB, lang)}
                    {m.knownZero && (
                      <small>{t("measured zero")}</small>
                    )}
                  </td>
                  <td>
                    {m.delta == null ? (
                      <span className="wcSuppressed">{suppressedReason(m, lang)}</span>
                    ) : (
                      formatMetricDelta(m, lang)
                    )}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
          <div className="wcNotes">
            <p>
              {t(
                "Before is the equal-length interval immediately before the selection. Counts are peak observed values, not unique instances. Process changes use the unfiltered source. The 80% coverage rule applies independently to each metric.",
              )}
            </p>
          </div>
          {observations.length > 0 && (
            <section className="wcObservations">
              <h3>{t("Observed process changes")}</h3>
              {observations.map((obs, index) => (
                <article className="wcObs" key={(obs.key ?? obs.kind) + "-" + index}>
                  <div>
                    <strong>
                      {obs.rank ?? index + 1}. {observationTitle(obs, lang)}
                    </strong>
                    <small>{observationDetail(obs, lang)}</small>
                    {obs.kind === "appeared" && obs.evidence === "transition" && (
                      <ul className="wcInstances">
                        {instanceList(obs.instances, "b")}
                      </ul>
                    )}
                    {obs.kind === "disappeared" && obs.evidence === "transition" && (
                      <ul className="wcInstances">
                        {instanceList(obs.instances, "a")}
                      </ul>
                    )}
                    {!!obs.details?.length && (
                      <details>
                        <summary>{t("Additional findings for this instance")}</summary>
                        {obs.details.map((d, i) => (
                          <p key={i}>
                            {observationTitle(d, lang)} · {observationDetail(d, lang)}
                          </p>
                        ))}
                      </details>
                    )}
                  </div>
                  <button
                    disabled={!obs.key && !obs.instances?.length}
                    onClick={() => onSelectObservation(obs)}
                  >
                    {t("Show evidence")}
                  </button>
                </article>
              ))}
            </section>
          )}
          <section className="wcMachine">
            <h3>{t("Machine context")}</h3>
            <p>
              {result.machine
                ? machineContextText(result.machine, lang)
                : t("Insufficient data")}
            </p>
            {result.machine?.cpuChange != null && (
              <small>
                {t("Weighted mean system CPU change: {delta} pp", {
                  delta:
                    (result.machine.cpuChange > 0 ? "+" : "") +
                    n(result.machine.cpuChange, 1),
                })}
              </small>
            )}
            {result.machine?.ramChange != null && (
              <small>
                {t("Minimum available RAM change: {delta} MiB", {
                  delta:
                    (result.machine.ramChange > 0 ? "+" : "") +
                    n(result.machine.ramChange, 0),
                })}
              </small>
            )}
          </section>
          {((result.onlyInB?.length ?? 0) > 0 || (result.onlyInA?.length ?? 0) > 0) && (
            <section className="wcOnly">
              <h3>{t("Only observed in one window")}</h3>
              <p>
                {t("No transition evidence from consecutive complete scans; this is not a launch or exit claim.")}
              </p>
              {!!result.onlyInB?.length && (
                <>
                  <strong>{t("Only observed during")}</strong>
                  <ul className="wcInstances">
                    {instanceList(result.onlyInB, "b")}
                  </ul>
                </>
              )}
              {!!result.onlyInA?.length && (
                <>
                  <strong>{t("Only observed before")}</strong>
                  <ul className="wcInstances">
                    {instanceList(result.onlyInA, "a")}
                  </ul>
                </>
              )}
              <div className="wcActions">
                {(result.onlyInB ?? []).slice(0, 3).map((inst) => (
                  <button
                    key={"b-" + inst.key}
                    onClick={() =>
                      onSelectObservation({
                        kind: "onlyInB",
                        key: inst.key,
                        evidence: "only",
                      })
                    }
                  >
                    {t("Show {key}", { key: inst.key })}
                  </button>
                ))}
                {(result.onlyInA ?? []).slice(0, 3).map((inst) => (
                  <button
                    key={"a-" + inst.key}
                    onClick={() =>
                      onSelectObservation({
                        kind: "onlyInA",
                        key: inst.key,
                        evidence: "only",
                      })
                    }
                  >
                    {t("Show {key}", { key: inst.key })}
                  </button>
                ))}
              </div>
            </section>
          )}
          {result.recovery?.available && (
            <section className="wcRecovery">
              <h3>{t("After the interval")}</h3>
              <p>{recoveryText(result.recovery, lang)}</p>
            </section>
          )}
        </>
      )}
    </section>
  );
}
