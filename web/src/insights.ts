type Point = {
  seq: number;
  elapsed: number;
  cpu: number | null;
  free: number | null;
  total: number | null;
  commit: number | null;
  gap: boolean;
};
type Input = {
  from: number;
  to: number;
  points: Point[];
  coverage: number | null;
  groups: {
    label: string | null;
    pid: number | null;
    coverage: number;
    partial: boolean;
    contribution: number | null;
  }[];
};
export type Fact = { title: string; limit: string; from: number; to: number };
const n = (x: number) =>
  x.toLocaleString("ru-RU", { maximumFractionDigits: 1 });
export function explain(v: Input): Fact[] {
  const p = v.points.filter((x) => x.seq >= v.from && x.seq <= v.to);
  if (!p.length) return [];
  const facts: Fact[] = [];
  function add(title: string, limit: string, a = 0, b = p.length - 1) {
    facts.push({ title, limit, from: p[a].seq, to: p[b].seq });
  }
  const gaps = p.flatMap((x, i) => (i && x.gap ? [i] : []));
  if (gaps.length) {
    const i = gaps.reduce((a, b) =>
      p[b].elapsed - p[b - 1].elapsed > p[a].elapsed - p[a - 1].elapsed ? b : a,
    );
    add(
      "Разрывов записи — " + gaps.length,
      "Между соседними замерами " +
        n(p[i].elapsed - p[i - 1].elapsed) +
        " с. Что происходило внутри, неизвестно.",
      i - 1,
      i,
    );
  }
  const low = (v.coverage ?? 0) < 80;
  if (low)
    add(
      "Недостаточно данных CPU для сравнения",
      "Покрытие CPU — " +
        n(v.coverage ?? 0) +
        "%. Выбери участок без пропусков.",
    );
  function sustained(
    valid: (x: Point) => boolean,
    seconds: number,
    cpu: boolean,
    title: string,
    limit: string,
  ) {
    let start = -1;
    for (let i = 0; i < p.length; i++) {
      if (p[i].gap) start = -1;
      if (!valid(p[i]) || (cpu && (i === 0 || p[i].gap))) {
        start = -1;
        continue;
      }
      if (start < 0) start = cpu ? i - 1 : i;
      const dt = p[i].elapsed - p[start].elapsed;
      if (dt >= seconds) {
        add(title + " · " + n(dt) + " с", limit, start, i);
        return;
      }
    }
  }
  sustained(
    (x) => x.cpu != null && x.cpu >= 95,
    10,
    true,
    "CPU не ниже 95%",
    "Загрузка всей машины. Дерево охватывает только доступные процессы сеанса.",
  );
  sustained(
    (x) =>
      x.free != null &&
      x.total != null &&
      x.free < 2 ** 30 &&
      x.free < x.total * 0.05,
    15,
    false,
    "Доступно менее 5% RAM и менее 1 ГиБ",
    "Частная память процессов и занятая физическая память измеряются по-разному.",
  );
  sustained(
    (x) => x.commit != null && x.commit >= 95,
    15,
    false,
    "Выделено не менее 95% лимита commit",
    "Лимит учитывает физическую память и файл подкачки.",
  );

  const named = v.groups.filter((g) => g.label);
  if (
    !low &&
    named.length &&
    named.every(
      (g) => g.contribution != null && !g.partial && g.coverage >= 80,
    ) &&
    named[0].contribution! > 0
  ) {
    const best = named[0].contribution!;
    const tied = named.filter(
      (g) => Math.abs(g.contribution! - best) < 0.000001,
    );
    if (tied.length <= 3)
      add(
        "Вклад CPU среди именованных запусков · " + n(best) + " п. п.",
        tied.map((g) => g.label + " (PID " + g.pid + ")").join(", ") +
          ". Измеренный вклад не доказывает причину задержки.",
      );
    else
      add(
        "Одинаковый вклад CPU у " + tied.length + " запусков",
        "По " + n(best) + " п. п. Подробности в таблице вкладов.",
      );
  }
  let peak = -1,
    min = -1;
  p.forEach((x, i) => {
    if (i > 0 && x.cpu != null && !x.gap && (peak < 0 || x.cpu > p[peak].cpu!))
      peak = i;
    if (x.free != null && (min < 0 || x.free < p[min].free!)) min = i;
  });
  if (peak >= 0)
    add(
      "Пиковая загрузка CPU · " + n(p[peak].cpu!) + "%",
      "Пик относится ко всей машине. Задержки сети, драйверов и GPU здесь не измеряются.",
      peak - 1,
      peak,
    );
  if (min >= 0)
    add(
      "Минимум доступной RAM · " + n(p[min].free! / 2 ** 20) + " МиБ",
      "Один замер не позволяет установить причину изменения памяти.",
      min,
      min,
    );
  return facts.slice(0, 3);
}
