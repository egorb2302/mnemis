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
} from "lucide-react";
import "./main.css";
import { fit, zoom, type Bounds } from "./window";
import { explain } from "./insights";
import { ProcessChart, type Series } from "./ProcessChart";
import { Coverage, observed, type Diagnostics } from "./Coverage";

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
  contribution: "Вклад CPU",
  average: "Средний CPU",
  private: "Пик частной памяти",
  working: "Пик рабочего набора",
  read: "Чтение",
  write: "Запись",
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
  };
  startup?: boolean | null;
  welcome?: boolean;
  paused: boolean;
  frames: number;
  duration: number;
  key: number;
  failed: boolean;
  queued: number;
  completed: number;
  failure?: string;
};
import { Editor } from "./Editor";
type Item = {
  auto?: { reasons: string; gap: boolean; kept: boolean };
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
  title: "Демо",
  time: "Синтетические данные",
  from: 0,
  to: 60,
  bytes: 0,
  gaps: 0,
  note: "",
};
import { Compare } from "./ComparisonPanel";
import { Track } from "./compare";
import { ReportPanel, Report } from "./ReportPanel";
type Reply = {
  report?: Report;
  cancelled?: boolean;
  written?: boolean;
  pair?: Track[];
  series?: Series;
  used?: number;
  page?: number;
  error?: string;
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
      core: { invoke: (cmd: string, args: { payload: Op }) => Promise<Reply> };
    };
  }
}
const num = (n: number | null, d = 1) =>
  n == null ? "—" : n.toLocaleString("ru-RU", { maximumFractionDigits: d });
const mem = (n: number | null) =>
  n == null
    ? "—"
    : n >= 2 ** 30
      ? num(n / 2 ** 30, 2) + " ГиБ"
      : num(n / 2 ** 20) + " МиБ";
import { startTime } from "./window";
const clock = (s: Sample) =>
  s.offset == null
    ? new Date(s.time * 1000).toLocaleTimeString("ru-RU")
    : new Date((s.time + 60 * s.offset) * 1000).toISOString().slice(11, 19);
const charts = [
  { label: "CPU системы", key: "cpu", icon: Cpu, color: "#1168d9", unit: "%" },
  {
    label: "Доступно памяти",
    key: "free",
    icon: MemoryStick,
    color: "#0a9079",
    unit: "",
  },
  {
    label: "Выделено памяти",
    key: "commit",
    icon: Layers3,
    color: "#8357d9",
    unit: "%",
  },
  {
    label: "Ввод-вывод",
    key: "io",
    icon: ArrowLeftRight,
    color: "#c36c18",
    unit: " МиБ/с",
  },
] as const;
function Readings({
  view,
  choose,
}: {
  view: View;
  choose: (a: number, b: number) => void;
}) {
  const [opened, setOpen] = useState(false);
  const selected = view.points.filter(
    (p) => p.seq >= view.from && p.seq <= view.to,
  );
  const format = (value: number | null, i: number) =>
    value == null ? "—" : i === 1 ? mem(value) : num(value) + charts[i].unit;
  return (
    <details
      className="runs readings"
      onToggle={(e) => setOpen(e.currentTarget.open)}
    >
      <summary>Таблица замеров · {selected.length}</summary>
      {opened && (
        <>
          <table>
            <caption>Минимум и максимум в выделении</caption>
            <thead>
              <tr>
                <th>Метрика</th>
                <th>Мин.</th>
                <th>Макс.</th>
                <th>Замеры</th>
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
                    <th>{label}</th>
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
                      {available.length} из {total}
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
          <table>
            <caption>
              Значения по времени · скорости относятся к предыдущей паре замеров
            </caption>
            <thead>
              <tr>
                <th>Время</th>
                {charts.map((c) => (
                  <th key={c.key}>{c.label}</th>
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
                      {clock(p)}
                    </button>
                    {p.gap && j > 0 ? " Разрыв" : ""}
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
}: {
  view: View;
  choose: (a: number, b: number) => void;
  hold: () => void;
  scale: (factor: number, pivot: number) => void;
}) {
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
            {clock(p[i])}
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
            style={{ "--accent": color } as React.CSSProperties}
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
                  <stop stopColor={color} stopOpacity=".23" />
                  <stop offset="1" stopColor={color} stopOpacity=".02" />
                </linearGradient>
              </defs>
              {paths.map((points, i) => (
                <g key={i}>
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
              {key === "free" ? mem(val) : num(val) + unit}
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
        aria-label="Замер на графике. Стрелки перемещают курсор, Shift расширяет выделение, Enter выбирает интервал"
        aria-valuemin={0}
        aria-valuemax={n}
        aria-valuenow={hover}
        aria-valuetext={clock(sample)}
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
            <em>{clock(sample)}</em>
          </div>
        )}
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
    [notice, setNotice] = useState("");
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
      if (r.error)
        throw Error(
          ["Регистратор не отвечает", "Окно регистратора закрыто"].includes(
            r.error,
          )
            ? "Связь с регистратором недоступна. " + r.error
            : r.error,
        );
      if (op === "consent") return true;
      setStatus(r.status);
      lastReply.current = new Date().toLocaleTimeString("ru-RU");
      if (r.pair && fields.token === compareId.current) setPair(r.pair);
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
      if (op !== "status") setError("");
      else setError((prev) => (prev.includes("Связь") ? "" : prev));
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
        setNotice("Снимок принят в очередь");
        setTimeout(() => setNotice(""), 3200);
      }
      return true;
    } catch (e) {
      const message = e instanceof Error ? e.message : String(e);
      setError(
        message.includes("Связь")
          ? message +
              (lastReply.current
                ? " Последний ответ в " + lastReply.current + "."
                : "") +
              " Несохранённая история могла быть потеряна."
          : message,
      );
      return false;
    } finally {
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
    if (next === 1)
      void request("list", {
        search: libraryQuery.current,
        page: libraryPage.current,
      });
    else void request(next === 0 ? "live" : "status");
  }
  useEffect(() => {
    navigate(0);
    const timer = setInterval(() => {
      if (showingReport.current || document.hidden || busy.current) return;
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
      setError("Разверни одну из ветвей перед сворачиванием следующей");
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
  async function open(x: Item) {
    if (busy.current) {
      enqueue("navigate", () => void open(x));
      return;
    }
    await request("open", { source: x.id }, x);
  }
  const demo = item?.id === "demo";
  const warning = delayed
    ? "Регистратор не отвечает. Данные могут устареть. Дождись ответа или открой окно заново через трей." +
      (lastReply.current ? " Последний ответ в " + lastReply.current + "." : "")
    : error;
  const offline = delayed || error.includes("Связь");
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
  const saveButton = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    const close = (e: KeyboardEvent) => {
      if (
        showingReport.current ||
        editor ||
        (e.target instanceof HTMLElement &&
          e.target.closest("input,textarea,select,[contenteditable=true]"))
      )
        return;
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
      />
    );
  if (!s && !warning) return <main className="empty">Открываем Mnemis…</main>;
  if (s?.welcome && !demo)
    return (
      <main className="welcome">
        <section>
          <div className="welcomeBrand">
            <Activity /> Mnemis
          </div>
          <h1>Какие процессы работали во время замедления?</h1>
          <p>
            Посмотри последние 20 минут работы компьютера. После замедления
            нажми <b>Ctrl + Alt + F8</b>, когда компьютер снова ответит.
            Сохранятся до двух минут перед нажатием.
          </p>
          <details>
            <summary>Что остаётся на компьютере</summary>
            <p>
              Раз в секунду Mnemis собирает имена процессов, PID, время запуска,
              родительские связи, загрузку CPU, память и счётчики ввода-вывода.
              Живая история хранится в памяти до 20 минут. При выходе она
              очищается.
            </p>
            <p>
              Снимки с именами, метками и заметками хранятся локально в{" "}
              <code>%LOCALAPPDATA%\Mnemis</code> до удаления. Содержимое файлов
              и аргументы команд не собираются.
            </p>
          </details>
          <p>
            Запись начнётся после согласия и будет включаться при каждом ручном
            запуске с учётом паузы. Автозапуск выключен. Закрытие окна оставит
            запись в трее.
          </p>
          <div className="welcomeActions">
            <button
              className="primary"
              onClick={() => request("consent", { record: true })}
            >
              <Play />
              Начать запись
            </button>
            <button onClick={() => open(demoItem)}>Разобрать пример</button>
            <button onClick={() => request("reportOpen")}>
              Просмотреть отчёт…
            </button>
          </div>
          <small>Пример работает без записи. Чтобы выйти, закрой окно.</small>
          {warning && <p role="alert">{warning}</p>}
        </section>
      </main>
    );
  const status = offline
    ? "Нет связи"
    : !s
      ? "Подключение"
      : s.health?.stale
        ? "Нет новых замеров"
        : s.paused
          ? "На паузе"
          : "Идёт запись";
  return (
    <>
      <header>
        <div className="brand">
          <div className="logo">
            <i />
            <i />
            <i />
            <i />
          </div>
          Mnemis
        </div>
        {!s?.welcome && (
          <nav>
            {[
              ["История", Activity],
              ["Сохранённое", Archive],
              ["Настройки", Settings2],
            ].map(([label, Icon], i) => (
              <button
                key={i}
                className={tab === i ? "active" : ""}
                onClick={() => navigate(i)}
              >
                <Icon size={17} />
                {String(label)}
              </button>
            ))}
          </nav>
        )}
        <div className={"status " + (s?.paused || warning ? "quiet" : "")}>
          <i />
          {s?.welcome ? "Демо · запись выключена" : status}
        </div>
        {!s?.welcome && (
          <button
            className="icon"
            title={s?.paused ? "Продолжить запись" : "Пауза"}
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
              Обновить
            </button>
          </div>
        )}
        {s?.health && s.configuredKey !== s.key && (
          <div className="error">
            Горячая клавиша недоступна. Сохраняй через трей или выбери другую
            комбинацию.<button onClick={() => navigate(2)}>Настройки</button>
          </div>
        )}
        {!item &&
          s?.health &&
          (s.health.stale ||
            s.health.missingCpu ||
            s.health.missingRam ||
            s.health.shortened) && (
            <div className="error">
              {s.health.stale && "Нет новых замеров более 3 секунд. "}
              {s.health.missingCpu && "Нет показаний CPU за три опроса. "}
              {s.health.missingRam && "Нет показаний памяти за три опроса. "}
              {s.health.shortened &&
                "Из-за лимита памяти глубина истории сокращена до " +
                  num(s.health.seconds, 0) +
                  " с."}
            </div>
          )}
        {s?.failed && (
          <div className="error">
            Очередь остановлена ({s.queued}). {s.failure}
            <button onClick={() => request("retry")}>Повторить запись</button>
          </div>
        )}
        {!!s?.queued && !s.failed && (
          <div role="status">
            Сохранение · осталось снимков в очереди {s.queued}
          </div>
        )}
        {tab === 0 && (
          <>
            <div className="bar">
              <h1>
                {item?.title ||
                  (live
                    ? "Живая история"
                    : frozen
                      ? "Просмотр истории"
                      : s?.paused
                        ? "Запись на паузе"
                        : "Последние данные")}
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
                      : "Сбор данных"}
                </span>
              )}
              <div className="spacer" />
              {item && !demo && v && (
                <>
                  <button
                    disabled={selecting || v.from === v.to}
                    onClick={() => request("reportExport", fixed)}
                  >
                    Экспорт выделения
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
                    Весь снимок
                  </button>
                </>
              )}
              {!item && !demo && (
                <button onClick={() => open(demoItem)}>Разобрать пример</button>
              )}
              {frozen && (
                <button onClick={() => navigate(0)}>
                  <Radio />
                  {s?.welcome ? "К началу" : "К записи"}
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
                  Сохранить
                </button>
              )}
            </div>
            {demo && v && (
              <div className="demoBar">
                <div>
                  {v.from === 15 && v.to === 33
                    ? "«Сборка» исчезла между 32-й и 33-й секундами. Во время пика CPU работал её дочерний worker.exe. «Предпросмотр» остался виден."
                    : "Какой из двух запусков runner.exe исчез до конца записи?"}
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
                  Показать ответ
                </button>
              </div>
            )}
            {!v ? (
              <div className="empty">
                <ChartNoAxesCombined />
                {s?.paused
                  ? "Продолжи запись для получения данных"
                  : "Ожидание первых замеров…"}
              </div>
            ) : (
              <>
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
                        {sec / 60} мин
                      </button>
                    ))}
                    <button
                      aria-label="Раньше"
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
                      aria-label="Начало видимого интервала"
                      onChange={(e) =>
                        move(fit(v.timeline, Number(e.target.value), span))
                      }
                    />
                    <button
                      aria-label="Позже"
                      disabled={right === newest}
                      onClick={() => move(fit(v.timeline, right, span))}
                    >
                      <ChevronRight />
                    </button>
                    <button
                      aria-label="Уменьшить масштаб"
                      disabled={span >= newest - oldest}
                      onClick={() => scale(2)}
                    >
                      −
                    </button>
                    <button
                      aria-label="Увеличить масштаб"
                      disabled={span <= 2}
                      onClick={() => scale(0.5)}
                    >
                      +
                    </button>
                    <button onClick={() => move([oldest, newest])}>
                      Вся история
                    </button>
                  </div>
                  <Timeline
                    view={v}
                    hold={hold}
                    scale={scale}
                    choose={(a, b) => fetchRows(filter, 0, a, b)}
                  />
                  <div className="tools">
                    <MousePointer2 />
                    <strong>{num(v.duration)} с</strong>
                    <span>
                      CPU в среднем{" "}
                      {v.average == null ? "—" : num(v.average) + "%"}
                    </span>
                    <span>Покрытие {num(v.coverage, 0)}%</span>
                    {v.gaps > 0 && <b>Разрывы · {v.gaps}</b>}
                    <div className="spacer" />
                    <button disabled={peak?.cpu == null} onClick={atPeak}>
                      <ArrowUpRight />К пику CPU
                    </button>
                    <button disabled={!frozen} onClick={full}>
                      <Maximize2 />
                      Весь интервал
                    </button>
                  </div>
                </section>
                <Coverage view={v} />
                <Readings
                  view={v}
                  choose={(a, b) => {
                    hold();
                    fetchRows(filter, 0, a, b);
                  }}
                />
                <details className="runs">
                  <summary>Что видно за выбранный период</summary>
                  {explain(v).map((f) => (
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
                        Показать на графике <ArrowUpRight />
                      </button>
                    </div>
                  ))}
                </details>
                <details className="runs">
                  <summary>
                    Вклад запусков за весь интервал · {v.groups.length}
                  </summary>
                  <div className="groupLine">
                    <b>Запуск</b>
                    <b>Процессов</b>
                    <b>CPU, п. п.</b>
                    <b>Покрытие от</b>
                    <b>Пик частной</b>
                  </div>
                  {v.groups.map((g) => (
                    <div key={g.root ?? "other"} className="groupLine">
                      <strong title={g.root ?? undefined}>
                        {g.label ?? "Без метки"}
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
                    Вклад CPU рассчитан по доступным замерам за весь период.
                    Покрытие указано для участника с наименьшим временем
                    наблюдения. При покрытии ниже 80% сравнение ненадёжно. *
                    Состав менялся. † Доступна только часть данных. Поиск ниже
                    влияет только на строки процессов.
                  </p>
                </details>
                <div className="bar compact">
                  <h2>Процессы</h2>
                  <span className="count" title="Найдено процессов">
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
                    {v.instant ? "За период" : "В точке"}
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
                        Список
                      </>
                    ) : (
                      <>
                        <ListTree />
                        Дерево
                      </>
                    )}
                  </button>
                  <select
                    aria-label="Сортировка процессов по убыванию"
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
                            ? title
                                .replace("Средний ", "")
                                .replace("Пик частной памяти", "Частная память")
                                .replace("Пик рабочего набора", "Рабочий набор")
                            : title}
                        </option>
                      ))}
                  </select>
                  <div className="spacer" />
                  <label className="search">
                    <Search />
                    <input
                      placeholder="Имя, PID или метка"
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
                    В точке · {clock(v.points.find((p) => p.seq === v.to)!)}.
                    Таблица показывает последний замер выделения. Карточка и
                    сводки охватывают весь период.
                  </p>
                )}
                <section className="rows">
                  <div className="row head">
                    <span>Процесс</span>
                    <span>{v.instant ? "CPU" : "CPU ср."}</span>
                    <span>
                      {v.sort === "working"
                        ? v.instant
                          ? "Рабочий набор"
                          : "Пик РН"
                        : v.sort === "read" || v.sort === "write"
                          ? orders[v.sort] + ", МиБ/с"
                          : v.instant
                            ? "Частная"
                            : "Пик частной"}
                    </span>
                    <span>{v.instant ? "Пуск UTC" : "Видно, с"}</span>
                    <span>Состояние</span>
                    <span />
                  </div>
                  {v.rows.map((r) => (
                    <div
                      className="process"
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
                            (r.folded ? "Развернуть " : "Свернуть ") + r.name
                          }
                          onClick={() => toggleBranch(r)}
                        >
                          {r.folded ? <ChevronRight /> : <ChevronDown />}
                        </button>
                      )}
                      <button
                        disabled={selecting}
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
                            title={r.parent ?? "Родитель неизвестен"}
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
                          {v.instant ? startTime(r.started, true) : num(r.seen)}
                        </span>
                        <span className={r.state === "виден" ? "green" : ""}>
                          {r.state}
                        </span>
                        <ChevronRight />
                      </button>
                    </div>
                  ))}
                  {!v.rows.length && (
                    <div className="empty">Нет подходящих процессов</div>
                  )}
                </section>
                <footer>
                  {v.instant
                    ? "Показаны только экземпляры, наблюдавшиеся в выбранной точке."
                    : v.tree
                      ? "Ветви упорядочены по максимальному значению внутри ветви. Серым показаны родители вне выборки."
                      : "По убыванию · " +
                        orders[v.sort] +
                        ". Данные без значения показаны в конце."}{" "}
                  * Ввод-вывод рассчитан по доступным процессам.
                </footer>
              </>
            )}
          </>
        )}
        {tab === 1 && (
          <>
            <div className="bar">
              <h1>Сохранённое</h1>
              <button onClick={() => request("reportOpen")}>
                Просмотреть отчёт…
              </button>
              <button disabled={picked.length !== 2} onClick={() => compare()}>
                Сравнить · {picked.length}/2
              </button>
              <span>
                {count} снимков · {mem(used)} из 512 МиБ
              </span>
              <select
                aria-label="Сортировка библиотеки"
                defaultValue={largest.current ? "size" : "recent"}
                onChange={(e) => {
                  largest.current = e.target.value === "size";
                  void request("list", {
                    search: libraryQuery.current,
                    page: 0,
                  });
                }}
              >
                <option value="recent">Сначала новые</option>
                <option value="size">Сначала крупные</option>
              </select>
              <div className="spacer" />
              <label className="search">
                <Search />
                <input
                  placeholder="Название, метка, заметка"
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
                    ? "Ничего не найдено"
                    : "Сохрани интервал в истории или через меню в трее"}
                </div>
              ) : (
                items.map((x) => (
                  <div className="savedRow" key={x.id}>
                    <input
                      type="checkbox"
                      aria-label={"Сравнить " + x.title}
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
                          {x.auto.reasons}
                          {x.auto.gap ? " · прервано" : ""}
                          {x.auto.kept ? " · оставлен" : ""}
                        </small>
                      )}
                      {x.gaps > 0 && <small>Разрывы · {x.gaps}</small>}
                      <span>{x.time}</span>
                      <div className="spacer" />
                      {x.to - x.from} с<span>{mem(x.bytes)}</span>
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
                      Оставить
                    </button>
                    <button
                      disabled={writing}
                      aria-label={"Свойства " + x.title}
                      onClick={() => {
                        setError("");
                        setEditor(x);
                      }}
                    >
                      <Settings2 />
                      Свойства
                    </button>
                  </div>
                ))
              )}
            </section>
          </>
        )}
        {tab === 2 && s && (
          <>
            <div className="bar">
              <h1>Настройки</h1>
            </div>
            <section className="prefs">
              <div>
                <strong>Запуск при входе в Windows</strong>
                <label>
                  <input
                    type="checkbox"
                    disabled={s.startup == null}
                    checked={!!s.startup}
                    onChange={(e) =>
                      request("startup", { enabled: e.target.checked })
                    }
                  />{" "}
                  В трее без окна
                </label>
              </div>
              <div>
                <span>
                  {s.startup == null
                    ? "Автозапуск недоступен. Проверь, не включён ли он у другой копии Mnemis."
                    : "Сохраняет состояние паузы. Перед переносом приложения выключи автозапуск. Windows может отдельно отключить его в диспетчере задач."}
                </span>
              </div>
              <div>
                <strong>Автоотметки · эксперимент</strong>
                <label>
                  <input
                    type="checkbox"
                    checked={s.health?.automatic.enabled ?? false}
                    onChange={(e) =>
                      request("automatic", { enabled: e.target.checked })
                    }
                  />{" "}
                  Включить
                </label>
              </div>
              <div>
                <span>
                  Сохраняются до 60 секунд до события с момента включения и сам
                  всплеск. CPU ≥ 95% за 10 с, доступно менее 5% RAM и 1 ГиБ за
                  15 с либо commit ≥ 95% за 15 с. До 6 снимков в час с паузой 5
                  минут. Старые автоснимки удаляются при достижении 20 записей,
                  128 МиБ или 7 дней. Нажми «Оставить» в библиотеке для переноса
                  в ручные.
                </span>
              </div>
              {s.health && (
                <div>
                  <span>
                    За сеанс · сохранено {s.health.automatic.saved} · в очереди{" "}
                    {s.health.automatic.pending} · пропущено{" "}
                    {s.health.automatic.suppressed}
                    <br />
                    {s.health.automatic.active &&
                      "Активно · " + s.health.automatic.active + " · "}
                    {s.health.automatic.last}
                  </span>
                </div>
              )}
              <div>
                <strong>Длительность быстрой отметки</strong>
                <select
                  value={s.duration}
                  onChange={(e) =>
                    request("duration", { value: Number(e.target.value) })
                  }
                >
                  {[30, 60, 120].map((v) => (
                    <option key={v} value={v}>
                      {v} секунд
                    </option>
                  ))}
                </select>
              </div>
              <div>
                <strong>Горячая клавиша</strong>
                <select
                  value={s.configuredKey}
                  onChange={(e) =>
                    request("shortcut", { value: Number(e.target.value) })
                  }
                >
                  {[8, 9, 10, 0].map((v) => (
                    <option key={v} value={v}>
                      {v ? "Ctrl + Alt + F" + v : "Отключена"}
                    </option>
                  ))}
                </select>
              </div>
              <div>
                Частота опроса<strong>1 раз в секунду</strong>
              </div>
              <div>
                История в памяти<strong>До 20 минут</strong>
              </div>
              <div>
                Место хранения снимков
                <strong>{"%LOCALAPPDATA%\\Mnemis"}</strong>
              </div>
              <div>
                <span>Удалить историю, снимки, метки, заметки и настройки</span>
                <button
                  disabled={!!s.queued}
                  onClick={() => request("resetPrompt")}
                >
                  Сбросить Mnemis…
                </button>
              </div>
            </section>
            {s.health && (
              <details className="runs" open>
                <summary>Диагностика Mnemis · {s.health.version}</summary>
                <div className="coverageGrid">
                  {[
                    [
                      "Глубина истории",
                      num(s.health.seconds) + " с · " + s.frames + " замеров",
                    ],
                    ["Буфер, оценка", mem(s.health.buffer) + " из 32 МиБ"],
                    ["Частная память регистратора", mem(s.health.private)],
                    [
                      "Очередь снимков",
                      s.queued + " из 3 · " + mem(s.health.queueBytes),
                    ],
                    ["Вытеснено кадров", s.health.evicted],
                    ["Разрывы с начала истории", s.health.gaps],
                    ["Скачки часов", s.health.jumps],
                    ["Неопознанные строки в буфере", s.health.unidentified],
                    ["Неполные опросы в буфере", s.health.incomplete],
                  ].map(([label, value]) => (
                    <div key={label}>
                      <small>{label}</small>
                      <strong>{value}</strong>
                    </div>
                  ))}
                </div>
                <p>
                  Показания памяти относятся к последнему замеру. Окно и
                  WebView2 в них не входят. Для очистки буфера выбери «Очистить
                  живую историю» в трее.
                </p>
              </details>
            )}
            <footer>
              Закрытие окна оставляет регистратор в трее. Для остановки выбери
              «Выйти из Mnemis» в меню значка.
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
              Назад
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
              Далее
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
          submit={(op, fields) => {
            setWriting(true);
            void request(op, { ...fields, page, search: librarySearch });
          }}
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
          aria-label={"Процесс " + detail.name}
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
              aria-label="Закрыть карточку"
              disabled={savingLabel}
              onClick={() => setDetail(undefined)}
            >
              <X />
            </button>
            <h2>{detail.name}</h2>
            <p>
              PID {detail.pid} · {detail.state}
            </p>
            {series ? (
              <ProcessChart
                series={series}
                select={(from, to) => {
                  setDetail(undefined);
                  fetchRows(filter, 0, from, to);
                }}
              />
            ) : (
              !warning && <p>Загружаем график…</p>
            )}
            <section className="labels">
              <b>{detail.label ?? "Без метки"}</b>
              {detail.label &&
                (detail.manual ? (
                  <small>Назван вручную</small>
                ) : (
                  <details>
                    <summary>По дереву процессов</summary>PID{" "}
                    {detail.chain.join(" → ")}
                  </details>
                ))}
              {demo ? (
                <small>Демо · только просмотр</small>
              ) : editing ? (
                <form
                  onSubmit={(e) => {
                    e.preventDefault();
                    label(draft.trim());
                  }}
                >
                  <input
                    aria-label="Метка запуска"
                    placeholder="Например, сборка проекта"
                    autoFocus
                    maxLength={64}
                    value={draft}
                    onChange={(e) => setDraft(e.target.value)}
                  />
                  <small>
                    Потомков за интервал — {detail.descendants}. Общий терминал
                    или IDE может объединять разные задачи. Вложенные метки
                    сохранятся.
                  </small>
                  <small>
                    {item
                      ? "Изменения останутся в этом снимке."
                      : "Метка действует в текущей истории и попадёт в новые снимки."}
                  </small>
                  <button disabled={!draft.trim() || savingLabel} type="submit">
                    Сохранить метку
                  </button>
                  <button
                    type="button"
                    disabled={savingLabel}
                    onClick={() => setEditing(false)}
                  >
                    Отмена
                  </button>
                </form>
              ) : (
                <section>
                  <button
                    disabled={savingLabel || selecting}
                    onClick={() => setEditing(true)}
                  >
                    {detail.manual ? "Изменить метку" : "Назвать запуск"}
                  </button>
                  {detail.manual && (
                    <button
                      disabled={savingLabel || selecting}
                      onClick={() => label(null)}
                    >
                      Снять метку
                    </button>
                  )}
                </section>
              )}
              {warning && <small role="alert">{warning}</small>}
            </section>
            {[
              ["Запущен (UTC)", startTime(detail.started, false)],
              ["Родитель", detail.parent || "Неизвестен"],
              [
                "Замеры от начала интервала",
                detail.first == null
                  ? "—"
                  : num(detail.first) + " – " + num(detail.last) + " с",
              ],
              ["Средний CPU", detail.cpu == null ? "—" : num(detail.cpu) + "%"],
              ["Пик частной памяти", mem(detail.peak)],
              ["Пик рабочего набора", mem(detail.workingPeak)],
              [
                "Замеры памяти",
                detail.samples
                  ? detail.memorySamples + " из " + detail.samples
                  : "—",
              ],
              [
                "Чтение",
                detail.read == null ? "—" : num(detail.read) + " МиБ/с",
              ],
              [
                "Запись",
                detail.write == null ? "—" : num(detail.write) + " МиБ/с",
              ],
              [
                "Покрытие чтения",
                detail.samples && v
                  ? observed(detail.readSeconds, v.duration)
                  : "—",
              ],
              [
                "Покрытие записи",
                detail.samples && v
                  ? observed(detail.writeSeconds, v.duration)
                  : "—",
              ],
              [
                "Покрытие CPU",
                detail.seen == null || !v
                  ? "—"
                  : observed(detail.seen, v.duration),
              ],
            ].map(([l, x]) => (
              <div key={l}>
                {l}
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
