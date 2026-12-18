import { formatNumber, translate, unit, type Lang } from "./i18n";

export type WhatChangedMetric = {
  id: string;
  unit: string;
  deltaUnit: string;
  valueA: number | null;
  valueB: number | null;
  delta: number | null;
  coverageA: number;
  coverageB: number;
  suppressed: boolean;
  reason: string | null;
  knownZero: boolean;
};
export type ObservationInstance = {
  key: string;
  contributionB?: number | null;
  coverageB?: number;
  contributionA?: number | null;
  coverageA?: number;
};
export type WhatChangedObservation = {
  rank?: number;
  kind:
    | "cpu"
    | "memory"
    | "read"
    | "write"
    | "appeared"
    | "disappeared"
    | string;
  key?: string;
  score?: number;
  a?: number | null;
  b?: number | null;
  delta?: number | null;
  coverageA?: number;
  coverageB?: number;
  threshold?: number;
  unit?: string;
  count?: number;
  instances?: ObservationInstance[];
  evidence?: string;
  details?: WhatChangedObservation[];
};
export type WhatChangedWindow = {
  startMs: number;
  endMs: number;
  durationMs: number;
  fromSeq?: number | null;
  toSeq?: number | null;
  cpuMean?: number | null;
  ramMinMiB?: number | null;
  commitPeak?: number | null;
  processPeak?: number | null;
  read?: number | null;
  write?: number | null;
};
export type TimelinePoint = {
  startMs: number;
  endMs: number;
  cpu: number | null;
  gap: boolean;
};
export type WhatChangedResult = {
  ok: boolean;
  reason?: string | null;
  minimumMs?: number;
  note?: string | null;
  selection?: {
    from: number;
    to: number;
    startMs: number;
    endMs: number;
    durationMs: number;
    singlePoint: boolean;
  };
  baseline?: {
    status: string;
    availableMs: number;
    requiredMs: number;
    alternative?:
      | { from: number; to: number; durationMs: number; baselineMs: number }
      | null;
  };
  windows?: {
    a?: WhatChangedWindow;
    b?: WhatChangedWindow;
    c?: WhatChangedWindow | null;
  };
  timeline?: {
    a: TimelinePoint[];
    b: TimelinePoint[];
    c?: TimelinePoint[] | null;
  };
  metrics: WhatChangedMetric[];
  observations: WhatChangedObservation[];
  onlyInB?: ObservationInstance[];
  onlyInA?: ObservationInstance[];
  machine?: {
    cpuChange: number | null;
    ramChange: number | null;
    finding: "cpu" | "ram" | "none" | "insufficient" | null;
  };
  recovery?: {
    available: boolean;
    window?: WhatChangedWindow | null;
    cpuMean?: number | null;
    baselineCpu?: number | null;
    coverage?: number;
    rose?: boolean;
    returnedWithin5?: boolean;
    elapsedStartMs?: number;
    elapsedEndMs?: number;
  };
};
export type WhatChangedError = { code?: string; error?: string };

export const METRIC_LABELS: Record<string, string> = {
  cpu: "Weighted mean system CPU",
  ram: "Minimum available RAM",
  commit: "Peak commit",
  processCount: "Peak observed process count",
  read: "Observed read rate",
  write: "Observed write rate",
};

export function orderedObservations(
  observations: WhatChangedObservation[],
): WhatChangedObservation[] {
  return observations
    .map((observation, index) => ({ observation, index }))
    .sort((x, y) => {
      const xr = x.observation.rank ?? x.index + 1;
      const yr = y.observation.rank ?? y.index + 1;
      return xr - yr || x.index - y.index;
    })
    .map((entry) => entry.observation);
}

export function formatDurationMs(ms: number | null | undefined, lang: Lang) {
  if (ms == null) return "—";
  const seconds = ms / 1000;
  return (
    formatNumber(lang, seconds, seconds < 10 ? 1 : 0) + " " + unit(lang, "s")
  );
}

export function formatClockMs(ms: number | null | undefined, lang: Lang) {
  if (ms == null) return "—";
  const total = Math.max(0, Math.round(ms / 1000));
  const m = Math.floor(total / 60);
  const s = total % 60;
  return lang === "ru" ? `${m}:${String(s).padStart(2, "0")}` : `${m}:${String(s).padStart(2, "0")}`;
}

export function formatMetricValue(
  id: string,
  value: number | null | undefined,
  lang: Lang,
) {
  if (value == null) return "—";
  if (id === "cpu" || id === "commit")
    return formatNumber(lang, value, 1) + "%";
  if (id === "ram")
    return formatNumber(lang, value, 0) + " " + unit(lang, "MiB");
  if (id === "processCount")
    return formatNumber(lang, value, 0);
  if (id === "read" || id === "write")
    return (
      formatNumber(lang, value, 1) + " " + unit(lang, "MiB") + "/" + unit(lang, "s")
    );
  return formatNumber(lang, value, 1);
}

export function formatMetricDelta(
  metric: WhatChangedMetric,
  lang: Lang,
) {
  if (metric.delta == null) return "—";
  const sign = metric.delta > 0 ? "+" : "";
  const abs = Math.abs(metric.delta);
  const digits = metric.id === "ram" || metric.id === "processCount" ? 0 : 1;
  const num = sign === "+" ? "+" : "-";
  const value = formatNumber(lang, abs, digits);
  const unitText =
    metric.id === "cpu" || metric.id === "commit"
      ? unit(lang, "pp")
      : metric.id === "ram"
        ? unit(lang, "MiB")
        : metric.id === "processCount"
          ? ""
          : unit(lang, "MiB") + "/" + unit(lang, "s");
  const signPrefix = metric.delta === 0 ? "" : num;
  return (signPrefix + value + (unitText ? " " + unitText : "")).trim();
}

export function metricDisplayName(id: string, lang: Lang) {
  return translate(lang, METRIC_LABELS[id] ?? id);
}

export function observationTitle(obs: WhatChangedObservation, lang: Lang) {
  const t = (text: string, vars?: Record<string, string | number>) =>
    translate(lang, text, vars);
  const n = (value: number | null | undefined, digits = 1) =>
    formatNumber(lang, value ?? null, digits);
  if (obs.kind === "cpu") {
    return t("CPU contribution changed by {delta} pp", {
      delta: (obs.delta ?? 0) > 0 ? "+" + n(obs.delta, 1) : n(obs.delta, 1),
    });
  }
  if (obs.kind === "memory") {
    return t("Private memory peak changed by {delta} MiB", {
      delta:
        (obs.delta ?? 0) > 0
          ? "+" + n(obs.delta, 0)
          : n(obs.delta, 0),
    });
  }
  if (obs.kind === "read") {
    return t("Observed read rate changed by {delta} MiB/s", {
      delta:
        (obs.delta ?? 0) > 0
          ? "+" + n(obs.delta, 1)
          : n(obs.delta, 1),
    });
  }
  if (obs.kind === "write") {
    return t("Observed write rate changed by {delta} MiB/s", {
      delta:
        (obs.delta ?? 0) > 0
          ? "+" + n(obs.delta, 1)
          : n(obs.delta, 1),
    });
  }
  if (obs.kind === "appeared") {
    return t("{n} instances first seen during the interval", {
      n: obs.count ?? obs.instances?.length ?? 0,
    });
  }
  if (obs.kind === "disappeared") {
    return t("{n} instances no longer observed during the interval", {
      n: obs.count ?? obs.instances?.length ?? 0,
    });
  }
  return obs.kind;
}

export function observationDetail(obs: WhatChangedObservation, lang: Lang) {
  const t = (text: string, vars?: Record<string, string | number>) =>
    translate(lang, text, vars);
  const n = (value: number | null | undefined, digits = 1) =>
    formatNumber(lang, value ?? null, digits);
  if (
    obs.kind === "cpu" ||
    obs.kind === "memory" ||
    obs.kind === "read" ||
    obs.kind === "write"
  ) {
    const unitText =
      obs.kind === "cpu"
        ? unit(lang, "pp")
        : obs.kind === "memory"
          ? unit(lang, "MiB")
          : unit(lang, "MiB") + "/" + unit(lang, "s");
    return t("Before {a} {unit} · During {b} {unit} · Coverage {ca}% / {cb}%", {
      a: n(obs.a, obs.kind === "memory" ? 0 : 2),
      b: n(obs.b, obs.kind === "memory" ? 0 : 2),
      unit: unitText,
      ca: n(obs.coverageA, 0),
      cb: n(obs.coverageB, 0),
    });
  }
  if (obs.kind === "appeared" || obs.kind === "disappeared") {
    return t("Observed between consecutive complete scans in the During window. No cause is implied.", {});
  }
  return "";
}

export function machineContextText(
  machine: NonNullable<WhatChangedResult["machine"]>,
  lang: Lang,
) {
  const t = (text: string, vars?: Record<string, string | number>) =>
    translate(lang, text, vars);
  const n = (v: number | null, digits = 1) => formatNumber(lang, v, digits);
  if (machine.finding === "cpu" && machine.cpuChange != null) {
    const delta = machine.cpuChange;
    return t("System CPU changed by {delta} pp between Before and During", {
      delta: (delta > 0 ? "+" : "") + n(delta, 1),
    });
  }
  if (machine.finding === "ram" && machine.ramChange != null) {
    return t("Available RAM decreased by {n} MiB between Before and During", {
      n: n(Math.abs(machine.ramChange), 0),
    });
  }
  if (machine.finding === "none") {
    return t("No large measured changes");
  }
  if (machine.finding === "insufficient") {
    return t("Insufficient data");
  }
  return t("No large measured changes");
}

export function recoveryText(
  recovery: NonNullable<WhatChangedResult["recovery"]>,
  lang: Lang,
) {
  const t = (text: string, vars?: Record<string, string | number>) =>
    translate(lang, text, vars);
  const n = (value: number | null | undefined, digits = 1) =>
    formatNumber(lang, value ?? null, digits);
  if (!recovery.available) return "";
  if (recovery.returnedWithin5) {
    return t(
      "CPU returned within 5 percentage points of baseline: {c}% averaged from {start} to {end} ({a}% before)",
      {
        c: n(recovery.cpuMean, 1),
        start: formatClockMs(recovery.elapsedStartMs, lang),
        end: formatClockMs(recovery.elapsedEndMs, lang),
        a: n(recovery.baselineCpu, 1),
      },
    );
  }
  return t("After the interval, observed CPU averaged {c}% from {start} to {end}", {
    c: n(recovery.cpuMean, 1),
    start: formatClockMs(recovery.elapsedStartMs, lang),
    end: formatClockMs(recovery.elapsedEndMs, lang),
  });
}

export function suppressedReason(metric: WhatChangedMetric, lang: Lang) {
  const t = (text: string) => translate(lang, text);
  if (metric.reason === "coverage")
    return t("Coverage below 80% · comparison suppressed");
  if (metric.reason === "missing") return t("No comparable data");
  return "";
}
