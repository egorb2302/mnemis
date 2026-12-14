export const MAX_BYTES = 32 << 20;
export const SAFE = 9007199254740991;

export type ReportCode = "REPORT_INVALID" | "REPORT_TOO_LARGE" | "REPORT_NEWER";

export class ReportError extends Error {
  code: ReportCode;
  constructor(code: ReportCode, message: string) {
    super(message);
    this.name = "ReportError";
    this.code = code;
  }
}

export type ProcessModel = {
  id: number;
  parentId: number | null;
  relation: "root" | "observed" | "unknown";
  children: number[];
  depth: number;
};

export type RowModel = [
  id: number,
  cpu: number | null,
  privateMiB: number | null,
  workingMiB: number | null,
  readKiB: number | null,
  writeKiB: number | null,
];

export type SampleModel = {
  a: number;
  b: number;
  cpu: number | null;
  availableMiB: number | null;
  commit: number | null;
  rows: RowModel[];
};

export type Model = {
  version: number;
  duration: number;
  processes: ProcessModel[];
  byId: Record<number, ProcessModel>;
  samples: SampleModel[];
  gaps: [number, number, string][];
  marks: [number, string][];
};

const invalid = (message = "Invalid report format") =>
  new ReportError("REPORT_INVALID", message);
const tooLarge = () =>
  new ReportError("REPORT_TOO_LARGE", "Report limit exceeded");
const newer = () =>
  new ReportError("REPORT_NEWER", "A newer Mnemis version is required");

function asciiSpace(c: number) {
  return c === 0x20 || c === 0x09 || c === 0x0a || c === 0x0d;
}

function preflight(bytes: Uint8Array) {
  if (bytes.length > MAX_BYTES) throw tooLarge();
  let depth = 0,
    quoted = false,
    escape = false,
    rows = 0,
    tuples = 0,
    objects = 0;
  for (const c of bytes) {
    if (quoted) {
      if (escape) escape = false;
      else if (c === 0x5c) escape = true;
      else if (c === 0x22) quoted = false;
      continue;
    }
    if (c === 0x22) quoted = true;
    else if (c === 0x5b || c === 0x7b) {
      depth++;
      if (depth > 8) throw tooLarge();
      if (depth === 5 && c === 0x5b) rows++;
      if (depth === 3) {
        if (c === 0x5b) tuples++;
        else objects++;
      }
      if (rows > 500000 || tuples > 3500 || objects > 10000)
        throw tooLarge();
    } else if (c === 0x5d || c === 0x7d) {
      depth--;
      if (depth < 0) throw invalid();
    }
  }
  let first = 0;
  while (first < bytes.length && asciiSpace(bytes[first])) first++;
  if (depth !== 0 || quoted || bytes[first] !== 0x7b) throw invalid();
}

class Parser {
  private i = 0;
  private readonly text: string;
  constructor(text: string) {
    this.text = text;
  }
  private ws() {
    while (this.i < this.text.length && /[\x20\x09\x0a\x0d]/.test(this.text[this.i]))
      this.i++;
  }
  parse() {
    this.ws();
    const value = this.value();
    this.ws();
    if (this.i !== this.text.length) throw invalid();
    return value;
  }
  private value(): unknown {
    this.ws();
    const c = this.text[this.i];
    if (c === "{") return this.object();
    if (c === "[") return this.array();
    if (c === '"') return this.string();
    if (c === "t") return this.literal("true", true);
    if (c === "f") return this.literal("false", false);
    if (c === "n") return this.literal("null", null);
    if (c !== undefined && c >= "0" && c <= "9") return this.integer();
    throw invalid();
  }
  private literal(word: string, value: unknown) {
    if (this.text.slice(this.i, this.i + word.length) !== word)
      throw invalid();
    this.i += word.length;
    return value;
  }
  private integer() {
    const start = this.i;
    if (this.text[this.i] === "0") {
      this.i++;
      if (/[0-9]/.test(this.text[this.i] ?? "")) throw invalid();
    } else {
      while (/[0-9]/.test(this.text[this.i] ?? "")) this.i++;
    }
    const next = this.text[this.i] ?? "";
    if (next === "." || next === "e" || next === "E" || next === "-")
      throw invalid();
    const n = Number(this.text.slice(start, this.i));
    if (!Number.isSafeInteger(n) || n < 0 || n > SAFE) throw invalid();
    return n;
  }
  private string() {
    this.i++;
    let out = "";
    while (this.i < this.text.length) {
      const c = this.text[this.i++];
      if (c === '"') return out;
      if (c === "\\") {
        const e = this.text[this.i++];
        if (e === '"' || e === "\\" || e === "/") out += e;
        else if (e === "b") out += "\b";
        else if (e === "f") out += "\f";
        else if (e === "n") out += "\n";
        else if (e === "r") out += "\r";
        else if (e === "t") out += "\t";
        else if (e === "u") {
          const hex = this.text.slice(this.i, this.i + 4);
          if (!/^[0-9a-fA-F]{4}$/.test(hex)) throw invalid();
          out += String.fromCharCode(parseInt(hex, 16));
          this.i += 4;
        } else throw invalid();
      } else {
        if (c.charCodeAt(0) < 0x20) throw invalid();
        out += c;
      }
    }
    throw invalid();
  }
  private array(): unknown[] {
    this.i++;
    const out: unknown[] = [];
    this.ws();
    if (this.text[this.i] === "]") {
      this.i++;
      return out;
    }
    for (;;) {
      out.push(this.value());
      this.ws();
      const c = this.text[this.i++];
      if (c === "]") return out;
      if (c !== ",") throw invalid();
    }
  }
  private object(): Record<string, unknown> {
    this.i++;
    const out: Record<string, unknown> = Object.create(null);
    this.ws();
    if (this.text[this.i] === "}") {
      this.i++;
      return out;
    }
    for (;;) {
      this.ws();
      if (this.text[this.i] !== '"') throw invalid();
      const key = this.string();
      if (Object.prototype.hasOwnProperty.call(out, key))
        throw invalid("Duplicate key");
      this.ws();
      if (this.text[this.i++] !== ":") throw invalid();
      out[key] = this.value();
      this.ws();
      const c = this.text[this.i++];
      if (c === "}") return out;
      if (c !== ",") throw invalid();
    }
  }
}

function obj(value: unknown, keys: string[]) {
  if (typeof value !== "object" || value === null || Array.isArray(value))
    throw invalid();
  const o = value as Record<string, unknown>;
  const own = Object.keys(o);
  if (own.length !== keys.length || own.some((k) => !keys.includes(k)))
    throw invalid();
  return o;
}
function arr(value: unknown, length?: number) {
  if (!Array.isArray(value)) throw invalid();
  if (length !== undefined && value.length !== length) throw invalid();
  return value;
}
function str(value: unknown) {
  if (typeof value !== "string") throw invalid();
  return value;
}
function int(value: unknown): number {
  if (typeof value !== "number" || !Number.isSafeInteger(value) || value < 0)
    throw invalid();
  return value;
}
function optInt(value: unknown): number | null {
  return value === null ? null : int(value);
}

export function validateReport(raw: unknown): Model {
  const top = obj(raw, [
    "format",
    "version",
    "durationMs",
    "processes",
    "samples",
    "gaps",
    "marks",
  ]);
  if (str(top.format) !== "mnemis-report") throw invalid();
  const version = int(top.version);
  if (version > 1) throw newer();
  if (version !== 1) throw invalid();
  const duration = int(top.durationMs);
  if (duration < 1 || duration > 1_200_000) throw invalid();
  const rawProcesses = arr(top.processes);
  const rawSamples = arr(top.samples);
  const rawGaps = arr(top.gaps);
  const rawMarks = arr(top.marks);
  if (
    rawSamples.length === 0 ||
    rawSamples.length > 1500 ||
    rawGaps.length > 1500 ||
    rawMarks.length > 500 ||
    rawProcesses.length > 10000
  )
    throw tooLarge();
  const processes: ProcessModel[] = [];
  const byId: Record<number, ProcessModel> = Object.create(null);
  for (const item of rawProcesses) {
    const p = obj(item, ["id", "parentId", "relation"]);
    const id = int(p.id);
    if (id <= 0 || byId[id]) throw invalid();
    const parentId = optInt(p.parentId);
    const relation = str(p.relation);
    if (!["root", "observed", "unknown"].includes(relation)) throw invalid();
    if (
      (relation === "observed" && parentId === null) ||
      (relation !== "observed" && parentId !== null)
    )
      throw invalid();
    const model: ProcessModel = {
      id,
      parentId,
      relation: relation as ProcessModel["relation"],
      children: [],
      depth: 0,
    };
    processes.push(model);
    byId[id] = model;
  }
  for (const p of processes) {
    if (p.parentId !== null) {
      const parent = byId[p.parentId];
      if (!parent) throw invalid();
      parent.children.push(p.id);
    }
  }
  for (const p of processes) {
    const path = new Set<number>();
    let current: ProcessModel | undefined = p;
    let depth = 0;
    while (current) {
      if (path.has(current.id)) throw invalid();
      path.add(current.id);
      current =
        current.parentId === null ? undefined : byId[current.parentId];
      if (current) depth++;
    }
    p.depth = depth;
  }
  const samples: SampleModel[] = [];
  let rowCount = 0;
  let prevStart = -1;
  for (const item of rawSamples) {
    const s = arr(item, 6);
    const a = int(s[0]);
    const b = int(s[1]);
    if (a <= prevStart) throw invalid();
    prevStart = a;
    const cpu = optInt(s[2]);
    const available = optInt(s[3]);
    const commit = optInt(s[4]);
    if ((cpu ?? 0) > 10000 || (commit ?? 0) > 10000) throw invalid();
    const rawRows = arr(s[5]);
    rowCount += rawRows.length;
    if (rowCount > 500000) throw tooLarge();
    const seen = new Set<number>();
    const rows: RowModel[] = [];
    for (const item of rawRows) {
      const r = arr(item, 6);
      const id = int(r[0]);
      if (!byId[id] || seen.has(id)) throw invalid();
      seen.add(id);
      const rc = optInt(r[1]);
      if ((rc ?? 0) > 10000) throw invalid();
      const row: RowModel = [
        id,
        rc,
        optInt(r[2]),
        optInt(r[3]),
        optInt(r[4]),
        optInt(r[5]),
      ];
      rows.push(row);
    }
    samples.push({
      a,
      b,
      cpu,
      availableMiB: available,
      commit,
      rows,
    });
  }
  const gaps: [number, number, string][] = [];
  let prevGap = -1;
  for (const item of rawGaps) {
    const g = arr(item, 3);
    const a = int(g[0]);
    const b = int(g[1]);
    if (a <= prevGap) throw invalid();
    prevGap = a;
    const why = str(g[2]);
    if (!["pause", "sleep", "missed", "unavailable"].includes(why))
      throw invalid();
    gaps.push([a, b, why]);
  }
  const intervals: [number, number][] = [
    ...samples.map((s): [number, number] => [s.a, s.b]),
    ...gaps.map((g): [number, number] => [g[0], g[1]]),
  ];
  intervals.sort((x, y) => x[0] - y[0]);
  let end = 0;
  for (const [a, b] of intervals) {
    if (a !== end || a >= b || b > duration) throw invalid();
    end = b;
  }
  if (end !== duration) throw invalid();
  const marks: [number, string][] = [];
  for (const item of rawMarks) {
    const m = arr(item, 2);
    const t = int(m[0]);
    const kind = str(m[1]);
    if (
      t > duration ||
      !["manual", "cpu", "memory", "commit"].includes(kind)
    )
      throw invalid();
    marks.push([t, kind]);
  }
  return { version, duration, processes, byId, samples, gaps, marks };
}

export function parseReport(bytes: Uint8Array): Model {
  preflight(bytes);
  let text: string;
  try {
    text = new TextDecoder("utf-8", { fatal: true }).decode(bytes);
  } catch {
    throw invalid("Invalid UTF-8");
  }
  let raw: unknown;
  try {
    raw = new Parser(text).parse();
  } catch (e) {
    if (e instanceof ReportError) throw e;
    throw invalid();
  }
  return validateReport(raw);
}
