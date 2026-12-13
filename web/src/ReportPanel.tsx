import React from "react";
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
const sec = (n: number) =>
  (n / 1000).toLocaleString("ru-RU", { maximumFractionDigits: 3 }) + " с";
const pct = (v: N) =>
  v == null ? "—" : (v / 100).toLocaleString("ru-RU") + "%";
export function ReportPanel({
  data: d,
  request,
  error,
  written,
}: {
  data: Report;
  request: (op: string, fields?: Record<string, unknown>) => unknown;
  error: string;
  written: boolean;
}) {
  const [a, b, c, ram, k] = d.points[d.index];
  const page = (index: number, page = 0) =>
    request("reportPage", { index, page });
  return (
    <main className="report">
      <div className="bar">
        <h1>{d.own ? "Предпросмотр экспорта" : "Внешний отчёт"}</h1>
        <div className="spacer" />
        {d.own ? (
          <button
            className="primary"
            disabled={written}
            onClick={() => request("reportSave")}
          >
            Сохранить JSON…
          </button>
        ) : (
          <button onClick={() => request("reportOpen")}>Открыть другой…</button>
        )}
        <button onClick={() => request("reportClose")}>Закрыть</button>
      </div>
      {error && (
        <div role="alert" className="error">
          {error}
        </div>
      )}
      {written && <p role="status">Файл сохранён на этом компьютере.</p>}
      <section className="compare">
        <p>
          {d.own
            ? "Имена, PID, пути, абсолютное время, названия, заметки и личные метки исключены. Относительное время, дерево и значения нагрузки могут раскрывать особенности работы компьютера."
            : "Только чтение. В библиотеку ничего не добавлено. Номера процессов действуют только внутри файла."}
        </p>
        <strong>
          {sec(d.duration)} · процессов {d.processes} · интервалов{" "}
          {d.points.length} · разрывов {d.gaps.length}
        </strong>
        <svg
          role="img"
          aria-label="CPU по времени, от 0 до 100 процентов"
          viewBox="0 0 1000 110"
          style={{ width: "100%", height: 120, background: "#f3f6fa" }}
          preserveAspectRatio="none"
        >
          {d.gaps.map(([x, y]) => (
            <rect
              key={x}
              x={(x * 1000) / d.duration}
              y={0}
              width={((y - x) * 1000) / d.duration}
              height={110}
              fill="#efd5bc"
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
                stroke={i === d.index ? "#087258" : "#2365be"}
                strokeWidth={4}
              />
            ),
          )}
          <line
            x1={(b * 1000) / d.duration}
            x2={(b * 1000) / d.duration}
            y1={0}
            y2={110}
            stroke="currentColor"
            strokeWidth={2}
          />
        </svg>
        <label>
          Интервал {d.index + 1}
          <input
            type="range"
            min={0}
            max={d.points.length - 1}
            value={d.index}
            onChange={(e) => page(+e.target.value)}
          />
        </label>
        <p>
          {sec(a)} — {sec(b)} · CPU {pct(c)} · доступно{" "}
          {ram == null ? "—" : ram + " МиБ"} · commit {pct(k)}
        </p>
        <details>
          <summary>Отметки и пропуски</summary>
          {d.marks.map(([x, label], i) => (
            <p key={i}>
              {sec(x)} · {label}
            </p>
          ))}
          {d.gaps.map(([x, y, label]) => (
            <p key={x}>
              {sec(x)} — {sec(y)} · {label}
            </p>
          ))}
        </details>
        <div className="readings">
          <table>
            <thead>
              <tr>
                {[
                  "Процесс",
                  "Родитель",
                  "CPU",
                  "Частная, МиБ",
                  "РН, МиБ",
                  "Чтение, КиБ",
                  "Запись, КиБ",
                ].map((x) => (
                  <th key={x}>{x}</th>
                ))}
              </tr>
            </thead>
            <tbody>
              {d.rows.map(([p, row]) => (
                <tr key={p.id}>
                  <th>{p.id}</th>
                  <td>
                    {p.parentId ??
                      (p.relation === "root" ? "Корень" : "Неизвестен")}
                  </td>
                  <td>{pct(row[1])}</td>
                  {row.slice(2).map((v, i) => (
                    <td key={i}>{v ?? "—"}</td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
        <div className="bar">
          <button disabled={!d.page} onClick={() => page(d.index, d.page - 1)}>
            Назад
          </button>
          {d.count} строк · страница {d.page + 1}
          <button
            disabled={100 * (d.page + 1) >= d.count}
            onClick={() => page(d.index, d.page + 1)}
          >
            Дальше
          </button>
        </div>
      </section>
    </main>
  );
}
