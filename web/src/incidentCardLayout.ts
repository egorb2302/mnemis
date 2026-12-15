import { formatNumber, translate, unit, type Lang } from "./i18n";

export type CardFormat = "landscape" | "square";
export type CardPalette = "light" | "dark";

export type CardPoint = {
  startMs: number;
  endMs: number;
  cpu: number | null;
  gap: boolean;
};
export type CardProcess = {
  alias: string;
  name?: string;
  cpuContributionPp: number | null;
  coverage: number;
  partial: boolean;
};
export type CardProjection = {
  format: "mnemis-incident-card";
  version: number;
  scope: "selection" | "snapshot";
  durationMs: number;
  selectedRange: { startMs: number; endMs: number } | null;
  highlight: { startMs: number; endMs: number; kind: "selected" | "peak" } | null;
  intervals: CardPoint[];
  stats: {
    cpuPeak: number | null;
    ramMinMiB: number | null;
    ioPeakMiBps: number | null;
    cpuCoverage: number;
    ramCoverage: number;
    ioCoverage: number;
    ioPartial: boolean;
    gaps: number;
    singleSample: boolean;
  };
  processes: CardProcess[];
  processLabel: "top" | "observed";
  ranked: boolean;
  rankReason: string | null;
  warnings: {
    lowCoverage: boolean;
    gaps: boolean;
    partialProcesses: boolean;
  };
  namesHidden: boolean;
  synthetic?: boolean;
};

export const cardDimensions = (format: CardFormat) =>
  format === "square" ? { width: 1080, height: 1080 } : { width: 1200, height: 630 };

const palette = (mode: CardPalette) =>
  mode === "dark"
    ? {
        bg: "#0E0C15",
        panel: "#171421",
        panelAlt: "#1E1A2B",
        text: "#F7F4FF",
        muted: "#A7A0BC",
        line: "#2E2940",
        accent: "#9C82FF",
        accentSoft: "#2B2350",
        accentText: "#EDE7FF",
        gap: "#2B2638",
        warn: "#FBBF24",
      }
    : {
        bg: "#FAF8FF",
        panel: "#FFFFFF",
        panelAlt: "#F1EDFF",
        text: "#17151F",
        muted: "#6E6A7C",
        line: "#E2DDF0",
        accent: "#6845EB",
        accentSoft: "#EDE7FF",
        accentText: "#3B2494",
        gap: "#D9D5E5",
        warn: "#B45309",
      };

export type CardCommand =
  | {
      kind: "rect";
      x: number;
      y: number;
      w: number;
      h: number;
      fill?: string;
      stroke?: string;
      lineWidth?: number;
      radius?: number;
    }
  | {
      kind: "line";
      x1: number;
      y1: number;
      x2: number;
      y2: number;
      stroke: string;
      lineWidth: number;
      dash?: number[];
    }
  | {
      kind: "polyline";
      points: [number, number][];
      stroke: string;
      lineWidth: number;
      fill?: string;
    }
  | {
      kind: "text";
      text: string;
      x: number;
      y: number;
      font: string;
      color: string;
      align?: CanvasTextAlign;
      maxWidth?: number;
    };

export type CardLayout = {
  width: number;
  height: number;
  background: string;
  palette: ReturnType<typeof palette>;
  commands: CardCommand[];
  summary: string;
  summaryLines: string[];
  plot: { x: number; y: number; w: number; h: number };
  gapRects: { x: number; y: number; w: number; h: number }[];
  highlightRect: { x: number; y: number; w: number; h: number } | null;
};

export type Measure = (text: string, font: string) => number;

export function wrapText(
  measure: Measure,
  text: string,
  font: string,
  maxWidth: number,
  maxLines: number,
): string[] {
  const words = text.trim().split(/\s+/).filter(Boolean);
  if (!words.length) return [""];
  const lines: string[] = [];
  let current = "";
  for (const word of words) {
    const candidate = current ? current + " " + word : word;
    if (measure(candidate, font) <= maxWidth || !current) {
      if (measure(candidate, font) > maxWidth && !current) {
        // Hard-break a single long token.
        let part = "";
        for (const ch of word) {
          if (measure(part + ch, font) > maxWidth && part) {
            lines.push(part);
            part = ch;
          } else part += ch;
        }
        current = part;
      } else current = candidate;
    } else {
      lines.push(current);
      current = word;
    }
  }
  if (current) lines.push(current);
  if (lines.length <= maxLines) return lines;
  const kept = lines.slice(0, maxLines);
  let last = kept[maxLines - 1];
  const ellipsis = "…";
  while (last.length > 1 && measure(last + ellipsis, font) > maxWidth) {
    last = last.slice(0, -1).trimEnd();
  }
  kept[maxLines - 1] = last + ellipsis;
  return kept;
}

export function relativeTicks(durationMs: number, count = 4): number[] {
  if (durationMs <= 0) return [0];
  return Array.from({ length: count + 1 }, (_, i) => (durationMs * i) / count);
}

export function formatDuration(ms: number, lang: Lang) {
  const seconds = ms / 1000;
  if (seconds < 10) return formatNumber(lang, seconds, 1) + " " + unit(lang, "s");
  const total = Math.round(seconds);
  if (total < 60) return total + " " + unit(lang, "s");
  const m = Math.floor(total / 60);
  const s = total % 60;
  return m + ":" + String(s).padStart(2, "0");
}

export function buildCardLayout(
  projection: CardProjection,
  format: CardFormat,
  mode: CardPalette,
  lang: Lang,
  measure: Measure,
): CardLayout {
  const { width, height } = cardDimensions(format);
  const c = palette(mode);
  const t = (text: string, vars?: Record<string, string | number>) =>
    translate(lang, text, vars);
  const square = format === "square";
  const margin = square ? 72 : 64;
  const commands: CardCommand[] = [];
  const font = (size: number, weight = 500, mono = false) =>
    `${weight} ${size}px ${mono ? "Martian" : "Schibsted"}, "Segoe UI", sans-serif`;
  const rect = (
    x: number,
    y: number,
    w: number,
    h: number,
    fill?: string,
    stroke?: string,
    radius = 0,
    lineWidth = 1,
  ) => commands.push({ kind: "rect", x, y, w, h, fill, stroke, radius, lineWidth });
  const text = (
    value: string,
    x: number,
    y: number,
    size: number,
    weight: number,
    color: string,
    align: CanvasTextAlign = "left",
    mono = false,
    maxWidth?: number,
  ) => {
    commands.push({
      kind: "text",
      text: value,
      x,
      y,
      font: font(size, weight, mono),
      color,
      align,
      maxWidth,
    });
  };
  // Header with Pulse Iris mark.
  const markR = square ? 20 : 16;
  const markX = margin + markR;
  const markY = square ? 84 : 58;
  rect(markX - markR, markY - markR, markR * 2, markR * 2, c.accent, undefined, markR);
  rect(markX - markR * 0.45, markY - markR * 0.45, markR * 0.9, markR * 0.9, c.bg, undefined, markR * 0.45);
  const brandFont = font(square ? 26 : 21, 800);
  text("Mnemis", markX + markR + 12, markY + (square ? 8 : 6), square ? 26 : 21, 800, c.text);
  if (projection.synthetic) {
    const brandWidth = measure("Mnemis", brandFont);
    text(
      "· " + t("Synthetic example"),
      markX + markR + 12 + brandWidth,
      markY + (square ? 8 : 6),
      square ? 20 : 16,
      600,
      c.accentText,
    );
  }
  text(
    t("Incident card"),
    margin,
    square ? 136 : 102,
    square ? 34 : 28,
    750,
    c.text,
  );
  const scopeLabel =
    projection.scope === "selection" ? t("Selected range") : t("Whole snapshot");
  text(
    scopeLabel,
    width - margin,
    square ? 86 : 60,
    square ? 18 : 15,
    600,
    c.accentText,
    "right",
  );
  text(
    formatDuration(projection.durationMs, lang),
    width - margin,
    square ? 120 : 90,
    square ? 28 : 22,
    700,
    c.text,
    "right",
    true,
  );

  // CPU timeline.
  const plot = square
    ? { x: margin, y: 184, w: width - margin * 2, h: 388 }
    : { x: margin, y: 124, w: width - margin * 2, h: 210 };
  const inner = { x: plot.x + (square ? 44 : 38), y: plot.y, w: plot.w - (square ? 52 : 46), h: plot.h - 22 };
  rect(plot.x, plot.y, plot.w, plot.h, c.panel, c.line, square ? 18 : 12);
  const gridColor = c.line;
  for (const pct of [0, 50, 100]) {
    const y = inner.y + inner.h - (inner.h * pct) / 100;
    commands.push({
      kind: "line",
      x1: inner.x,
      y1: y,
      x2: inner.x + inner.w,
      y2: y,
      stroke: gridColor,
      lineWidth: 1,
      dash: pct === 50 ? [3, 3] : undefined,
    });
    text(
      pct === 0 ? "0%" : pct + "%",
      inner.x - 8,
      y + 4,
      square ? 12 : 11,
      600,
      c.muted,
      "right",
      true,
    );
  }
  const duration = Math.max(1, projection.durationMs);
  const xOf = (ms: number) => inner.x + (Math.min(duration, Math.max(0, ms)) / duration) * inner.w;
  const yOf = (cpu: number) => inner.y + inner.h - (Math.min(100, Math.max(0, cpu)) / 100) * inner.h;
  const gapRects: { x: number; y: number; w: number; h: number }[] = [];
  for (const point of projection.intervals) {
    if (!point.gap) continue;
    const x1 = xOf(point.startMs);
    const x2 = Math.max(x1 + 1, xOf(point.endMs));
    const r = { x: x1, y: inner.y, w: x2 - x1, h: inner.h };
    gapRects.push(r);
    rect(r.x, r.y, r.w, r.h, c.gap);
  }
  let highlightRect: CardLayout["highlightRect"] = null;
  if (projection.highlight) {
    const h = projection.highlight;
    const x1 = xOf(h.startMs);
    const x2 = Math.max(x1 + 2, xOf(h.endMs));
    highlightRect = { x: x1, y: inner.y, w: Math.min(x2, inner.x + inner.w) - x1, h: inner.h };
    rect(highlightRect.x, highlightRect.y, highlightRect.w, highlightRect.h, c.accentSoft);
    commands.push({
      kind: "rect",
      x: highlightRect.x,
      y: highlightRect.y,
      w: highlightRect.w,
      h: highlightRect.h,
      stroke: c.accent,
      lineWidth: square ? 2 : 1.5,
    });
    const label = h.kind === "selected" ? t("Selected range") : t("Peak CPU");
    const labelY = Math.max(plot.y + 20, inner.y + 18);
    text(
      label,
      highlightRect.x + Math.min(8, Math.max(0, highlightRect.w / 4)),
      labelY,
      square ? 14 : 12,
      650,
      c.accentText,
      "left",
      false,
      Math.max(60, inner.x + inner.w - highlightRect.x - 12),
    );
  }
  // CPU area and line split at gaps/nulls.
  const segments: CardPoint[][] = [];
  let current: CardPoint[] = [];
  for (const point of projection.intervals) {
    if (point.gap || point.cpu == null) {
      if (current.length) segments.push(current);
      current = [];
      if (point.gap) continue;
    } else current.push(point);
  }
  if (current.length) segments.push(current);
  for (const segment of segments) {
    if (segment.length === 1) {
      const p = segment[0];
      const x = (xOf(p.startMs) + xOf(p.endMs)) / 2;
      rect(x - 3, yOf(p.cpu!) - 3, 6, 6, c.accent, undefined, 3);
      continue;
    }
    const pts: [number, number][] = [];
    for (const p of segment) {
      const x1 = xOf(p.startMs);
      const x2 = xOf(p.endMs);
      const y = yOf(p.cpu!);
      if (!pts.length) pts.push([x1, y]);
      pts.push([(x1 + x2) / 2, y]);
      pts.push([x2, y]);
    }
    const base = inner.y + inner.h;
    const area: [number, number][] = [...pts, [pts[pts.length - 1][0], base], [pts[0][0], base]];
    commands.push({ kind: "polyline", points: area, stroke: "transparent", lineWidth: 0, fill: c.accentSoft });
    commands.push({
      kind: "polyline",
      points: pts,
      stroke: c.accent,
      lineWidth: square ? 3 : 2.4,
    });
  }
  text(
    projection.stats.singleSample ? t("Single sample") : t("System CPU · 0 to 100%"),
    plot.x + 16,
    plot.y + 20,
    square ? 14 : 12,
    600,
    c.muted,
  );
  // Relative axis labels.
  const ticks = relativeTicks(projection.durationMs, 4);
  for (const tick of ticks) {
    const x = xOf(tick);
    const align: CanvasTextAlign = tick === 0 ? "left" : tick === duration ? "right" : "center";
    text(
      formatDuration(tick, lang),
      x,
      plot.y + plot.h - 7,
      square ? 13 : 11,
      550,
      c.muted,
      align,
      true,
    );
  }
  // Legend: gap and highlight.
  let legendX = plot.x;
  const legendY = plot.y + plot.h + (square ? 30 : 22);
  if (projection.warnings.gaps) {
    rect(legendX, legendY - 10, 16, 10, c.gap, c.line);
    text(t("Gap"), legendX + 24, legendY, square ? 14 : 12, 550, c.muted);
    legendX += justify(measure, t("Gap"), font(square ? 14 : 12, 550), 80);
  }
  if (projection.highlight) {
    rect(legendX, legendY - 10, 16, 10, c.accentSoft, c.accent);
    text(
      projection.highlight.kind === "selected" ? t("Selected range") : t("Peak CPU interval"),
      legendX + 24,
      legendY,
      square ? 14 : 12,
      550,
      c.muted,
    );
  }

  // Statistics boxes.
  const cpu = projection.stats.cpuPeak;
  const ram = projection.stats.ramMinMiB;
  const io = projection.stats.ioPeakMiBps;
  const stats = [
    {
      label: t("Peak sampled CPU"),
      value: cpu == null ? "—" : formatNumber(lang, cpu, 1) + "%",
    },
    {
      label: t("Lowest available RAM"),
      value:
        ram == null
          ? "—"
          : formatNumber(lang, ram, 0) + " " + unit(lang, "MiB"),
    },
    {
      label: t("Peak observed I/O · read + write"),
      value:
        io == null
          ? "—"
          : formatNumber(lang, io, 1) +
            " " +
            unit(lang, "MiB") +
            "/" +
            unit(lang, "s"),
    },
  ];
  const statsY = square ? 680 : 390;
  const statsH = square ? 78 : 52;
  const gap = square ? 18 : 14;
  const boxW = (plot.w - gap * 2) / 3;
  stats.forEach((s, i) => {
    const x = plot.x + i * (boxW + gap);
    rect(x, statsY, boxW, statsH, c.panel, c.line, square ? 14 : 10);
    text(s.label, x + 14, statsY + (square ? 26 : 20), square ? 14 : 11, 600, c.muted, "left", false, boxW - 28);
    text(s.value, x + 14, statsY + (square ? 58 : 44), square ? 26 : 21, 700, c.text, "left", true, boxW - 28);
  });

  // One short evidence-based summary.
  const scopeText =
    projection.scope === "selection"
      ? t("the selected range")
      : t("the whole snapshot");
  const cpuText = cpu == null ? "—" : formatNumber(lang, cpu, 1) + "%";
  const ramText =
    ram == null ? "—" : formatNumber(lang, ram, 0) + " " + unit(lang, "MiB");
  const ioText =
    io == null
      ? "—"
      : formatNumber(lang, io, 1) +
        " " +
        unit(lang, "MiB") +
        "/" +
        unit(lang, "s");
  const summary = projection.stats.singleSample
    ? t(
        "Single sample in {scope}: available RAM {ram}; CPU and I/O need two samples.",
        { scope: scopeText, ram: ramText },
      )
    : t(
        "Observed in {scope}: system CPU peaked at {cpu}, available RAM reached {ram}, and observed process read + write I/O peaked at {io}.",
        { scope: scopeText, cpu: cpuText, ram: ramText, io: ioText },
      );
  const summaryFont = font(square ? 19 : 15, 500);
  const summaryY = statsY + statsH + (square ? 50 : 26);
  const summaryLines = wrapText(measure, summary, summaryFont, plot.w, square ? 2 : 2);
  summaryLines.forEach((line, i) => {
    text(
      line,
      plot.x,
      summaryY + i * (square ? 28 : 20),
      square ? 19 : 15,
      500,
      c.text,
      "left",
      false,
      plot.w,
    );
  });

  // Processes (up to three rows).
  const procY = summaryY + (square ? 72 : 38);
  const procLabel =
    projection.processLabel === "top"
      ? t("Top processes by observed CPU contribution")
      : t("Observed processes · ranking incomplete");
  text(procLabel, plot.x, procY, square ? 15 : 12, 650, c.muted, "left", false, plot.w);
  const rows = projection.processes.slice(0, 3);
  if (!rows.length) {
    const reason =
      projection.rankReason === "no_process_cpu_pairs"
        ? t("No process CPU pairs in this range")
        : projection.rankReason === "incomplete_enumeration"
          ? t("Process ranking omitted: incomplete process enumeration")
          : projection.rankReason === "low_cpu_coverage"
            ? t("Process ranking omitted: low CPU coverage")
            : t("No process readings in this range");
    const lines = wrapText(measure, reason, font(square ? 16 : 14, 500), plot.w, 2);
    lines.forEach((line, i) =>
      text(
        line,
        plot.x,
        procY + (square ? 34 : 26) + i * (square ? 22 : 18),
        square ? 16 : 14,
        500,
        c.muted,
        "left",
        false,
        plot.w,
      ),
    );
  } else {
    const rowH = square ? 38 : 21;
    const start = procY + (square ? 22 : 12);
    const maxContrib = Math.max(
      1,
      ...rows.map((r) => Math.abs(r.cpuContributionPp ?? 0)),
    );
    rows.forEach((r, i) => {
      const y = start + i * rowH;
      rect(plot.x, y, plot.w, rowH - (square ? 8 : 4), i % 2 === 0 ? c.panel : c.panelAlt, undefined, 8);
      const label = r.name ? r.alias + " · " + r.name : r.alias;
      text(
        label,
        plot.x + 12,
        y + (square ? 23 : 15),
        square ? 17 : 13,
        600,
        c.text,
        "left",
        false,
        plot.w * 0.6,
      );
      const value =
        r.cpuContributionPp == null
          ? "—"
          : formatNumber(lang, r.cpuContributionPp, 1) + " " + unit(lang, "pp");
      const note = r.partial ? " · " + t("partial") : "";
      text(
        value + note,
        plot.x + plot.w - 12,
        y + (square ? 23 : 15),
        square ? 16 : 12,
        600,
        r.partial ? c.warn : c.accentText,
        "right",
        true,
      );
      const barW = (plot.w * 0.18 * Math.abs(r.cpuContributionPp ?? 0)) / maxContrib;
      rect(plot.x + plot.w * 0.34, y + rowH / 2 - 3, plot.w * 0.18, 6, c.line, undefined, 3);
      rect(plot.x + plot.w * 0.34, y + rowH / 2 - 3, Math.max(0, barW), 6, c.accent, undefined, 3);
    });
  }

  // Explicit coverage warning.
  if (projection.warnings.lowCoverage || projection.warnings.gaps || projection.warnings.partialProcesses) {
    const warningParts = [];
    if (projection.warnings.lowCoverage) warningParts.push(t("coverage is incomplete"));
    if (projection.warnings.gaps) warningParts.push(t("gaps are shown"));
    if (projection.warnings.partialProcesses) warningParts.push(t("some process rows are partial"));
    const warning = t("Coverage warning: {parts}.", { parts: warningParts.join(", ") });
    const lines = wrapText(measure, warning, font(square ? 14 : 12, 600), plot.w, 1);
    text(
      lines[0],
      plot.x,
      height - (square ? 32 : 28),
      square ? 14 : 12,
      600,
      c.warn,
      "left",
      false,
      plot.w,
    );
  }
  return {
    width,
    height,
    background: c.bg,
    palette: c,
    commands,
    summary,
    summaryLines,
    plot,
    gapRects,
    highlightRect,
  };
}

function justify(measure: Measure, text: string, font: string, min: number) {
  return Math.max(min, measure(text, font) + 48);
}
