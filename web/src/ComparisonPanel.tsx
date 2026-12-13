import React, { useState } from "react";
import { Track, Metric, measures, difference, overlap } from "./compare";
const n = (x: number) =>
  x.toLocaleString("ru-RU", { maximumFractionDigits: 2 });
const fmt = (m: Metric) => (m.value == null ? "—" : n(m.value) + " " + m.unit);
export function Compare({
  pending,
  pair,
  titles,
  select,
  close,
}: {
  pending: boolean;
  pair: Track[];
  titles: string[];
  select: (keys: string[]) => void;
  close: () => void;
}) {
  const [marks, setMarks] = useState(false),
    [range, setRange] = useState<number[]>(),
    [cursor, setCursor] = useState(0);
  const { tracks, left, right } = overlap(pair, marks);
  const [lo, hi] = range ?? [left, right];
  const at = Math.min(hi, Math.max(lo, cursor));
  const [a, b] = tracks.map((t) => measures(t, lo, hi));
  const changed = ["cores", "total"].some(
    (k) =>
      new Set(
        tracks
          .flat()
          .map((p) => p[k as "cores" | "total"])
          .filter((x) => x != null),
      ).size > 1,
  );
  const earliest = Math.min(...tracks.map((t) => t[0].t)),
    latest = Math.max(...tracks.map((t) => t.at(-1)!.t));
  const span = hi - lo;
  return (
    <section className="compare">
      <div className="bar">
        <h2>Сравнение A и B</h2>
        <select
          aria-label="Привязка"
          value={marks ? "mark" : "start"}
          onChange={(e) => {
            setMarks(e.target.value === "mark");
            setRange(undefined);
            setCursor(0);
          }}
        >
          <option value="start">От начала</option>
          <option value="mark" disabled={pair.some((t) => t.marker == null)}>
            От отметки
          </option>
        </select>
        <button onClick={() => setRange(undefined)}>Общий период</button>
        <button onClick={close}>Закрыть</button>
      </div>
      {changed && (
        <p>
          Число логических CPU или объём RAM менялись. Учитывай разницу
          ресурсов.
        </p>
      )}
      {span <= 0 ? (
        <p>Нет общей части. Измени привязку или выбери другие снимки.</p>
      ) : (
        <>
          <div className="twins">
            {tracks.map((points, i) => {
              const x = (t: number) => ((t - lo) * 600) / span;
              const current = points.find((p) => p.t >= at);
              return (
                <div key={i}>
                  <strong>
                    {i ? "B" : "A"} · {titles[i]}
                  </strong>
                  <small>
                    {n(points[0].t)} … {n(points.at(-1)!.t)} с
                  </small>
                  <svg
                    style={{ height: 10 }}
                    viewBox="0 0 600 10"
                    preserveAspectRatio="none"
                    aria-label="Общий интервал на полной шкале"
                  >
                    <rect
                      fill="#bcc8da"
                      x={((points[0].t - earliest) * 600) / (latest - earliest)}
                      width={
                        ((points.at(-1)!.t - points[0].t) * 600) /
                        (latest - earliest)
                      }
                      height="10"
                    />
                    <rect
                      fill="#255da2"
                      x={((lo - earliest) * 600) / (latest - earliest)}
                      width={(span * 600) / (latest - earliest)}
                      height="10"
                    />
                  </svg>
                  <svg
                    viewBox="0 0 600 112"
                    role="img"
                    aria-label="CPU системы, от 0 до 100 процентов"
                    onPointerMove={(e) => {
                      const box = e.currentTarget.getBoundingClientRect();
                      setCursor(
                        lo + ((e.clientX - box.left) * span) / box.width,
                      );
                    }}
                  >
                    {points.map((p, j) =>
                      j > 0 &&
                      !p.gap &&
                      p.cpu != null &&
                      p.t >= lo &&
                      points[j - 1].t <= hi ? (
                        <line
                          key={j}
                          x1={x(points[j - 1].t)}
                          x2={x(p.t)}
                          y1={105 - p.cpu}
                          y2={105 - p.cpu}
                          stroke={i ? "#008269" : "#256aca"}
                          strokeWidth={4}
                        />
                      ) : null,
                    )}
                    <line
                      x1={x(at)}
                      x2={x(at)}
                      y1={0}
                      y2={112}
                      stroke="currentColor"
                      strokeWidth={2}
                    />
                  </svg>
                  <p>
                    CPU ·{" "}
                    {current?.cpu == null || current.gap
                      ? "—"
                      : n(current.cpu) + "%"}
                  </p>
                  <select
                    aria-label={"Процесс " + (i ? "B" : "A")}
                    disabled={pending}
                    value={pair[i].key}
                    onChange={(e) =>
                      select(
                        pair.map((p, j) => (j === i ? e.target.value : p.key)),
                      )
                    }
                  >
                    <option value="">Выбери процесс вручную</option>
                    {pair[i].choices.map(([key, label]) => (
                      <option key={key} value={key}>
                        {label}
                      </option>
                    ))}
                  </select>
                </div>
              );
            })}
          </div>
          <label>
            Курсор · {n(at)} с
            <input
              type="range"
              min={lo}
              max={hi}
              step="any"
              value={at}
              onChange={(e) => setCursor(+e.target.value)}
            />
          </label>
          <label>
            Начало · {n(lo)} с
            <input
              type="range"
              min={left}
              max={right}
              step="any"
              value={lo}
              onChange={(e) =>
                setRange([
                  Math.min(+e.target.value, hi - Math.min(0.1, right - left)),
                  hi,
                ])
              }
            />
          </label>
          <label>
            Конец · {n(hi)} с
            <input
              type="range"
              min={left}
              max={right}
              step="any"
              value={hi}
              onChange={(e) =>
                setRange([
                  lo,
                  Math.max(+e.target.value, lo + Math.min(0.1, right - left)),
                ])
              }
            />
          </label>
          <div className="readings">
            <table>
              <thead>
                <tr>
                  <th>Метрика</th>
                  <th>A</th>
                  <th>B</th>
                  <th>B − A</th>
                </tr>
              </thead>
              <tbody>
                {a.map((m, i) => {
                  const d = difference(m, b[i]);
                  return (
                    <tr key={m.name}>
                      <th>{m.name}</th>
                      <td>{fmt(m)}</td>
                      <td>{fmt(b[i])}</td>
                      <td>
                        {d == null
                          ? "Покрытие ниже 80%"
                          : n(d) + (m.unit === "%" ? " п. п." : " " + m.unit)}
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
          <p>
            Общий интервал без растяжения. Ввод-вывод учитывает известные
            счётчики. Для сравнения процессов выбери оба запуска вручную.
          </p>
        </>
      )}
    </section>
  );
}
