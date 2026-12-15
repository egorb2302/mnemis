import React, { useEffect, useRef, useState } from "react";
import { createRoot } from "react-dom/client";
import {
  Activity,
  Archive,
  Settings2,
  Pause,
  Play,
  Bookmark,
  Search,
  Maximize2,
  ChevronRight,
  ChevronDown,
  ListTree,
  List,
  ChevronLeft,
  X,
  Cpu,
  MemoryStick,
  ArrowLeftRight,
  Layers3,
  Radio,
  Clock3,
  MousePointer2,
  ArrowUpRight,
  Check,
  ChartNoAxesCombined,
  RefreshCcw,
  Image as ImageIcon,
  Eye,
} from "lucide-react";
import "./main.css";
import { fit, zoom, type Bounds } from "./window";
import { explain } from "./insights";
import { ProcessChart, type Series } from "./ProcessChart";
import { Coverage, observed, type Diagnostics } from "./Coverage";
import { BridgeError, errorFromReply, isConnectionCode } from "./errors";
import {
  formatNumber,
  memory,
  translate,
  localeOf,
  unit,
  type Lang,
} from "./i18n";

type Sample = {
  elapsed: number;
  seq: number;
  time: number;
  offset: number | null;
  cpu: number | null;
  free: number | null;
  total: number | null;
  io: number | null;
  commit: number | null;
  partial: boolean;
  gap: boolean;
};
type Row = {
  now: Pick<Row, "cpu" | "peak" | "workingPeak" | "read" | "write"> | null;
  samples: number;
  memorySamples: number;
  workingPeak: number | null;
  readSeconds: number;
  writeSeconds: number;
  key: string;
  pid: number;
  name: string;
  parent: string | null;
  cpu: number | null;
  seen: number | null;
  depth: number;
  children: number;
  ancestor: boolean;
  label: string | null;
  chain: number[];
  manual: boolean;
  descendants: number;
  folded: boolean;
  started: number;
  first: number | null;
  last: number | null;
  peak: number | null;
  read: number | null;
  write: number | null;
  state: string;
};
const orders = {
  contribution: "CPU contribution",
  average: "Average CPU",
  private: "Peak private memory",
  working: "Peak working set",
  read: "Read",
  write: "Write",
};
type View = {
  instant: boolean;
  sort: keyof typeof orders;
  diagnostics: Diagnostics;
  groups: {
    root: string | null;
    pid: number | null;
    label: string | null;
    members: number;
    peak: number | null;
    changed: boolean;
    contribution: number | null;
    coverage: number;
    partial: boolean;
  }[];
  timeline: number[];
  tree: boolean;
  hits: number;
  points: Sample[];
  rows: Row[];
  count: number;
  from: number;
  to: number;
  duration: number;
  average: number | null;
  coverage: number | null;
  gaps: number;
  revision: string;
};
type Status = {
  configuredKey: number;
  health?: {
    automatic: {
      enabled: boolean;
      saved: number;
      pending: number;
      suppressed: number;
      last: string;
      active: string;
    };
    version: string;
    seconds: number;
    buffer: number;
    queueBytes: number;
    private: number | null;
    evicted: number;
    gaps: number;
    jumps: number;
    unidentified: number;
    incomplete: number;
    stale: boolean;
    missingRam: boolean;
    missingCpu: boolean;
    shortened: boolean;
    watch?: {
      enabled: boolean;
      degraded: boolean;
      saved: number;
      suppressed: number;
      pending: boolean;
      last: string;
      lastCode: string;
      statuses?: Record<string, WatchRuleStatus>;
    };
  };
  startup?: boolean | null;
  welcome?: boolean;
  openWatch?: boolean;
  session?: string;
  paused: boolean;
  frames: number;
  duration: number;
  key: number;
  failed: boolean;
  queued: number;
  completed: number;
  failure?: string;
  language?: Lang;
};
import { Editor } from "./Editor";
type Item = {
  auto?: {
    reasons: string;
    gap: boolean;
    kept: boolean;
    kind?: string;
    watch?: WatchEvent[];
  };
  note: string;
  id: string;
  title: string;
  time: string;
  from: number;
  to: number;
  bytes: number;
  gaps: number;
};
const demoItem: Item = {
  id: "demo",
  title: "Demo",
  time: "Synthetic data",
  from: 0,
  to: 60,
  bytes: 0,
  gaps: 0,
  note: "",
};
import { Compare } from "./ComparisonPanel";
import { Track } from "./compare";
import { ReportPanel, Report } from "./ReportPanel";
import { IncidentCard, type CardOptions } from "./IncidentCard";
import { formatDuration, type CardProjection } from "./incidentCardLayout";
import { WhatChangedPanel } from "./WhatChangedPanel";
import type { WhatChangedObservation, WhatChangedResult } from "./whatChanged";
import { WatchPanel } from "./WatchPanel";
import {
  emptyDraft,
  type RuleDraft,
  type WatchData,
  type WatchEvent,
  type WatchRuleStatus,
} from "./watchUi";
type Reply = {
  report?: Report;
  cancelled?: boolean;
  written?: boolean;
  pair?: Track[];
  card?: CardProjection;
  whatChanged?: WhatChangedResult;
  watch?: WatchData;
  watchEvents?: WatchEvent[];
  series?: Series;
  used?: number;
  page?: number;
  error?: string;
  code?: string;
  status: Status;
  view?: View;
  items?: Item[];
  count?: number;
  accepted?: string;
};
type Op = Record<string, unknown>;
declare global {
  interface Window {
    __TAURI__: {
      core: {
        invoke(cmd: "request", args: { payload: Op }): Promise<Reply>;
        invoke(
          cmd: "save_png",
          bytes: Uint8Array,
        ): Promise<{
          saved?: boolean;
          cancelled?: boolean;
          code?: string;
          error?: string;
        }>;
        invoke(cmd: "appearance", args: { mode: string }): Promise<void>;
      };
    };
  }
}
const num = (n: number | null, d = 1, lang: Lang = "en") =>
  formatNumber(lang, n, d);
const mem = (n: number | null, lang: Lang = "en") => memory(lang, n);
import { startTime } from "./window";
const clock = (s: Sample, lang: Lang = "en") =>
  s.offset == null
    ? new Date(s.time * 1000).toLocaleTimeString(localeOf(lang))
    : new Date((s.time + 60 * s.offset) * 1000).toISOString().slice(11, 19);
function syncWindowTheme() {
  if ("__TAURI_INTERNALS__" in window) {
    void window.__TAURI__.core.invoke("appearance", {
      mode: document.documentElement.dataset.appearance ?? "light",
    }).catch(() => undefined);
  }
}
syncWindowTheme();
document.addEventListener("appearancechange", syncWindowTheme);

const charts = [
  { label: "System CPU", key: "cpu", icon: Cpu, color: "var(--chart)", unit: "%" },
  {
    label: "Available memory",
    key: "free",
    icon: MemoryStick,
    color: "var(--muted)",
    unit: "",
  },
  {
    label: "Committed memory",
    key: "commit",
    icon: Layers3,
    color: "var(--mid)",
    unit: "%",
  },
  {
    label: "I/O",
    key: "io",
    icon: ArrowLeftRight,
    color: "var(--series)",
    unit: " MiB/s",
  },
] as const;
function Readings({
  view,
  choose,
  lang = "en",
}: {
  view: View;
  choose: (a: number, b: number) => void;
  lang?: Lang;
}) {
  const t = (text: string, vars?: Record<string, string | number>) =>
    translate(lang, text, vars);
  const [opened, setOpen] = useState(false);
  const selected = view.points.filter(
    (p) => p.seq >= view.from && p.seq <= view.to,
  );
  const format = (value: number | null, i: number) =>
    value == null
      ? "—"
      : i === 1
        ? mem(value, lang)
        : num(value, 1, lang) + charts[i].unit;
  return (
    <details
      className="runs readings"
      onToggle={(e) => setOpen(e.currentTarget.open)}
    >
      <summary>{t("Sample table · {n}", { n: selected.length })}</summary>
      {opened && (
        <>
          <table>
            <caption>{t("Minimum and maximum in the selection")}</caption>
            <thead>
              <tr>
                <th>{t("Metric")}</th>
                <th>{t("Min.")}</th>
                <th>{t("Max.")}</th>
                <th>{t("Samples")}</th>
              </tr>
            </thead>
            <tbody>
              {charts.map(({ key, label }, i) => {
                const available = selected.flatMap((p, j) =>
                  j === 0 && (key === "cpu" || key === "io")
                    ? []
                    : (p[key] ?? []),
                );
                const total =
                  selected.length - Number(key === "cpu" || key === "io");
                return (
                  <tr key={key}>
                    <th>{t(label)}</th>
                    <td>
                      {available.length
                        ? format(Math.min(...available), i)
                        : "—"}
                    </td>
                    <td>
                      {available.length
                        ? format(Math.max(...available), i)
                        : "—"}
                    </td>
                    <td>
                      {available.length} of {total}
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
          <table>
            <caption>
              {t("Values over time · rates refer to the previous pair of samples")}
            </caption>
            <thead>
              <tr>
                <th>{t("Time")}</th>
                {charts.map((c) => (
                  <th key={c.key}>{t(c.label)}</th>
                ))}
              </tr>
            </thead>
            <tbody>
              {selected.map((p, j) => (
                <tr key={p.seq}>
                  <th>
                    <button
                      onClick={() =>
                        choose(j && !p.gap ? selected[j - 1].seq : p.seq, p.seq)
                      }
                    >
                      {clock(p, lang)}
                    </button>
                    {p.gap && j > 0 ? " " + t("Gap") : ""}
                  </th>
                  {charts.map(({ key }, i) => (
                    <td key={key}>
                      {j === 0 && (key === "cpu" || key === "io")
                        ? "—"
                        : format(p[key], i)}
                      {j > 0 && key === "io" && p.partial ? " *" : ""}
                    </td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </>
      )}
    </details>
  );
}
function Timeline({
  view,
  choose,
  hold,
  scale,
  lang = "en",
  markers,
}: {
  view: View;
  choose: (a: number, b: number) => void;
  hold: () => void;
  scale: (factor: number, pivot: number) => void;
  lang?: Lang;
  markers?: WatchEvent[];
}) {
  const t = (text: string, vars?: Record<string, string | number>) =>
    translate(lang, text, vars);
  const unitName = (u: string) => (u ? " " + unit(lang, u.trim()) : "");
  const scrub = useRef<HTMLDivElement>(null);
  const keyboardAnchor = useRef<number | undefined>(undefined);
  useEffect(() => {
    const el = scrub.current!;
    const wheel = (e: WheelEvent) => {
      if (!e.ctrlKey) return;
      e.preventDefault();
      const rect = el.getBoundingClientRect();
      scale(e.deltaY > 0 ? 2 : 0.5, (e.clientX - rect.left) / rect.width);
    };
    el.addEventListener("wheel", wheel, { passive: false });
    return () => el.removeEventListener("wheel", wheel);
  }, [scale]);
  const p = view.points,
    n = p.length - 1;
  const [cursor, setCursor] = useState<number>(),
    [anchor, setAnchor] = useState<number>();
  const index = (seq: number) => p.findIndex((v) => v.seq === seq);
  const at = (i: number) =>
    n ? (100 * (p[i].seq - p[0].seq)) / (p[n].seq - p[0].seq) : 100;
  const hover = cursor != null ? Math.min(n, cursor) : index(view.to);
  const sample = p[hover];
  const lo = anchor == null ? index(view.from) : Math.min(anchor, hover, n);
  const hi =
    anchor == null ? index(view.to) : Math.min(n, Math.max(anchor, hover));
  const calc = (e: React.PointerEvent<HTMLDivElement>) => {
    const box = e.currentTarget.getBoundingClientRect();
    const pos = (100 * (e.clientX - box.left)) / box.width;
    return p.reduce(
      (best, _, i) =>
        Math.abs(at(i) - pos) < Math.abs(at(best) - pos) ? i : best,
      0,
    );
  };
  const ticks = Array.from(
    new Set(Array.from({ length: 6 }, (_, i) => Math.round((n * i) / 5))),
  );
  return (
    <div className="timeline">
      <div className="axis">
        {ticks.map((i) => (
          <span
            key={i}
            style={{
              left: at(i) + "%",
              transform: "translateX(-" + at(i) + "%)",
            }}
          >
            {clock(p[i], lang)}
          </span>
        ))}
      </div>
      {charts.map(({ key, label, icon: Icon, color, unit }) => {
        const val = sample[key],
          max =
            key === "io"
              ? Math.max(1, ...p.map((x) => x.io || 0))
              : key === "free"
                ? Math.max(1, ...p.map((x) => x.total || 0))
                : 100;
        const paths: string[][] = [];
        p.forEach((v, i) => {
          const y = v[key];
          if (y == null) return;
          if (!i || v.gap || p[i - 1][key] == null) paths.push([]);
          paths.at(-1)!.push(at(i) * 10 + "," + (48 - (45 * y) / max));
        });
        return (
          <div
            key={key}
            className="track"
          >
            <span>
              <Icon size={16} />
              {label}
            </span>
            <svg
              viewBox="0 0 1000 52"
              preserveAspectRatio="none"
              aria-label={label}
            >
              <defs>
                <linearGradient id={key} x2="0" y2="1">
                  <stop stopColor={color} stopOpacity=".16" />
                  <stop offset="1" stopColor={color} stopOpacity=".02" />
                </linearGradient>
              </defs>
              {paths.map((points, i) => (
                <g key={i}>
                  {key === "cpu" && (
                    <polygon
                      fill={"url(#" + key + ")"}
                      points={
                        points[0].split(",")[0] +
                        ",51 " +
                        points.join(" ") +
                        " " +
                        points.at(-1)!.split(",")[0] +
                        ",51"
                      }
                    />
                  )}
                  <polyline
                    points={points.join(" ")}
                    stroke={color}
                    strokeWidth="1.7"
                    fill="none"
                    vectorEffect="non-scaling-stroke"
                    strokeLinejoin="round"
                  />
                </g>
              ))}
            </svg>
            <b>
              {key === "free"
                ? mem(val, lang)
                : num(val, 1, lang) + unitName(unit)}
              {key === "io" && sample.partial ? " *" : ""}
            </b>
          </div>
        );
      })}
      <div
        className="scrub"
        ref={scrub}
        tabIndex={0}
        role="slider"
        aria-label={t(
          "Sample on the chart. Arrows move the cursor, Shift extends the selection, Enter selects the interval",
        )}
        aria-valuemin={0}
        aria-valuemax={n}
        aria-valuenow={hover}
        aria-valuetext={clock(sample, lang)}
        onKeyDown={(e) => {
          if (e.key === "Escape") keyboardAnchor.current = undefined;
          if (
            !["ArrowRight", "ArrowLeft", "Home", "End", "Enter"].includes(e.key)
          )
            return;
          e.preventDefault();
          hold();
          const next =
            e.key === "Home"
              ? 0
              : e.key === "End"
                ? n
                : Math.max(
                    0,
                    Math.min(
                      n,
                      hover +
                        (e.key === "ArrowRight"
                          ? 1
                          : e.key === "ArrowLeft"
                            ? -1
                            : 0),
                    ),
                  );
          setCursor(next);
          if (e.shiftKey) {
            const start = Math.min(n, keyboardAnchor.current ?? hover);
            keyboardAnchor.current = start;
            choose(p[Math.min(start, next)].seq, p[Math.max(start, next)].seq);
          } else {
            keyboardAnchor.current = undefined;
            if (e.key === "Enter")
              choose(p[Math.max(0, next - 1)].seq, p[next].seq);
          }
        }}
        onBlur={() => {
          keyboardAnchor.current = undefined;
          setCursor(undefined);
        }}
        onPointerDown={(e) => {
          if (e.button !== 0) return;
          keyboardAnchor.current = undefined;
          hold();
          e.currentTarget.setPointerCapture(e.pointerId);
          setAnchor(calc(e));
          setCursor(calc(e));
        }}
        onPointerMove={(e) => setCursor(calc(e))}
        onPointerLeave={() => setCursor(undefined)}
        onPointerCancel={() => setAnchor(undefined)}
        onPointerUp={(e) => {
          if (anchor == null) return;
          const end = calc(e);
          setAnchor(undefined);
          if (end !== anchor)
            choose(p[Math.min(end, anchor)].seq, p[Math.max(end, anchor)].seq);
          else choose(p[Math.max(0, end - 1)].seq, p[end].seq);
        }}
      >
        {ticks.map((i) => (
          <i key={i} style={{ left: at(i) + "%" }} />
        ))}
        {p.map((s, i) =>
          s.gap && i > 0 ? (
            <div
              key={i}
              className="gap"
              style={{ left: at(i - 1) + "%", width: at(i) - at(i - 1) + "%" }}
            />
          ) : null,
        )}
        {(lo > 0 || hi < n) && (
          <div
            className="selection"
            style={{ left: at(lo) + "%", width: at(hi) - at(lo) + "%" }}
          />
        )}
        {cursor != null && (
          <div className="cursor" style={{ left: at(hover) + "%" }}>
            <em>{clock(sample, lang)}</em>
          </div>
        )}
        {(markers ?? []).map((marker, i) => {
          if (!p.length) return null;
          const first = p[0].elapsed;
          const last = p[n].elapsed;
          const sec = marker.detectionOffsetMs / 1000;
          if (last <= first || sec < first - 0.001 || sec > last + 0.001)
            return null;
          const left = Math.min(100, Math.max(0, (100 * (sec - first)) / (last - first)));
          return (
            <div
              key={"watch-" + i}
              className="watchMarker"
              style={{ left: left + "%" }}
              title={t("Watch · {time}", {
                time: formatDuration(marker.detectionOffsetMs, lang),
              })}
            >
              <span>
                {t("Watch")} · {formatDuration(marker.detectionOffsetMs, lang)}
              </span>
            </div>
          );
        })}
      </div>
    </div>
  );
}
function App() {
  const [editor, setEditor] = useState<Item>(),
    [writing, setWriting] = useState(false),
    [used, setUsed] = useState(0),
    [librarySearch, setLibrarySearch] = useState("");
  const [report, setReport] = useState<Report>();
  const [written, setWritten] = useState(false);
  const showingReport = useRef(false);
  const [cardOpen, setCardOpen] = useState(false);
  const [card, setCard] = useState<CardProjection>();
  const [cardLoading, setCardLoading] = useState(false);
  const [cardError, setCardError] = useState("");
  const cardId = useRef(0);
  const showingCard = useRef(false);
  const [whatChangedOpen, setWhatChangedOpen] = useState(false);
  const [whatChanged, setWhatChangedResult] = useState<WhatChangedResult>();
  const [whatChangedLoading, setWhatChangedLoading] = useState(false);
  const [whatChangedError, setWhatChangedError] = useState("");
  const [evidenceKey, setEvidenceKey] = useState<string>();
  const [watchData, setWatchData] = useState<WatchData>();
  const [watchLoading, setWatchLoading] = useState(false);
  const [watchError, setWatchError] = useState("");
  const [watchEvents, setWatchEvents] = useState<WatchEvent[]>([]);
  const [watchSelected, setWatchSelected] = useState<{
    snapshotId: string;
    ordinal: number;
  }>();
  const [watchJumpRange, setWatchJumpRange] = useState<string>();
  const [watchPrefill, setWatchPrefill] = useState<{
    id: number;
    draft: RuleDraft;
  }>();
  const [watchObserved, setWatchObserved] = useState<
    { key: string; label: string }[]
  >([]);
  const whatChangedId = useRef(0);
  const whatChangedOpenRef = useRef(false);
  const whatSaved = useRef<
    | {
        from: number;
        to: number;
        window: Bounds;
        filter: string;
        page: number;
        scrollY: number;
      }
    | undefined
  >(undefined);
  const [picked, setPicked] = useState<Item[]>([]);
  const [pair, setPair] = useState<Track[]>();
  const [comparing, setComparing] = useState(false);
  const compareId = useRef(0);
  function compare(keys: string[] = []) {
    setComparing(true);
    void request("compare", {
      ids: picked.map((p) => p.id),
      keys,
      token: ++compareId.current,
    });
  }
  const libraryPage = useRef(0),
    libraryQuery = useRef("");
  const largest = useRef(false);
  const [tab, setTab] = useState(0),
    [s, setStatus] = useState<Status>(),
    [v, setView] = useState<View>(),
    [item, setItem] = useState<Item>(),
    [items, setItems] = useState<Item[]>([]),
    [detail, setDetail] = useState<Row>(),
    [filter, setFilter] = useState(""),
    [page, setPage] = useState(0),
    [count, setCount] = useState(0),
    [frozen, setFrozen] = useState(false),
    [error, setError] = useState(""),
    [disconnected, setDisconnected] = useState(false),
    [notice, setNotice] = useState("");
  const offlineCode = useRef("");
  const lang: Lang = s?.language === "ru" ? "ru" : "en";
  const t = (text: string, vars?: Record<string, string | number>) =>
    translate(lang, text, vars);
  const num = (n: number | null, d = 1) => formatNumber(lang, n, d);
  const mem = (n: number | null) => memory(lang, n);
  const clock = (sample: Sample) => {
    if (sample.offset == null)
      return new Date(sample.time * 1000).toLocaleTimeString(localeOf(lang));
    return new Date((sample.time + 60 * sample.offset) * 1000)
      .toISOString()
      .slice(11, 19);
  };
  const [selecting, setSelecting] = useState(false);
  const [series, setSeries] = useState<Series>();
  const detailRequest = useRef(0);
  const [draft, setDraft] = useState(""),
    [editing, setEditing] = useState(false),
    [savingLabel, setSavingLabel] = useState(false);
  function label(value: string | null) {
    if (!detail || savingLabel) return;
    setSavingLabel(true);
    void request("label", { ...fixed, key: detail.key, value });
  }
  const selection = useRef(0);
  const seconds = useRef(60);
  const sort = useRef("contribution");
  const instant = useRef(false);
  const libraryVersion = useRef(0);
  const lastReply = useRef("");
  const [delayed, setDelayed] = useState(false);
  const drawer = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const panel = drawer.current;
    if (!detail || !panel) return;
    const origin = document.activeElement;
    panel.showModal();
    panel.querySelector("button")?.focus();
    return () => {
      panel.close();
      if (origin instanceof HTMLElement && origin.isConnected) origin.focus();
    };
  }, [detail]);
  const tree = useRef(false),
    collapsed = useRef(new Set<string>());
  const busy = useRef(false),
    queued = useRef<Array<{ tag: string; run: () => void }>>([]),
    pinned = useRef(false),
    query = useRef(""),
    active = useRef(0);
  const hold = () => {
    pinned.current = true;
    setFrozen(true);
  };
  function enqueue(tag: string, run: () => void) {
    const last = queued.current.at(-1);
    if (last?.tag === tag) {
      last.run = run;
      return;
    }
    queued.current.push({ tag, run });
  }
  async function request(op: string, fields: Op = {}, opened?: Item) {
    if (busy.current) {
      if (
        [
          "annotate",
          "delete",
          "list",
          "consent",
          "resetPrompt",
          "automatic",
          "keep",
        ].includes(op) ||
        op.startsWith("report") ||
        op === "compare" ||
        op === "series" ||
        op === "cardProject" ||
        op === "whatChanged" ||
        op === "label" ||
        op === "inspect" ||
        op === "pause" ||
        op === "save" ||
        op === "retry" ||
        op === "duration" ||
        op === "startup" ||
        op === "shortcut"
      )
        enqueue(
          op === "keep" ? "keep:" + fields.source : op,
          () => void request(op, fields),
        );
      return false;
    }
    busy.current = true;
    const watchdog =
      op === "reportOpen" || op === "reportSave"
        ? undefined
        : setTimeout(() => setDelayed(true), 4500);
    try {
      const r = await window.__TAURI__.core.invoke("request", {
        payload: {
          op,
          largest: largest.current,
          instant: instant.current,
          sort:
            instant.current && sort.current === "contribution"
              ? "average"
              : sort.current,
          ...fields,
          ...(tree.current && ["open", "live", "inspect"].includes(op)
            ? { collapsed: op === "open" ? [] : [...collapsed.current] }
            : {}),
          ...(op === "live" ? { seconds: seconds.current } : {}),
        },
      });
      if (r.cancelled) return false;
      if (r.report) {
        if (!showingReport.current || op === "reportOpen") setWritten(false);
        showingReport.current = true;
        setReport(r.report);
      }
      if (r.written) setWritten(true);
      if (op === "reportClose" && !r.error) {
        showingReport.current = false;
        setReport(undefined);
        setWritten(false);
      }
      const bridgeError = errorFromReply(r);
      if (bridgeError) throw bridgeError;
      if (op === "consent") return true;
      const reconnected = isConnectionCode(offlineCode.current);
      if (reconnected) {
        offlineCode.current = "";
        setDisconnected(false);
      }
      setStatus(r.status);
      lastReply.current = new Date().toLocaleTimeString(localeOf(lang));
      if (r.pair && fields.token === compareId.current) setPair(r.pair);
      if (fields.token === cardId.current) {
        if (r.card) setCard(r.card);
        setCardLoading(false);
      }
      if (r.whatChanged && fields.token === whatChangedId.current) {
        setWhatChangedResult(r.whatChanged);
        setWhatChangedLoading(false);
      }
      if (r.watch) {
        setWatchData(r.watch);
        setWatchError("");
      }
      if (r.watchEvents) {
        setWatchEvents(r.watchEvents);
        if (op === "open") {
          const snapshotId =
            typeof fields.watchSnapshotId === "string"
              ? fields.watchSnapshotId
              : undefined;
          const ordinal =
            typeof fields.watchOrdinal === "number"
              ? fields.watchOrdinal
              : undefined;
          setWatchSelected(
            snapshotId != null && ordinal != null
              ? { snapshotId, ordinal }
              : undefined,
          );
          setWatchJumpRange(undefined);
        }
      }
      if (r.status?.openWatch) navigate(2);
      if (r.status?.health?.watch?.statuses) {
        const statuses = r.status.health.watch.statuses;
        const liveEnabled = r.status.health.watch.enabled;
        setWatchData((previous) =>
          previous
            ? {
                ...previous,
                config: { ...previous.config, enabled: liveEnabled },
                rules: previous.rules.map((rule) => ({
                  ...rule,
                  status: statuses[rule.id] ?? rule.status,
                })),
              }
            : previous,
        );
      }
      if (r.series && fields.token === detailRequest.current)
        setSeries(r.series);
      if (
        op === "status" &&
        active.current === 1 &&
        queued.current.length === 0 &&
        libraryVersion.current !== r.status.completed
      ) {
        void request("list", {
          search: libraryQuery.current,
          page: libraryPage.current,
        });
      }
      if (r.status.welcome) pinned.current = true;
      if (op !== "status" || reconnected) setError("");
      if (op === "live" && pinned.current) return false;
      if (op === "inspect" && fields.selection !== selection.current)
        return false;
      if (op === "open" && opened) {
        hold();
        setTab(0);
        active.current = 0;
        collapsed.current.clear();
        setItem(opened);
        setFilter("");
        query.current = "";
        setDetail(undefined);
      }
      if (["live", "inspect", "open"].includes(op)) {
        setView(r.view);
        setPage(Number(fields.page || 0));
      }
      if (op === "label") {
        setDetail(undefined);
        fetchRows(filter);
      }
      if (r.items) {
        libraryVersion.current = r.status.completed;
        if (op === "annotate" || op === "delete") {
          setEditor(undefined);
          setPair(undefined);
          setPicked([]);
          compareId.current++;
        }
        if (fields.search !== libraryQuery.current) return false;
        libraryPage.current = r.page ?? 0;
        setUsed(r.used ?? 0);
        setItems(r.items);
        setCount(r.count || 0);
        setPage(libraryPage.current);
      }
      if (r.accepted) {
        setNotice("Snapshot queued");
        setTimeout(() => setNotice(""), 3200);
      }
      return true;
    } catch (e) {
      const code = e instanceof BridgeError ? e.code : "";
      const text = e instanceof Error ? e.message : String(e);
      if (isConnectionCode(code)) {
        offlineCode.current = code;
        setDisconnected(true);
        setError(
          translate(lang, text) +
            (lastReply.current
              ? " " + t("Last reply at {time}.", { time: lastReply.current })
              : "") +
            " " +
            t("Unsaved history may be lost."),
        );
      } else {
        setError(translate(lang, text));
      }
      if (fields.token === cardId.current) {
        setCardError(text);
        setCardLoading(false);
      }
      if (fields.token === whatChangedId.current) {
        setWhatChangedError(text);
        setWhatChangedLoading(false);
      }
      if (op.startsWith("watch")) {
        setWatchError(text);
      }
      return false;
    } finally {
      if (op.startsWith("watch")) setWatchLoading(false);
      if (op === "inspect" && fields.selection === selection.current)
        setSelecting(false);
      if (op === "label") setSavingLabel(false);
      if (op === "delete" || op === "annotate") setWriting(false);
      if (op === "compare") setComparing(false);
      clearTimeout(watchdog);
      setDelayed(false);
      busy.current = false;
      queued.current.shift()?.run();
    }
  }
  function navigate(next: number) {
    if (busy.current) {
      enqueue("navigate", () => navigate(next));
      return;
    }
    selection.current++;
    setSelecting(false);
    collapsed.current.clear();
    cardId.current++;
    showingCard.current = false;
    setCardOpen(false);
    setCard(undefined);
    setCardLoading(false);
    setCardError("");
    whatChangedId.current++;
    whatChangedOpenRef.current = false;
    whatSaved.current = undefined;
    setWhatChangedOpen(false);
    setWhatChangedResult(undefined);
    setWhatChangedLoading(false);
    setWhatChangedError("");
    setEvidenceKey(undefined);
    compareId.current++;
    setPair(undefined);
    active.current = next;
    setTab(next);
    setDetail(undefined);
    setItem(undefined);
    setView(undefined);
    setFilter("");
    query.current = "";
    setPage(0);
    setFrozen(false);
    pinned.current = false;
    setWatchEvents([]);
    setWatchSelected(undefined);
    setWatchJumpRange(undefined);
    if (next === 1)
      void request("list", {
        search: libraryQuery.current,
        page: libraryPage.current,
      });
    else if (next === 2) {
      setWatchLoading(true);
      setWatchError("");
      void request("watchList", {});
    } else void request(next === 0 ? "live" : "status");
  }
  useEffect(() => {
    if (v && !item) {
      setWatchObserved(
        v.rows
          .filter((r) => r.state === "visible")
          .slice(0, 200)
          .map((r) => ({
            key: r.key,
            label: r.name + " · PID " + r.pid,
          })),
      );
    }
  }, [v, item]);
  useEffect(() => {
    navigate(0);
    const timer = setInterval(() => {
      if (showingReport.current || showingCard.current || document.hidden || busy.current) return;
      if (active.current === 0 && !pinned.current)
        void request("live", { search: query.current });
      else void request("status");
    }, 1200);
    return () => clearInterval(timer);
  }, []);
  const fixed = {
    source: item?.id || "",
    revision: v?.revision,
    from: v?.from,
    to: v?.to,
    window: v ? [v.points[0].seq, v.points.at(-1)!.seq] : undefined,
  };
  const left = v?.points[0].seq ?? 0,
    right = v?.points.at(-1)?.seq ?? 0;
  const oldest = v?.timeline[0] ?? 0,
    newest = v?.timeline.at(-1) ?? 0;
  const span = right - left;
  function move(window: Bounds) {
    if (!v) return;
    if (whatChangedOpenRef.current) closeWhatChanged(false);
    hold();
    setSelecting(true);
    void request("inspect", {
      ...fixed,
      window,
      from: window[0],
      to: window[1],
      page: 0,
      search: filter,
      selection: ++selection.current,
    });
  }
  function scale(factor: number, pivot = 0.5) {
    if (!v || oldest === newest || (span <= 2 && factor < 1)) return;
    move(zoom(v.timeline, [left, right], factor, pivot));
  }
  function preset(sec: number) {
    if (!v) return;
    if (!item && !frozen) {
      seconds.current = sec;
      navigate(0);
    } else move(fit(v.timeline, right - sec, sec));
  }
  function fetchRows(search: string, page = 0, from = v?.from, to = v?.to) {
    if (!v) return;
    if (whatChangedOpenRef.current) closeWhatChanged(false);
    setSelecting(true);
    selection.current++;
    void request("inspect", {
      ...fixed,
      search,
      page,
      from,
      to,
      selection: selection.current,
    });
  }
  function toggleBranch(row: Row) {
    const ids = collapsed.current;
    if (row.folded) ids.delete(row.key);
    else if (ids.size >= 1024) {
      setError("Expand one of the branches before collapsing the next");
      return;
    } else ids.add(row.key);
    hold();
    fetchRows(filter, page);
  }
  function find(text: string) {
    setFilter(text);
    query.current = text;
    if (v) {
      hold();
      fetchRows(text);
    }
  }
  async function watchOperation(op: string, fields: Op = {}) {
    while (busy.current) await new Promise((resolve) => setTimeout(resolve, 50));
    setWatchLoading(true);
    setWatchError("");
    return await request(op, fields);
  }
  function jumpWatchEvent(ev: WatchEvent) {
    if (!v || ev.jumpFrom == null || ev.jumpTo == null) return;
    hold();
    setSelecting(true);
    setWatchJumpRange(
      formatDuration(ev.jumpStartMs ?? 0, lang) +
        "–" +
        formatDuration(ev.jumpEndMs ?? 0, lang),
    );
    void request("inspect", {
      ...fixed,
      window: [v.timeline[0], v.timeline.at(-1)!],
      from: ev.jumpFrom,
      to: ev.jumpTo,
      page: 0,
      search: filter,
      selection: ++selection.current,
    });
  }
  function openWatchSnapshot(ev: WatchEvent) {
    if (!ev.snapshotId) return;
    const stub: Item = {
      id: ev.snapshotId,
      title: ev.title || ev.ruleTitle || "Watch",
      time: ev.time || "",
      from: 0,
      to: 0,
      bytes: 0,
      gaps: 0,
      note: "",
      auto: {
        reasons: "",
        gap: false,
        kept: false,
        kind: "watch",
        watch: [ev],
      },
    };
    void open(stub);
  }
  function watchFromRow(row: Row) {
    const base = emptyDraft(s?.session || "");
    const titleChar = [...row.name].slice(0, 64).join("").trim() || "Watch rule";
    const draft: RuleDraft = !item
      ? {
          ...base,
          title: titleChar,
          targetKind: "instance",
          targetName: row.key,
          targetSession: s?.session || "",
          scope: "instance",
          condition: "cpu",
          threshold: 85,
          durationS: 10,
        }
      : {
          ...base,
          title: titleChar,
          targetKind: "basename",
          targetName: row.name,
          scope: "instance",
          condition: "cpu",
          threshold: 85,
          durationS: 10,
        };
    setWatchPrefill({ id: Date.now(), draft });
    setDetail(undefined);
    navigate(2);
  }
  async function open(x: Item) {
    if (busy.current) {
      enqueue("navigate", () => void open(x));
      return;
    }
    const firstWatch = x.auto?.watch?.[0];
    const target =
      x.auto?.kind === "watch" && firstWatch
        ? { snapshotId: x.id, ordinal: firstWatch.ordinal ?? 0 }
        : undefined;
    await request(
      "open",
      {
        source: x.id,
        ...(target
          ? {
              watchSnapshotId: target.snapshotId,
              watchOrdinal: target.ordinal,
            }
          : {}),
      },
      x,
    );
  }
  const demo = item?.id === "demo";
  const activeWatch =
    watchEvents.find(
      (e) =>
        watchSelected &&
        e.snapshotId === watchSelected.snapshotId &&
        e.ordinal === watchSelected.ordinal,
    ) ?? watchEvents[0];
  const warning = delayed
    ? t("Recorder is not responding. Data may be stale. Wait for a reply or reopen the window from the tray.") +
      (lastReply.current ? " " + t("Last reply at {time}.", { time: lastReply.current }) : "")
    : error;
  const offline = delayed || disconnected;
  const live = !frozen && !s?.paused && !s?.health?.stale && !offline;
  const peak = v?.points
    .slice(1)
    .reduce<Sample | undefined>(
      (best, p) =>
        p.cpu != null && (best?.cpu == null || p.cpu > best.cpu) ? p : best,
      undefined,
    );
  const atPeak = () => {
    if (!v || !peak) return;
    const i = v.points.indexOf(peak);
    hold();
    fetchRows(filter, 0, v.points[Math.max(0, i - 1)].seq, peak.seq);
  };
  const full = () => {
    if (!v) return;
    fetchRows(filter, 0, v.points[0].seq, v.points.at(-1)!.seq);
  };
  const cardSelectionAvailable =
    !!v &&
    v.from !== v.to &&
    (v.from !== v.timeline[0] || v.to !== v.timeline.at(-1));
  function closeCard() {
    cardId.current++;
    showingCard.current = false;
    setCardOpen(false);
    setCard(undefined);
    setCardLoading(false);
    setCardError("");
  }
  function requestCard(options: CardOptions) {
    if (!v || !item) return;
    const token = ++cardId.current;
    const fields: Op = {
      source: item.id,
      revision: v.revision,
      token,
      names: options.names,
    };
    if (options.range === "selection") {
      fields.from = v.from;
      fields.to = v.to;
    } else {
      fields.from = null;
      fields.to = null;
      if (cardSelectionAvailable) fields.selection = [v.from, v.to];
    }
    setCardLoading(true);
    setCardError("");
    setCard(undefined);
    void request("cardProject", fields);
  }
  function openCard() {
    if (!v || !item || selecting) return;
    closeCard();
    showingCard.current = true;
    setCardOpen(true);
  }
  async function saveCardPng(bytes: Uint8Array) {
    try {
      return (await window.__TAURI__.core.invoke("save_png", bytes)) ?? {};
    } catch (e) {
      return {
        code: "PNG_INVALID",
        error: e instanceof Error ? e.message : String(e),
      };
    }
  }
  function fetchWhatChanged(from: number, to: number) {
    if (!v) return;
    const token = ++whatChangedId.current;
    const source = item?.id || "";
    setWhatChangedLoading(true);
    setWhatChangedError("");
    setWhatChangedResult(undefined);
    void request("whatChanged", {
      source,
      revision: v.revision,
      from,
      to,
      token,
    });
  }
  function openWhatChanged() {
    if (!v) return;
    hold();
    whatSaved.current = {
      from: v.from,
      to: v.to,
      window: [v.points[0].seq, v.points.at(-1)!.seq],
      filter,
      page,
      scrollY: window.scrollY,
    };
    whatChangedOpenRef.current = true;
    setWhatChangedOpen(true);
    setEvidenceKey(undefined);
    fetchWhatChanged(v.from, v.to);
  }
  function closeWhatChanged(restore: boolean) {
    whatChangedId.current++;
    whatChangedOpenRef.current = false;
    setWhatChangedOpen(false);
    setWhatChangedLoading(false);
    setWhatChangedError("");
    setWhatChangedResult(undefined);
    setEvidenceKey(undefined);
    const saved = whatSaved.current;
    whatSaved.current = undefined;
    if (restore && saved && v) {
      setFilter(saved.filter);
      query.current = saved.filter;
      void request("inspect", {
        source: item?.id || "",
        revision: v.revision,
        window: saved.window,
        from: saved.from,
        to: saved.to,
        page: saved.page,
        search: saved.filter,
        selection: ++selection.current,
      }).then(() => {
        requestAnimationFrame(() => window.scrollTo(0, saved.scrollY));
      });
    }
  }
  function inspectWhatObservation(obs: WhatChangedObservation) {
    if (!v) return;
    const key = obs.key ?? obs.instances?.[0]?.key;
    if (!key) return;
    const pid = key.split("-")[0];
    const historical = obs.kind === "disappeared" || obs.kind === "onlyInA";
    const fromSeq = historical
      ? (whatChanged?.windows?.a?.fromSeq ?? v.from)
      : v.from;
    const toSeq = historical
      ? (whatChanged?.windows?.b?.toSeq ?? v.to)
      : v.to;
    setFilter(pid);
    query.current = pid;
    setEvidenceKey(key);
    void request("inspect", {
      source: item?.id || "",
      revision: v.revision,
      window: [fromSeq, toSeq],
      from: fromSeq,
      to: toSeq,
      page: 0,
      search: pid,
      selection: ++selection.current,
    });
  }
  useEffect(() => {
    if (!evidenceKey || !v) return;
    const row = document.querySelector<HTMLElement>(
      '[data-process-key="' + evidenceKey + '"]',
    );
    if (row) {
      row.scrollIntoView({ block: "center" });
      row.focus({ preventScroll: true });
    }
  }, [v, evidenceKey]);
  const saveButton = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    const close = (e: KeyboardEvent) => {
      if (
        showingReport.current ||
        showingCard.current ||
        editor ||
        (e.target instanceof HTMLElement &&
          e.target.closest("input,textarea,select,[contenteditable=true]"))
      )
        return;
      if (whatChangedOpenRef.current && e.key === "Escape") {
        e.preventDefault();
        closeWhatChanged(true);
        return;
      }
      if (e.key === "Escape" && !savingLabel) {
        if (detail) return;
        if (tab === 0 && v && (v.from !== left || v.to !== right)) full();
      }
      if (e.ctrlKey && e.code === "KeyS" && tab === 0) {
        e.preventDefault();
        if (!detail && !e.repeat) saveButton.current?.click();
      }
    };
    window.addEventListener("keydown", close);
    return () => window.removeEventListener("keydown", close);
  });
  if (report)
    return (
      <ReportPanel
        data={report}
        request={request}
        written={written}
        error={warning}
        lang={lang}
      />
    );
  if (!s && !warning) return <main className="empty">Opening Mnemis…</main>;
  if (s?.welcome && !demo)
    return (
      <main className="welcome">
        <section>
          <div className="welcomeBrand">
            <Activity /> Mnemis
          </div>
          <h1>{t("Which processes were running during the slowdown?")}</h1>
          <p>
            {t("Look at the last 20 minutes of computer activity. After a slowdown, press Ctrl + Alt + F8 once the computer responds again. Up to two minutes before the press are saved.")}
          </p>
          <details>
            <summary>{t("What stays on the computer")}</summary>
            <p>
              {t("Every second, Mnemis collects process names, PIDs, start times, parent relationships, CPU load, memory, and I/O counters. Live history is kept in memory for up to 20 minutes. It is cleared on exit.")}
            </p>
            <p>
              {t("Snapshots with titles, labels, and notes are stored locally in %LOCALAPPDATA%\\Mnemis until deleted. File contents and command arguments are not collected.")}
            </p>
          </details>
          <p>
            {t("Recording starts after consent and turns on at each manual launch, honoring the paused state. Autostart is off. Closing the window leaves the recorder in the tray.")}
          </p>
          <div className="welcomeActions">
            <button
              className="primary"
              onClick={() => request("consent", { record: true })}
            >
              <Play />
              {t("Start recording")}
            </button>
            <button onClick={() => open(demoItem)}>{t("Explore the demo")}</button>
            <button onClick={() => request("reportOpen")}>
              {t("View report…")}
            </button>
          </div>
          <small>
            {t("The demo runs without recording. To exit, close the window.")}
          </small>
          {warning && <p role="alert">{warning}</p>}
        </section>
      </main>
    );
  const status = offline
    ? t("No connection")
    : !s
      ? t("Connecting")
      : s.health?.stale
        ? t("No new samples")
        : s.paused
          ? t("Paused")
          : t("Recording");
  const shown = v
    ? v.points.filter((p) => p.seq >= v.from && p.seq <= v.to)
    : [];
  const peakCpu = shown.reduce((high, p) => Math.max(high, p.cpu ?? 0), 0);
  const busiest = v
    ? v.rows.reduce<Row | null>(
        (best, r) => (r.cpu != null && (best?.cpu ?? -1) < r.cpu ? r : best),
        null,
      )
    : null;
  return (
    <>
      <header>
        <div className="brand">
          <img className="logo" src="pulse-iris.svg" alt="" />
          Mnemis
        </div>
        {!s?.welcome && (
          <nav>
            {[
              ["History", Activity],
              ["Saved", Archive],
              ["Watchlist", Eye],
              ["Settings", Settings2],
            ].map(([label, Icon], i) => (
              <button
                key={i}
                className={tab === i ? "active" : ""}
                onClick={() => navigate(i)}
              >
                <Icon size={17} />
                {t(String(label))}
              </button>
            ))}
          </nav>
        )}
        <div className={"status " + (s?.paused || warning ? "quiet" : "")}>
          <i />
          {s?.welcome ? t("Demo · recording off") : status}
        </div>
        {!s?.welcome && (
          <button
            className="icon"
            title={s?.paused ? t("Resume recording") : t("Pause")}
            disabled={!s || offline}
            onClick={() => request("pause", { paused: !s?.paused })}
          >
            {s?.paused ? <Play /> : <Pause />}
          </button>
        )}
      </header>
      <main>
        {warning && (
          <div className="error" role="alert">
            {warning}
            <button disabled={delayed} onClick={() => navigate(tab)}>
              <RefreshCcw />
              {t("Refresh")}
            </button>
          </div>
        )}
        {s?.health && s.configuredKey !== s.key && (
          <div className="error">
            {t("The shortcut is unavailable. Save from the tray or choose another combination.")}<button onClick={() => navigate(3)}>{t("Settings")}</button>
          </div>
        )}
        {!item &&
          s?.health &&
          (s.health.stale ||
            s.health.missingCpu ||
            s.health.missingRam ||
            s.health.shortened) && (
            <div className="error">
              {s.health.stale && t("No new samples for more than 3 seconds. ")}
              {s.health.missingCpu && t("No CPU readings for three polls. ")}
              {s.health.missingRam && t("No memory readings for three polls. ")}
              {s.health.shortened &&
                t("The memory limit shortened the history to {n} s.", {
                  n: num(s.health.seconds, 0),
                })}
            </div>
          )}
        {s?.failed && (
          <div className="error">
            {t("The queue stopped ({n}). {failure}", {
              n: s.queued,
              failure: translate(lang, s.failure || ""),
            })}
            <button onClick={() => request("retry")}>{t("Retry recording")}</button>
          </div>
        )}
        {!!s?.queued && !s.failed && (
          <div role="status">
            {t("Saving · snapshots left in the queue {n}", { n: s.queued })}
          </div>
        )}
        {tab === 0 && (
          <>
            <div className="bar">
              <h1>
                {item?.title ||
                  (live
                    ? t("Live history")
                    : frozen
                      ? t("History view")
                      : s?.paused
                        ? t("Recording paused")
                        : t("Latest data"))}
              </h1>
              {item ? (
                <span>{item.time}</span>
              ) : (
                <span>
                  {v && frozen
                    ? clock(v.points.find((p) => p.seq === v.from)!) +
                      " – " +
                      clock(v.points.find((p) => p.seq === v.to)!)
                    : v
                      ? clock(v.points[0]) + " – " + clock(v.points.at(-1)!)
                      : t("Collecting data")}
                </span>
              )}
              <div className="spacer" />
              {item && !demo && v && (
                <>
                  <button
                    disabled={selecting || v.from === v.to}
                    onClick={() => request("reportExport", fixed)}
                  >
                    {t("Export selection")}
                  </button>
                  <button
                    disabled={selecting}
                    onClick={() =>
                      request("reportExport", {
                        source: item.id,
                        revision: v.revision,
                      })
                    }
                  >
                    {t("Whole snapshot")}
                  </button>
                </>
              )}
              {item && v && (
                <button disabled={selecting} onClick={openCard}>
                  <ImageIcon />
                  {t("Image card")}
                </button>
              )}
              {!item && !demo && v && (
                <button
                  disabled={selecting}
                  onClick={() => {
                    if (selecting) return;
                    hold();
                    setNotice(
                      t("Saving the selection. Open it from Saved to export an image card."),
                    );
                    setTimeout(() => setNotice(""), 4200);
                    void request("save", fixed);
                  }}
                >
                  <ImageIcon />
                  {t("Image card")}
                </button>
              )}
              {!item && !demo && (
                <button onClick={() => open(demoItem)}>{t("Explore the demo")}</button>
              )}
              {frozen && (
                <button onClick={() => navigate(0)}>
                  <Radio />
                  {s?.welcome ? t("Back to start") : t("Back to recording")}
                </button>
              )}
              {!item && (
                <button
                  ref={saveButton}
                  aria-keyshortcuts="Control+s"
                  className="primary"
                  disabled={
                    !v ||
                    selecting ||
                    !!warning ||
                    s?.failed ||
                    (s?.queued ?? 0) >= 3
                  }
                  onClick={() => {
                    if (selecting) return;
                    hold();
                    void request("save", fixed);
                  }}
                >
                  <Bookmark />
                  {t("Save")}
                </button>
              )}
            </div>
            {demo && v && (
              <div className="demoBar">
                <div>
                  {v.from === 15 && v.to === 33
                    ? t("«Build» disappeared between seconds 32 and 33. Its child worker.exe was running during the CPU peak. «Preview» remained visible.")
                    : t("Which of the two runner.exe runs disappeared before the end of the recording?")}
                </div>
                <button
                  disabled={selecting}
                  onClick={() => {
                    setFilter("");
                    query.current = "";
                    collapsed.current.clear();
                    setSelecting(true);
                    void request("inspect", {
                      ...fixed,
                      window: [0, 60],
                      from: 15,
                      to: 33,
                      selection: ++selection.current,
                    });
                  }}
                >
                  {t("Show answer")}
                </button>
              </div>
            )}
            {activeWatch && item && !demo && (
              <div className="watchBanner">
                <div>
                  <strong>{t("Watch")}</strong> · {activeWatch.ruleTitle} ·{" "}
                  {t("marker at {time}", {
                    time: formatDuration(activeWatch.detectionOffsetMs, lang),
                  })}
                  {activeWatch.shortened && " · " + t("short context")}
                  {activeWatch.coalesced && " · " + t("coalesced")}
                  {activeWatch.interrupted && " · " + t("interrupted")}
                  {activeWatch.truncated && " · " + t("truncated")}
                </div>
                <div className="spacer" />
                {activeWatch.jumpFrom != null &&
                  activeWatch.jumpTo != null && (
                    <button
                      disabled={selecting}
                      onClick={() => jumpWatchEvent(activeWatch)}
                    >
                      {t("Jump to watch event")}
                    </button>
                  )}
                {watchJumpRange && (
                  <button disabled={selecting} onClick={openWhatChanged}>
                    {t("What changed? · {range}", { range: watchJumpRange })}
                  </button>
                )}
              </div>
            )}
            {whatChangedOpen && (
              <WhatChangedPanel
                result={whatChanged}
                loading={whatChangedLoading}
                error={whatChangedError}
                lang={lang}
                synthetic={demo}
                onBack={() => closeWhatChanged(true)}
                onRetryAlternative={(alt) => fetchWhatChanged(alt.from, alt.to)}
                onSelectObservation={inspectWhatObservation}
              />
            )}
            {!v ? (
              <div className="empty">
                <ChartNoAxesCombined />
                {s?.paused
                  ? t("Resume recording to get data")
                  : t("Waiting for the first samples…")}
              </div>
            ) : (
              <>
                <div className="summary">
                  <div>
                    <small>{t("System CPU peak")}</small>
                    <b>
                      {num(peakCpu, 1)}
                      <em>%</em>
                    </b>
                    <p>
                      {busiest
                        ? t("busiest: {name} at {n}% average", {
                            name: busiest.name,
                            n: num(busiest.cpu, 0),
                          })
                        : t("No process readings in the selection")}
                    </p>
                  </div>
                  <div>
                    <div className="pairs">
                      <span>
                        {t("Average")} <b>{num(v.average, 1)}%</b>
                      </span>
                      <span>
                        {t("Samples")} <b>{shown.length}</b>
                      </span>
                      <span>
                        {t("Duration")} <b>{num(v.duration, 0)} {unit(lang, "s")}</b>
                      </span>
                      <span>
                        {t("Gaps")} <b>{v.gaps}</b>
                      </span>
                      <span>
                        {t("Coverage")}{" "}
                        <b>{v.coverage == null ? t("no") : num(v.coverage, 0) + "%"}</b>
                      </span>
                      <span>
                        {t("Processes")} <b>{v.count}</b>
                      </span>
                    </div>
                  </div>
                </div>
                <section>
                  <div className="zoom">
                    {[60, 300, 1200].map((sec) => (
                      <button
                        key={sec}
                        className={
                          !item && !frozen
                            ? seconds.current === sec
                              ? "chosen"
                              : ""
                            : span === sec
                              ? "chosen"
                              : ""
                        }
                        onClick={() => preset(sec)}
                      >
                        {sec / 60} {lang === "ru" ? "мин" : "min"}
                      </button>
                    ))}
                    <button
                      aria-label={t("Earlier")}
                      disabled={left === oldest}
                      onClick={() => move(fit(v.timeline, left - span, span))}
                    >
                      <ChevronLeft />
                    </button>
                    <input
                      type="range"
                      min={oldest}
                      max={newest - span}
                      value={left}
                      disabled={span >= newest - oldest}
                      aria-label={t("Start of the visible range")}
                      onChange={(e) =>
                        move(fit(v.timeline, Number(e.target.value), span))
                      }
                    />
                    <button
                      aria-label={t("Later")}
                      disabled={right === newest}
                      onClick={() => move(fit(v.timeline, right, span))}
                    >
                      <ChevronRight />
                    </button>
                    <button
                      aria-label={t("Zoom out")}
                      disabled={span >= newest - oldest}
                      onClick={() => scale(2)}
                    >
                      −
                    </button>
                    <button
                      aria-label={t("Zoom in")}
                      disabled={span <= 2}
                      onClick={() => scale(0.5)}
                    >
                      +
                    </button>
                    <button onClick={() => move([oldest, newest])}>
                      {t("All history")}
                    </button>
                  </div>
                  <Timeline
                    view={v}
                    hold={hold}
                    scale={scale}
                    lang={lang}
                    markers={watchEvents}
                    choose={(a, b) => fetchRows(filter, 0, a, b)}
                  />
                  <div className="tools">
                    <MousePointer2 />
                    <strong>{num(v.duration)} {unit(lang, "s")}</strong>
                    <span>
                      {t("CPU average")}{" "}
                      {v.average == null ? "—" : num(v.average) + "%"}
                    </span>
                    <span>{t("Coverage")} {num(v.coverage, 0)}%</span>
                    {v.gaps > 0 && <b>{t("Gaps · {n}", { n: v.gaps })}</b>}
                    <div className="spacer" />
                    <button disabled={peak?.cpu == null} onClick={atPeak}>
                      <ArrowUpRight />{t("Jump to CPU peak")}
                    </button>
                    <button
                      disabled={selecting || whatChangedLoading}
                      onClick={openWhatChanged}
                    >
                      {t("What changed?")}
                    </button>
                    <button disabled={!frozen} onClick={full}>
                      <Maximize2 />
                      {t("Whole interval")}
                    </button>
                  </div>
                </section>
                <Coverage view={v} lang={lang} />
                <Readings
                  lang={lang}
                  view={v}
                  choose={(a, b) => {
                    hold();
                    fetchRows(filter, 0, a, b);
                  }}
                />
                <details className="runs">
                  <summary>{t("What happened during the selection")}</summary>
                  {explain(v, lang).map((f) => (
                    <div className="finding" key={f.title}>
                      <div>
                        <strong>{f.title}</strong>
                        <small>{f.limit}</small>
                      </div>
                      <button
                        disabled={selecting}
                        onClick={() => {
                          hold();
                          fetchRows(filter, 0, f.from, f.to);
                        }}
                      >
                        {t("Show on the chart")} <ArrowUpRight />
                      </button>
                    </div>
                  ))}
                </details>
                <details className="runs">
                  <summary>
                    {t("Run contribution over the whole interval · {n}", { n: v.groups.length })}
                  </summary>
                  <div className="groupLine">
                    <b>{t("Run")}</b>
                    <b>{t("Processes")}</b>
                    <b>{t("CPU, pp")}</b>
                    <b>{t("Coverage from")}</b>
                    <b>{t("Peak private")}</b>
                  </div>
                  {v.groups.map((g) => (
                    <div key={g.root ?? "other"} className="groupLine">
                      <strong title={g.root ?? undefined}>
                        {g.label ?? t("Unlabeled")}
                        {g.pid != null && " · " + g.pid}
                      </strong>
                      <span>
                        {g.members}
                        {g.changed ? " *" : ""}
                      </span>
                      <span>{num(g.contribution)}</span>
                      <span>{num(g.coverage)}%</span>
                      <span>
                        {mem(g.peak)}
                        {g.partial ? " †" : ""}
                      </span>
                    </div>
                  ))}
                  <p>
                    {t("CPU contribution is calculated from the available samples over the whole interval. Coverage is shown for the member with the least observed time. Below 80% coverage the comparison is unreliable. * The membership changed. † Only part of the data is available. The search below affects only process rows.")}
                  </p>
                </details>
                <div className="bar compact">
                  <h2>{t("Processes")}</h2>
                  <span className="count" title={t("Processes found")}>
                    {v.hits}
                  </span>
                  <button
                    disabled={selecting}
                    aria-pressed={v.instant}
                    onClick={() => {
                      hold();
                      instant.current = !v.instant;
                      fetchRows(filter);
                    }}
                  >
                    {v.instant ? t("Over the interval") : t("At a point")}
                  </button>
                  <button
                    disabled={selecting || v.instant}
                    onClick={() => {
                      hold();
                      tree.current = !v.tree;
                      fetchRows(filter);
                    }}
                  >
                    {v.tree ? (
                      <>
                        <List />
                        {t("List")}
                      </>
                    ) : (
                      <>
                        <ListTree />
                        {t("Tree")}
                      </>
                    )}
                  </button>
                  <select
                    aria-label={t("Sort processes by descending value")}
                    value={v.sort}
                    disabled={selecting}
                    onChange={(e) => {
                      sort.current = e.target.value;
                      hold();
                      fetchRows(filter);
                    }}
                  >
                    {Object.entries(orders)
                      .filter(([key]) => !v.instant || key !== "contribution")
                      .map(([key, title]) => (
                        <option key={key} value={key}>
                          ↓{" "}
                          {v.instant
                            ? t(
                                title
                                  .replace("Average ", "")
                                  .replace("Peak private memory", "Private memory")
                                  .replace("Peak working set", "Working set"),
                              )
                            : t(title)}
                        </option>
                      ))}
                  </select>
                  <div className="spacer" />
                  <label className="search">
                    <Search />
                    <input
                      placeholder={t("Name, PID, or label")}
                      value={filter}
                      onChange={(e) => find(e.target.value)}
                    />
                    {filter && (
                      <button onClick={() => find("")}>
                        <X />
                      </button>
                    )}
                  </label>
                </div>
                {v.instant && (
                  <p className="pointTime">
                    {t("At a point · {time}. The table shows the last sample of the selection. The panel and summaries cover the whole interval.", {
                      time: clock(v.points.find((p) => p.seq === v.to)!),
                    })}
                  </p>
                )}
                <section className="rows">
                  <div className="row head">
                    <span>{t("Process")}</span>
                    <span>{v.instant ? t("CPU") : t("CPU avg.")}</span>
                    <span>
                      {v.sort === "working"
                        ? v.instant
                          ? t("Working set")
                          : t("Peak WS")
                        : v.sort === "read" || v.sort === "write"
                          ? t(orders[v.sort]) + ", " + unit(lang, "MiB") + "/" + unit(lang, "s")
                          : v.instant
                            ? t("Private")
                            : t("Peak private")}
                    </span>
                    <span>{v.instant ? t("Start UTC") : t("Visible, s")}</span>
                    <span>{t("State")}</span>
                    <span />
                  </div>
                  {v.rows.map((r) => (
                    <div
                      className={"process" + (evidenceKey === r.key ? " evidence" : "")}
                      key={r.key}
                      style={
                        {
                          "--indent": Math.min(7, r.depth) * 12 + "px",
                        } as React.CSSProperties
                      }
                    >
                      {v.tree && r.children > 0 && !filter && (
                        <button
                          className="fold"
                          disabled={selecting}
                          aria-expanded={!r.folded}
                          aria-label={
                            (r.folded ? "Expand " : "Collapse ") + r.name
                          }
                          onClick={() => toggleBranch(r)}
                        >
                          {r.folded ? <ChevronRight /> : <ChevronDown />}
                        </button>
                      )}
                      <button
                        disabled={selecting}
                        data-process-key={r.key}
                        className={
                          "row" +
                          (v.tree ? " branch" : "") +
                          (r.ancestor ? " ancestor" : "")
                        }
                        onClick={() => {
                          hold();
                          setEditing(false);
                          setDraft(r.manual ? (r.label ?? "") : "");
                          setDetail(r);
                          setSeries(undefined);
                          void request("series", {
                            ...fixed,
                            key: r.key,
                            token: ++detailRequest.current,
                          });
                        }}
                      >
                        <span>
                          <span
                            className="badge"
                            title={r.parent ?? "Parent unknown"}
                          >
                            {r.name[0]?.toUpperCase()}
                          </span>
                          <strong
                            title={r.label ? r.name + " · " + r.label : r.name}
                          >
                            {r.name}
                            {r.label && <em className="runLabel">{r.label}</em>}
                          </strong>
                          <small>{r.pid}</small>
                        </span>
                        <span>
                          {(r.now ?? r).cpu == null
                            ? "—"
                            : num((r.now ?? r).cpu) + "%"}
                        </span>
                        <span>
                          {v.sort === "working"
                            ? mem((r.now ?? r).workingPeak)
                            : v.sort === "read" || v.sort === "write"
                              ? num((r.now ?? r)[v.sort], 2)
                              : mem((r.now ?? r).peak)}
                        </span>
                        <span>
                          {v.instant ? startTime(r.started, true, localeOf(lang)) : num(r.seen)}
                        </span>
                        <span className={r.state === "visible" ? "green" : ""}>
                          {r.state}
                        </span>
                        <ChevronRight />
                      </button>
                    </div>
                  ))}
                  {!v.rows.length && (
                    <div className="empty">{t("No matching processes")}</div>
                  )}
                </section>
                <footer>
                  {v.instant
                    ? t("Only instances observed at the selected point are shown.")
                    : v.tree
                      ? t("Branches are ordered by the largest value inside the branch. Parents outside the selection are shown in gray.")
                      : t("Descending · {order}. Rows without a value are shown last.", {
                          order: t(orders[v.sort]),
                        })}{" "}
                  {t("* I/O is calculated from the available processes.")}
                </footer>
              </>
            )}
          </>
        )}
        {tab === 1 && (
          <>
            <div className="bar">
              <h1>{t("Saved")}</h1>
              <button onClick={() => request("reportOpen")}>
                {t("View report…")}
              </button>
              <button disabled={picked.length !== 2} onClick={() => compare()}>
                {t("Compare · {n}/2", { n: picked.length })}
              </button>
              <span>
                {t("{count} snapshots · {used} of 512 MiB", {
                  count,
                  used: mem(used),
                })}
              </span>
              <select
                aria-label={t("Library sort")}
                defaultValue={largest.current ? "size" : "recent"}
                onChange={(e) => {
                  largest.current = e.target.value === "size";
                  void request("list", {
                    search: libraryQuery.current,
                    page: 0,
                  });
                }}
              >
                <option value="recent">{t("Newest first")}</option>
                <option value="size">{t("Largest first")}</option>
              </select>
              <div className="spacer" />
              <label className="search">
                <Search />
                <input
                  placeholder={t("Title, label, note")}
                  value={librarySearch}
                  maxLength={120}
                  onChange={(e) => {
                    const search = e.target.value;
                    setLibrarySearch(search);
                    libraryQuery.current = search;
                    void request("list", { search, page: 0 });
                  }}
                />
              </label>
            </div>
            {!!picked.length && (
              <div className="bar">
                {picked.map((x, i) => (
                  <button
                    key={x.id}
                    onClick={() => {
                      compareId.current++;
                      setPair(undefined);
                      setPicked(picked.filter((y) => y.id !== x.id));
                    }}
                  >
                    {i ? "B" : "A"} · {x.title} ×
                  </button>
                ))}
              </div>
            )}
            {pair && (
              <Compare
                pending={comparing}
                pair={pair}
                titles={picked.map((x) => x.title)}
                lang={lang}
                select={compare}
                close={() => {
                  compareId.current++;
                  setPair(undefined);
                }}
              />
            )}
            <section>
              {items.length === 0 ? (
                <div className="empty">
                  <Bookmark />
                  {librarySearch
                    ? t("Nothing found")
                    : t("Save an interval in History or from the tray menu")}
                </div>
              ) : (
                items.map((x) => (
                  <div className="savedRow" key={x.id}>
                    <input
                      type="checkbox"
                      aria-label={"Compare " + x.title}
                      checked={picked.some((y) => y.id === x.id)}
                      disabled={
                        picked.length >= 2 && !picked.some((y) => y.id === x.id)
                      }
                      onChange={(e) => {
                        compareId.current++;
                        setPair(undefined);
                        setPicked(
                          e.target.checked
                            ? [...picked, x]
                            : picked.filter((y) => y.id !== x.id),
                        );
                      }}
                    />
                    <button className="entry" onClick={() => open(x)}>
                      <Clock3 />
                      <strong title={x.title}>{x.title}</strong>
                      {x.auto && (
                        <small>
                          {x.auto.kind === "watch"
                            ? t("Watch · {time}", {
                                time: formatDuration(
                                  x.auto.watch?.[0]?.detectionOffsetMs ?? 0,
                                  lang,
                                ),
                              }) +
                              (x.auto.watch?.[0]?.ruleTitle
                                ? " · " + x.auto.watch[0].ruleTitle
                                : "")
                            : x.auto.reasons}
                          {x.auto.gap ? " · " + t("interrupted") : ""}
                          {x.auto.kept ? " · " + t("kept") : ""}
                        </small>
                      )}
                      {x.gaps > 0 && <small>{t("Gaps · {n}", { n: x.gaps })}</small>}
                      <span>{x.time}</span>
                      <div className="spacer" />
                      {x.to - x.from} {unit(lang, "s")}<span>{mem(x.bytes)}</span>
                      <ChevronRight />
                    </button>
                    <button
                      hidden={!x.auto || x.auto.kept}
                      style={!x.auto || x.auto.kept ? { display: "none" } : {}}
                      onClick={() =>
                        request("keep", {
                          source: x.id,
                          search: libraryQuery.current,
                          page: libraryPage.current,
                        })
                      }
                    >
                      {t("Keep")}
                    </button>
                    <button
                      disabled={writing}
                      aria-label={"Properties " + x.title}
                      onClick={() => {
                        setError("");
                        setEditor(x);
                      }}
                    >
                      <Settings2 />
                      {t("Properties")}
                    </button>
                  </div>
                ))
              )}
            </section>
          </>
        )}
        {tab === 2 && (
          <WatchPanel
            data={watchData}
            loading={watchLoading}
            error={watchError}
            session={s?.session || ""}
            paused={!!s?.paused}
            lang={lang}
            observed={watchObserved}
            prefill={watchPrefill}
            onPrefillConsumed={() => setWatchPrefill(undefined)}
            onOp={watchOperation}
            onOpenSnapshot={openWatchSnapshot}
          />
        )}
        {tab === 3 && s && (
          <>
            <div className="bar">
              <h1>{t("Settings")}</h1>
            </div>
            <section className="prefs">
              <div>
                <strong>{t("Launch at Windows sign-in")}</strong>
                <label>
                  <input
                    type="checkbox"
                    disabled={s.startup == null}
                    checked={!!s.startup}
                    onChange={(e) =>
                      request("startup", { enabled: e.target.checked })
                    }
                  />{" "}
                  {t("In the tray without a window")}
                </label>
              </div>
              <div>
                <span>
                  {s.startup == null
                    ? t("Autostart is unavailable. Check whether another copy of Mnemis has it enabled.")
                    : t("Keeps the paused state. Disable autostart before moving the application. Windows can also disable it separately in Task Manager.")}
                </span>
              </div>
              <div>
                <strong>{t("Automatic captures · experiment")}</strong>
                <label>
                  <input
                    type="checkbox"
                    checked={s.health?.automatic.enabled ?? false}
                    onChange={(e) =>
                      request("automatic", { enabled: e.target.checked })
                    }
                  />{" "}
                  {t("Enable")}
                </label>
              </div>
              <div>
                <span>
                  {t("Captures up to 60 seconds before the episode, starting no earlier than when you enabled it, plus the episode itself. CPU ≥ 95% for 10 s, available RAM below 5% and 1 GiB for 15 s, or commit ≥ 95% for 15 s. Up to 6 snapshots per hour with a five-minute pause. Older automatic snapshots are removed when 20 records, 128 MiB, or seven days are reached. Choose «Keep» in the library to move one to the manual quota.")}
                </span>
              </div>
              {s.health && (
                <div>
                  <span>
                    {t("This session · saved {saved} · queued {pending} · skipped {suppressed}", {
                      saved: s.health.automatic.saved,
                      pending: s.health.automatic.pending,
                      suppressed: s.health.automatic.suppressed,
                    })}
                    <br />
                    {s.health.automatic.active &&
                      t("Active · {active} · ", { active: s.health.automatic.active })}
                    {translate(lang, s.health.automatic.last)}
                  </span>
                </div>
              )}
              <div>
                <strong>{t("Quick capture duration")}</strong>
                <select
                  value={s.duration}
                  onChange={(e) =>
                    request("duration", { value: Number(e.target.value) })
                  }
                >
                  {[30, 60, 120].map((v) => (
                    <option key={v} value={v}>
                      {t("{n} seconds", { n: v })}
                    </option>
                  ))}
                </select>
              </div>
              <div>
                <strong>{t("Shortcut")}</strong>
                <select
                  value={s.configuredKey}
                  onChange={(e) =>
                    request("shortcut", { value: Number(e.target.value) })
                  }
                >
                  {[8, 9, 10, 0].map((v) => (
                    <option key={v} value={v}>
                      {v ? "Ctrl + Alt + F" + v : t("Disabled")}
                    </option>
                  ))}
                </select>
              </div>
              <div>
                <strong>{t("Appearance")}</strong>
                <select data-appearance="" aria-label={t("Theme")} defaultValue={document.documentElement.dataset.appearance}>
                  <option value="light">{t("Light")}</option>
                  <option value="dark">{t("Dark")}</option>
                  <option value="system">{t("System")}</option>
                </select>
              </div>
              <div>
                <strong>{t("Language")}</strong>
                <select
                  aria-label={t("Language")}
                  value={lang}
                  onChange={(e) => request("language", { value: e.target.value })}
                >
                  <option value="en">{t("English")}</option>
                  <option value="ru">{t("Русский")}</option>
                </select>
              </div>
              <div>
                {t("Sampling rate")}<strong>{t("Once per second")}</strong>
              </div>
              <div>
                {t("History in memory")}<strong>{t("Up to 20 minutes")}</strong>
              </div>
              <div>
                {t("Snapshot storage location")}
                <strong>{"%LOCALAPPDATA%\\Mnemis"}</strong>
              </div>
              <div>
                <span>
                  {t("Delete history, snapshots, labels, notes, and settings")}
                </span>
                <button
                  disabled={!!s.queued}
                  onClick={() => request("resetPrompt")}
                >
                  {t("Reset Mnemis…")}
                </button>
              </div>
            </section>
            {s.health && (
              <details className="runs" open>
                <summary>{t("Mnemis diagnostics · {version}", { version: s.health.version })}</summary>
                <div className="coverageGrid">
                  {[
                    [
                      "History depth",
                      num(s.health.seconds) + " " + unit(lang, "s") + " · " + s.frames + " " + t("samples"),
                    ],
                    [
                      "Buffer, estimate",
                      mem(s.health.buffer) + (lang === "ru" ? " из 32 " : " of 32 ") + unit(lang, "MiB"),
                    ],
                    ["Recorder private memory", mem(s.health.private)],
                    [
                      "Snapshot queue",
                      s.queued + (lang === "ru" ? " из 3 · " : " of 3 · ") + mem(s.health.queueBytes),
                    ],
                    ["Evicted frames", s.health.evicted],
                    ["Gaps since the start of history", s.health.gaps],
                    ["Clock jumps", s.health.jumps],
                    ["Unidentified rows in the buffer", s.health.unidentified],
                    ["Incomplete polls in the buffer", s.health.incomplete],
                  ].map(([label, value]) => (
                    <div key={String(label)}>
                      <small>{t(String(label))}</small>
                      <strong>{value}</strong>
                    </div>
                  ))}
                </div>
                <p>
                  {t(
                    "Memory readings refer to the last sample. The window and WebView2 are not included. To clear the buffer, choose «Clear live history» in the tray.",
                  )}
                </p>
              </details>
            )}
            <footer>
              {t(
                "Closing the window leaves the recorder in the tray. To stop it, choose «Exit Mnemis» from the icon menu.",
              )}
            </footer>
          </>
        )}
        {(tab === 0 ? v?.count || 0 : tab === 1 ? count : 0) > 200 && (
          <div className="pages">
            <button
              disabled={page === 0}
              onClick={() =>
                tab === 0
                  ? (hold(), fetchRows(filter, page - 1))
                  : request("list", { search: librarySearch, page: page - 1 })
              }
            >
              <ChevronLeft />
              {t("Back")}
            </button>
            {page + 1}
            <button
              disabled={(page + 1) * 200 >= (tab === 0 ? v!.count : count)}
              onClick={() =>
                tab === 0
                  ? (hold(), fetchRows(filter, page + 1))
                  : request("list", { search: librarySearch, page: page + 1 })
              }
            >
              {t("Next")}
              <ChevronRight />
            </button>
          </div>
        )}
      </main>
      {editor && (
        <Editor
          item={editor}
          close={() => setEditor(undefined)}
          error={warning}
          busy={writing}
          lang={lang}
          submit={(op, fields) => {
            setWriting(true);
            void request(op, { ...fields, page, search: librarySearch });
          }}
        />
      )}
      {cardOpen && item && v && (
        <IncidentCard
          open={cardOpen}
          sourceKey={item.id + "|" + v.revision}
          projection={card}
          busy={cardLoading}
          error={cardError}
          hasSelection={cardSelectionAvailable}
          selectionDuration={formatDuration(
            Math.max(
              0,
              ((v.points.find((p) => p.seq === v.to)?.elapsed ??
                v.points.at(-1)?.elapsed ??
                0) -
                (v.points.find((p) => p.seq === v.from)?.elapsed ??
                  v.points[0]?.elapsed ??
                  0)) *
                1000,
            ),
            lang,
          )}
          fullDuration={formatDuration(
            Math.max(
              0,
              ((v.points.at(-1)?.elapsed ?? 0) -
                (v.points[0]?.elapsed ?? 0)) *
                1000,
            ),
            lang,
          )}
          lang={lang}
          request={requestCard}
          onClose={closeCard}
          savePng={saveCardPng}
        />
      )}
      {notice && (
        <div className="notice" role="status">
          <Check />
          {notice}
        </div>
      )}
      {detail && (
        <dialog
          ref={drawer}
          aria-label={t("Process {id}", { id: detail.name })}
          onCancel={(event) => {
            event.preventDefault();
            if (!savingLabel) setDetail(undefined);
          }}
          className="shade"
          onClick={() => !savingLabel && setDetail(undefined)}
        >
          <aside onClick={(e) => e.stopPropagation()}>
            <button
              className="icon"
              aria-label={t("Close panel")}
              disabled={savingLabel}
              onClick={() => setDetail(undefined)}
            >
              <X />
            </button>
            <h2>{detail.name}</h2>
            <p>
              PID {detail.pid} · {t(detail.state)}
            </p>
            {series ? (
              <ProcessChart
                series={series}
                lang={lang}
                select={(from, to) => {
                  setDetail(undefined);
                  fetchRows(filter, 0, from, to);
                }}
              />
            ) : (
              !warning && <p>{t("Loading chart…")}</p>
            )}
            <section className="labels">
              <b>{detail.label ?? t("Unlabeled")}</b>
              {detail.label &&
                (detail.manual ? (
                  <small>{t("Named manually")}</small>
                ) : (
                  <details>
                    <summary>{t("Process tree")}</summary>PID{" "}
                    {detail.chain.join(" → ")}
                  </details>
                ))}
              {demo ? (
                <small>{t("Demo · read-only")}</small>
              ) : editing ? (
                <form
                  onSubmit={(e) => {
                    e.preventDefault();
                    label(draft.trim());
                  }}
                >
                  <input
                    aria-label={t("Run label")}
                    placeholder={t("For example, project build")}
                    autoFocus
                    maxLength={64}
                    value={draft}
                    onChange={(e) => setDraft(e.target.value)}
                  />
                  <small>
                    {t("Descendants over the interval: {n}. A shared terminal or IDE can merge different tasks. Nested labels are kept.", {
                      n: detail.descendants,
                    })}
                  </small>
                  <small>
                    {item
                      ? t("Changes stay in this snapshot.")
                      : t("The label applies to the live history and is copied into new snapshots.")}
                  </small>
                  <button disabled={!draft.trim() || savingLabel} type="submit">
                    {t("Save label")}
                  </button>
                  <button
                    type="button"
                    disabled={savingLabel}
                    onClick={() => setEditing(false)}
                  >
                    {t("Cancel")}
                  </button>
                </form>
              ) : (
                <section>
                  <button
                    disabled={savingLabel || selecting}
                    onClick={() => setEditing(true)}
                  >
                    {detail.manual ? t("Change label") : t("Label run")}
                  </button>
                  {!demo && (
                    <button
                      disabled={savingLabel || selecting}
                      onClick={() => watchFromRow(detail)}
                    >
                      {item ? t("Watch executable…") : t("Watch instance…")}
                    </button>
                  )}
                  {detail.manual && (
                    <button
                      disabled={savingLabel || selecting}
                      onClick={() => label(null)}
                    >
                      {t("Remove label")}
                    </button>
                  )}
                </section>
              )}
              {warning && <small role="alert">{warning}</small>}
            </section>
            {[
              ["Started (UTC)", startTime(detail.started, false, localeOf(lang))],
              ["Parent", detail.parent || t("Unknown")],
              [
                "Samples from the interval start",
                detail.first == null
                  ? "—"
                  : num(detail.first) + " – " + num(detail.last) + " " + unit(lang, "s"),
              ],
              [
                "Average CPU",
                detail.cpu == null ? "—" : num(detail.cpu) + "%",
              ],
              ["Peak private memory", mem(detail.peak)],
              ["Peak working set", mem(detail.workingPeak)],
              [
                "Memory samples",
                detail.samples
                  ? detail.memorySamples + (lang === "ru" ? " из " : " of ") + detail.samples
                  : "—",
              ],
              [
                "Read",
                detail.read == null ? "—" : num(detail.read) + " " + unit(lang, "MiB") + "/" + unit(lang, "s"),
              ],
              [
                "Write",
                detail.write == null ? "—" : num(detail.write) + " " + unit(lang, "MiB") + "/" + unit(lang, "s"),
              ],
              [
                "Read coverage",
                detail.samples && v
                  ? observed(detail.readSeconds, v.duration, lang)
                  : "—",
              ],
              [
                "Write coverage",
                detail.samples && v
                  ? observed(detail.writeSeconds, v.duration, lang)
                  : "—",
              ],
              [
                "CPU coverage",
                detail.seen == null || !v
                  ? "—"
                  : observed(detail.seen, v.duration, lang),
              ],
            ].map(([l, x]) => (
              <div key={String(l)}>
                {t(String(l))}
                <strong>{x}</strong>
              </div>
            ))}
          </aside>
        </dialog>
      )}
    </>
  );
}
createRoot(document.getElementById("root")!).render(<App />);
