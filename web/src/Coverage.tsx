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
    ? "< 0,01"
    : n.toLocaleString("ru-RU", { maximumFractionDigits: 2 });
export const observed = (n: number, total: number) =>
  seconds(n) + " из " + seconds(total) + " с";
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
    total ? n + " из " + total : "—";
  return (
    <details className="runs">
      <summary>
        Покрытие данных · {d.frames} замеров
        {view.gaps ||
        d.incomplete ||
        d.unidentified ||
        d.partialIo ||
        d.ram < d.frames ||
        d.commit < d.frames ||
        d.io < pairs ||
        (view.coverage ?? 0) < 80
          ? " · Есть ограничения"
          : ""}
      </summary>
      <div className="coverageGrid">
        {[
          ["CPU системы", observed(d.cpuSeconds, view.duration)],
          ["Доступная RAM", counts(d.ram)],
          ["Commit", counts(d.commit)],
          ["Ввод-вывод · пары замеров", counts(d.io, pairs)],
          ["Из них с неполными данными", counts(d.partialIo, d.io)],
          ["Неполные списки процессов", counts(d.incomplete)],
          ["Не удалось различить запуск", d.unidentified],
          ["Ошибки определения сеанса", d.sessionErrors],
          ["Разрывы истории", view.gaps],
        ].map(([label, value]) => (
          <div key={label}>
            <small>{label}</small>
            <strong>{value}</strong>
          </div>
        ))}
      </div>
      <p>
        Память измеряется в отдельных кадрах. Для скорости нужны два соседних
        замера без разрыва. Для CPU учитывается время пересечения с выделением.
        Ошибки считаются при каждом опросе, поэтому один процесс может
        учитываться несколько раз. Прочерк означает, что данных нет.
      </p>
    </details>
  );
}
