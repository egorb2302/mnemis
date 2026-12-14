import React, { useEffect, useMemo, useRef, useState } from "react";
import { createRoot } from "react-dom/client";
import { MAX_BYTES, type Model, type ProcessModel, type RowModel } from "./strict";

type Failure = { code: string; message: string };
type SortKey = "cpu" | "private" | "working" | "id";

const n = (v: number | null, d = 2) =>
  v == null ? "—" : v.toLocaleString("en-US", { maximumFractionDigits: d });
const pct = (v: number | null) =>
  v == null ? "—" : (v / 100).toLocaleString("en-US", { maximumFractionDigits: 2 }) + "%";
const sec = (ms: number) =>
  (ms / 1000).toLocaleString("en-US", { maximumFractionDigits: 3 }) + " s";
const mib = (v: number | null) =>
  v == null ? "—" : v.toLocaleString("en-US") + " MiB";

function Sparkline({
  values,
  color,
  duration,
}: {
  values: [number, number | null][];
  color: string;
  duration: number;
}) {
  const known = values.filter((v): v is [number, number] => v[1] != null);
  const max = Math.max(1, ...known.map((v) => v[1]));
  const segments: string[][] = [];
  let current: string[] = [];
  for (const [t, v] of values) {
    if (v == null) {
      if (current.length) segments.push(current);
      current = [];
      continue;
    }
    current.push(`${(t / duration) * 600},${105 - (v / max) * 95}`);
  }
  if (current.length) segments.push(current);
  return (
    <svg viewBox="0 0 600 112" preserveAspectRatio="none" role="img">
      {segments.map((points, i) => (
        <polyline
          key={i}
          points={points.join(" ")}
          fill="none"
          stroke={color}
          strokeWidth="2"
          vectorEffect="non-scaling-stroke"
        />
      ))}
    </svg>
  );
}

function Timeline({
  model,
  index,
  onIndex,
}: {
  model: Model;
  index: number;
  onIndex: (index: number) => void;
}) {
  const ref = useRef<SVGSVGElement>(null);
  const g = model.gaps;
  const points = model.samples;
  const cpuPoints = points
    .map((s, i) => [i, s] as const)
    .filter(([, s]) => s.cpu != null);
  const paths: string[][] = [];
  let current: string[] = [];
  for (let i = 0; i < points.length; i++) {
    const s = points[i];
    const prev = points[i - 1];
    const broken =
      s.cpu == null || (prev && (prev.cpu == null || prev.b !== s.a));
    if (broken && current.length) {
      paths.push(current);
      current = [];
    }
    if (s.cpu == null) continue;
    const x1 = (s.a / model.duration) * 1000;
    const x2 = (s.b / model.duration) * 1000;
    const y = 170 - (s.cpu / 10000) * 150;
    if (!current.length) current.push(`${x1},${y}`);
    current.push(`${x2},${y}`);
  }
  if (current.length) paths.push(current);
  const marks = model.marks;
  const pick = (clientX: number) => {
    const box = ref.current!.getBoundingClientRect();
    const t = ((clientX - box.left) / box.width) * model.duration;
    let best = 0,
      bestDistance = Infinity;
    for (let i = 0; i < points.length; i++) {
      const s = points[i];
      const distance = t < s.a ? s.a - t : t > s.b ? t - s.b : 0;
      if (distance < bestDistance) {
        bestDistance = distance;
        best = i;
      }
    }
    onIndex(best);
  };
  const s = points[index];
  return (
    <section className="timeline" aria-label="System CPU timeline">
      <svg
        ref={ref}
        viewBox="0 0 1000 190"
        preserveAspectRatio="none"
        role="img"
        aria-label="System CPU over time, 0 to 100 percent"
        tabIndex={0}
        onPointerDown={(e) => pick(e.clientX)}
        onKeyDown={(e) => {
          if (e.key === "ArrowLeft") {
            e.preventDefault();
            onIndex(Math.max(0, index - 1));
          } else if (e.key === "ArrowRight") {
            e.preventDefault();
            onIndex(Math.min(points.length - 1, index + 1));
          } else if (e.key === "Home") {
            e.preventDefault();
            onIndex(0);
          } else if (e.key === "End") {
            e.preventDefault();
            onIndex(points.length - 1);
          }
        }}
      >
        <defs>
          <pattern
            id="gapHatch"
            width="8"
            height="8"
            patternUnits="userSpaceOnUse"
            patternTransform="rotate(45)"
          >
            <line x1="0" y1="0" x2="0" y2="8" stroke="var(--strong)" strokeWidth="2" />
          </pattern>
        </defs>
        {g.map(([a, b]) => (
          <rect
            key={`g-${a}`}
            x={(a / model.duration) * 1000}
            y={0}
            width={((b - a) / model.duration) * 1000}
            height={170}
            fill="url(#gapHatch)"
          />
        ))}
        <line x1="0" x2="1000" y1="170" y2="170" stroke="var(--line)" />
        <line x1="0" x2="1000" y1="95" y2="95" stroke="var(--soft)" />
        {marks.map(([t, kind], i) => (
          <g key={`m-${i}`}>
            <line
              x1={(t / model.duration) * 1000}
              x2={(t / model.duration) * 1000}
              y1={0}
              y2={170}
              stroke="var(--chart)"
              strokeWidth="1"
              strokeDasharray="3 4"
              opacity="0.55"
            />
            <title>{kind} mark at {sec(t)}</title>
          </g>
        ))}
        {paths.map((points, i) => (
          <polyline
            key={i}
            points={points.join(" ")}
            fill="none"
            stroke="var(--chart)"
            strokeWidth="2"
            vectorEffect="non-scaling-stroke"
            strokeLinejoin="round"
          />
        ))}
        <line
          x1={(s.a / model.duration) * 1000}
          x2={(s.a / model.duration) * 1000}
          y1={0}
          y2={170}
          stroke="var(--text)"
          strokeWidth="1.5"
          vectorEffect="non-scaling-stroke"
        />
      </svg>
      <div className="timelineBar">
        <button
          aria-label="Previous interval"
          disabled={index === 0}
          onClick={() => onIndex(index - 1)}
        >
          ←
        </button>
        <input
          aria-label="Selected interval"
          type="range"
          min={0}
          max={points.length - 1}
          value={index}
          onChange={(e) => onIndex(+e.target.value)}
        />
        <button
          aria-label="Next interval"
          disabled={index === points.length - 1}
          onClick={() => onIndex(index + 1)}
        >
          →
        </button>
        <span className="mono">
          {sec(s.a)} — {sec(s.b)}
        </span>
      </div>
    </section>
  );
}

function ProcessInspector({
  model,
  process,
  close,
}: {
  model: Model;
  process: ProcessModel;
  close: () => void;
}) {
  const observed = useMemo(
    () =>
      model.samples.flatMap((s, i) => {
        const row = s.rows.find((r) => r[0] === process.id);
        return row ? [{ i, s, row }] : [];
      }),
    [model, process.id],
  );
  const cpuSeries: [number, number | null][] = model.samples.map((s) => {
    const row = s.rows.find((r) => r[0] === process.id);
    return [s.b, row && row[1] != null ? row[1] / 100 : null];
  });
  const memorySeries: [number, number | null][] = model.samples.map((s) => {
    const row = s.rows.find((r) => r[0] === process.id);
    return [s.b, row ? row[2] : null];
  });
  const peak = (pick: (row: RowModel) => number | null) =>
    observed.reduce<number | null>((best, o) => {
      const v = pick(o.row);
      return v != null && (best == null || v > best) ? v : best;
    }, null);
  const total = (pick: (row: RowModel) => number | null) =>
    observed.reduce((sum, o) => sum + (pick(o.row) ?? 0), 0);
  const label = (r: ProcessModel) =>
    r.relation === "root" ? "Root" : r.relation === "observed" ? "Observed child" : "Unknown relation";
  return (
    <section className="inspector" aria-label="Process inspection">
      <div className="bar">
        <h2>Process {process.id}</h2>
        <span>{label(process)}</span>
        <button onClick={close}>Close process</button>
      </div>
      <div className="pairs">
        <span>Parent <b>{process.parentId ?? "—"}</b></span>
        <span>Children <b>{process.children.length ? process.children.join(", ") : "—"}</b></span>
        <span>Depth <b>{process.depth}</b></span>
        <span>Observed <b>{observed.length} of {model.samples.length} intervals</b></span>
        <span>First seen <b>{observed.length ? sec(observed[0].s.a) : "—"}</b></span>
        <span>Last seen <b>{observed.length ? sec(observed.at(-1)!.s.b) : "—"}</b></span>
        <span>Peak CPU <b>{pct(peak((r) => r[1]))}</b></span>
        <span>Peak private <b>{mib(peak((r) => r[2]))}</b></span>
        <span>Peak working set <b>{mib(peak((r) => r[3]))}</b></span>
        <span>Read total <b>{n(total((r) => r[4]), 0)} KiB</b></span>
        <span>Write total <b>{n(total((r) => r[5]), 0)} KiB</b></span>
      </div>
      <div className="charts">
        <div>
          <small>CPU of process {process.id}</small>
          <Sparkline values={cpuSeries} color="var(--chart)" duration={model.duration} />
        </div>
        <div>
          <small>Private memory, MiB</small>
          <Sparkline values={memorySeries} color="var(--mid)" duration={model.duration} />
        </div>
      </div>
    </section>
  );
}

function App() {
  const [model, setModel] = useState<Model>();
  const [error, setError] = useState<Failure>();
  const [busy, setBusy] = useState(false);
  const [dragging, setDragging] = useState(false);
  const [index, setIndex] = useState(0);
  const [page, setPage] = useState(0);
  const [sort, setSort] = useState<SortKey>("cpu");
  const [selected, setSelected] = useState<number>();
  const worker = useRef<Worker>();
  const workerUrl = useRef<string>();
  const request = useRef(0);
  const input = useRef<HTMLInputElement>(null);

  useEffect(() => {
    const source = document.getElementById("worker-source")!.textContent!;
    workerUrl.current = URL.createObjectURL(
      new Blob([source], { type: "text/javascript" }),
    );
    const w = new Worker(workerUrl.current);
    worker.current = w;
    w.onmessage = (
      event: MessageEvent<
        | { id: number; ok: true; model: Model }
        | { id: number; ok: false; code: string; message: string }
      >,
    ) => {
      const data = event.data;
      if (data.id !== request.current) return;
      setBusy(false);
      if (data.ok) {
        setError(undefined);
        setModel(data.model);
        setIndex(0);
        setSelected(undefined);
        setPage(0);
      } else {
        setModel(undefined);
        setError({ code: data.code, message: data.message });
      }
    };
    w.onerror = () => {
      setBusy(false);
      setError({
        code: "REPORT_INVALID",
        message: "The background worker stopped unexpectedly",
      });
    };
    return () => {
      w.terminate();
      if (workerUrl.current) URL.revokeObjectURL(workerUrl.current);
    };
  }, []);

  async function openFile(file: File) {
    if (busy) return;
    if (file.size > MAX_BYTES) {
      setModel(undefined);
      setError({
        code: "REPORT_TOO_LARGE",
        message: "Report limit exceeded",
      });
      return;
    }
    setBusy(true);
    setError(undefined);
    request.current++;
    const id = request.current;
    try {
      const buffer = await file.arrayBuffer();
      if (id !== request.current) return;
      worker.current!.postMessage({ id, buffer }, [buffer]);
    } catch {
      setBusy(false);
      setError({ code: "REPORT_INVALID", message: "The file could not be read" });
    }
  }

  const sample = model?.samples[index];
  const rows = useMemo(() => {
    if (!sample) return [];
    const sorted = [...sample.rows];
    sorted.sort((a, b) => {
      if (sort === "id") return a[0] - b[0];
      const i = sort === "cpu" ? 1 : sort === "private" ? 2 : 3;
      return (b[i] ?? -1) - (a[i] ?? -1);
    });
    return sorted;
  }, [sample, sort]);
  const pageCount = Math.max(1, Math.ceil(rows.length / 100));
  const shownRows = rows.slice(page * 100, page * 100 + 100);
  const selectedProcess =
    selected != null && model ? model.byId[selected] : undefined;

  const coverage = useMemo(() => {
    if (!model) return undefined;
    let cpu = 0,
      ram = 0,
      commit = 0,
      peakCpu = 0,
      avgCpu = 0,
      avgUs = 0,
      gaps = 0;
    for (const s of model.samples) {
      const dt = s.b - s.a;
      if (s.cpu != null) {
        cpu += dt;
        avgCpu += s.cpu * dt;
        avgUs += dt;
        peakCpu = Math.max(peakCpu, s.cpu);
      }
      if (s.availableMiB != null) ram += dt;
      if (s.commit != null) commit += dt;
    }
    for (const [a, b] of model.gaps) gaps += b - a;
    const p = (us: number) => (us / model.duration) * 100;
    return {
      cpu: p(cpu),
      ram: p(ram),
      commit: p(commit),
      gaps: p(gaps),
      peakCpu: peakCpu / 100,
      avgCpu: avgUs ? avgCpu / avgUs / 100 : null,
    };
  }, [model]);

  return (
    <div
      className={"viewer" + (dragging ? " dragging" : "")}
      onDragOver={(e) => {
        e.preventDefault();
        setDragging(true);
      }}
      onDragLeave={(e) => {
        if (e.currentTarget === e.target) setDragging(false);
      }}
      onDrop={(e) => {
        e.preventDefault();
        setDragging(false);
        const file = e.dataTransfer.files[0];
        if (file) void openFile(file);
      }}
    >
      <header>
        <div className="brand">
          <img className="logo" src="__IRIS__" alt="" />
          Mnemis
        </div>
        <span className="tag">Report viewer</span>
        <div className="spacer" />
        <select defaultValue={document.documentElement.dataset.appearance} data-appearance="" aria-label="Theme"><option value="light">Light</option><option value="dark">Dark</option><option value="system">System</option></select>
        {model && (
          <>
            <button onClick={() => input.current?.click()}>Open another…</button>
            <button onClick={() => { setModel(undefined); setError(undefined); setSelected(undefined); }}>
              Close file
            </button>
          </>
        )}
        <input
          ref={input}
          className="fileInput"
          type="file"
          accept=".json,application/json"
          aria-label="Choose a report file"
          onChange={(e) => {
            const file = e.target.files?.[0];
            e.target.value = "";
            if (file) void openFile(file);
          }}
        />
      </header>

      {!model && (
        <main className="landing">
          <h1>Read a Mnemis report without installing anything</h1>
          <p>
            Open an anonymous report from another computer and see the load,
            gaps, and process tree in one place. Everything happens in this
            browser tab on this computer.
          </p>
          <div className="actions">
            <button className="primary" onClick={() => input.current?.click()}>
              Choose a .json report
            </button>
            <span>or drop a report file here</span>
          </div>
          <ul>
            <li>Files stay on this computer and are never uploaded</li>
            <li>No network requests, analytics, or external scripts and fonts</li>
            <li>Strict validation runs in a background worker before display</li>
            <li>Unknown formats and oversized files are rejected without changes</li>
          </ul>
          {busy && <p role="status">Validating in the background worker…</p>}
          {error && (
            <div className="error" role="alert">
              <strong>{error.code}</strong>
              <p>
                {error.code === "REPORT_NEWER"
                  ? "This report was created by a newer format version. This viewer supports anonymous report version 1. The source file was left unchanged."
                  : error.code === "REPORT_TOO_LARGE"
                    ? "The report exceeds the strict limits: 32 MiB, 1500 intervals, 10000 processes, 500000 process rows, 1500 gaps, 500 marks, or nesting depth 8. The source file was left unchanged."
                    : "The file does not match the anonymous report version 1 contract. It may be truncated, have extra or missing fields, duplicate keys, invalid values, overlapping intervals, or data inside a gap. The source file was left unchanged."}
              </p>
            </div>
          )}
        </main>
      )}

      {model && sample && coverage && (
        <main className="report">
          <div className="bar">
            <h1>External report</h1>
            <span className="mono">
              {sec(model.duration)}
            </span>
            <div className="spacer" />
            <span className="note">
              Read-only · nothing is added to a library
            </span>
          </div>
          <p className="lede">
            Process numbers apply only inside this file. Relative timing, the
            process tree, and resource values can still reveal details about
            the source computer.
          </p>
          <div className="summary">
            <div>
              <small>System CPU peak</small>
              <b>
                {n(coverage.peakCpu)}
                <em>%</em>
              </b>
              <p>average {n(coverage.avgCpu)}%</p>
            </div>
            <div className="pairs">
              <span>Processes <b>{model.processes.length}</b></span>
              <span>Intervals <b>{model.samples.length}</b></span>
              <span>Gaps <b>{model.gaps.length}</b></span>
              <span>Marks <b>{model.marks.length}</b></span>
              <span>CPU coverage <b>{n(coverage.cpu, 0)}%</b></span>
              <span>Available memory coverage <b>{n(coverage.ram, 0)}%</b></span>
              <span>Commit coverage <b>{n(coverage.commit, 0)}%</b></span>
              <span>Gap time <b>{n(coverage.gaps, 0)}%</b></span>
            </div>
          </div>
          <Timeline model={model} index={index} onIndex={(i) => { setIndex(i); setPage(0); }} />
          <section className="details">
            <div>
              <strong>Selected interval {index + 1} of {model.samples.length}</strong>
              <p className="mono">
                CPU {pct(sample.cpu)} · available {sample.availableMiB == null ? "—" : sample.availableMiB.toLocaleString("en-US") + " MiB"} · commit {pct(sample.commit)} · processes {sample.rows.length}
              </p>
            </div>
            <details>
              <summary>Gaps and marks · {model.gaps.length} gaps, {model.marks.length} marks</summary>
              {model.gaps.length === 0 && model.marks.length === 0 && <p>No gaps or marks in this report.</p>}
              {model.gaps.map(([a, b, why]) => (
                <p key={`gap-${a}`} className="mono">
                  Gap {sec(a)} — {sec(b)} · {why}
                </p>
              ))}
              {model.marks.map(([t, kind], i) => (
                <p key={`mark-${i}`} className="mono">
                  Mark {sec(t)} · {kind}
                </p>
              ))}
            </details>
          </section>
          {selectedProcess && (
            <ProcessInspector
              model={model}
              process={selectedProcess}
              close={() => setSelected(undefined)}
            />
          )}
          <div className="bar compact">
            <h2>Processes</h2>
            <span className="count">{sample.rows.length}</span>
            <select
              aria-label="Sort processes"
              value={sort}
              onChange={(e) => { setSort(e.target.value as SortKey); setPage(0); }}
            >
              <option value="cpu">CPU, descending</option>
              <option value="private">Private memory, descending</option>
              <option value="working">Working set, descending</option>
              <option value="id">Process number</option>
            </select>
            <div className="spacer" />
            <span className="note">Select a row to inspect the process</span>
          </div>
          <section className="rows">
            <div className="tableWrap">
              <table>
                <thead>
                  <tr>
                    <th>Process</th>
                    <th>Parent</th>
                    <th>Relation</th>
                    <th>CPU</th>
                    <th>Private, MiB</th>
                    <th>WS, MiB</th>
                    <th>Read, KiB</th>
                    <th>Write, KiB</th>
                  </tr>
                </thead>
                <tbody>
                  {shownRows.map((row) => {
                    const p = model.byId[row[0]];
                    const active = selected === row[0];
                    return (
                      <tr
                        key={row[0]}
                        className={active ? "chosen" : ""}
                        tabIndex={0}
                        onClick={() => setSelected(row[0])}
                        onKeyDown={(e) => {
                          if (e.key === "Enter" || e.key === " ") {
                            e.preventDefault();
                            setSelected(row[0]);
                          }
                        }}
                      >
                        <th>{row[0]}</th>
                        <td>{p.parentId ?? "—"}</td>
                        <td>{p.relation}</td>
                        <td>{pct(row[1])}</td>
                        <td>{row[2] == null ? "—" : row[2]}</td>
                        <td>{row[3] == null ? "—" : row[3]}</td>
                        <td>{row[4] == null ? "—" : row[4]}</td>
                        <td>{row[5] == null ? "—" : row[5]}</td>
                      </tr>
                    );
                  })}
                  {!shownRows.length && (
                    <tr>
                      <td colSpan={8} className="empty">
                        No process rows in this interval
                      </td>
                    </tr>
                  )}
                </tbody>
              </table>
            </div>
            <div className="pager">
              <button
                disabled={page === 0}
                onClick={() => setPage(page - 1)}
              >
                Back
              </button>
              <span className="mono">
                {page * 100 + 1}–{Math.min(rows.length, (page + 1) * 100)} of {rows.length} rows · page {page + 1} of {pageCount}
              </span>
              <button
                disabled={page + 1 >= pageCount}
                onClick={() => setPage(page + 1)}
              >
                Next
              </button>
            </div>
          </section>
          <footer>
            Anonymous report version {model.version} · validated in a background worker · no data leaves this computer
          </footer>
        </main>
      )}
      {busy && model && <div className="busy" role="status">Validating in the background worker…</div>}
      {dragging && <div className="drop">Drop to validate and open</div>}
    </div>
  );
}

createRoot(document.getElementById("root")!).render(<App />);
