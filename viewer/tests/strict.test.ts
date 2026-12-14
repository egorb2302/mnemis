import { expect, test } from "bun:test";
import { parseReport, ReportError } from "../src/strict";

const encoder = new TextEncoder();
const parse = (text: string | object) =>
  parseReport(
    encoder.encode(
      typeof text === "string" ? text : JSON.stringify(text),
    ),
  );
const GOOD =
  '{"format":"mnemis-report","version":1,"durationMs":2000,"processes":[{"id":1,"parentId":null,"relation":"root"}],"samples":[[0,1000,2500,4096,5000,[[1,1250,512,256,1024,0]]],[1000,2000,7500,3900,5300,[[1,5000,610,320,2048,0]]]],"gaps":[],"marks":[[2000,"manual"]]}';

function code(fn: () => unknown) {
  try {
    fn();
  } catch (e) {
    return e instanceof ReportError ? e.code : String(e);
  }
  return "OK";
}

test("valid report builds a model", () => {
  const model = parse(GOOD);
  expect(model.duration).toBe(2000);
  expect(model.samples.length).toBe(2);
  expect(model.samples[1].rows[0][2]).toBe(610);
  expect(model.byId[1].relation).toBe("root");
  expect(model.marks[0]).toEqual([2000, "manual"]);
});

test("strict contract rejects every malformed vector", () => {
  const cases: [string, string, string][] = [
    ["reversed", GOOD.replace('[[0,1000', "[[X").replace("X", "[[1000,2000,7500,3900,5300,[[1,5000,610,320,2048,0]]]],[[0,1000"), "REPORT_INVALID"],
    ["duplicate key", GOOD.replace('"version":1', '"version":1,"version":1'), "REPORT_INVALID"],
    ["newer version", GOOD.replace('"version":1', '"version":2'), "REPORT_NEWER"],
    ["extra field", GOOD.replace('"id":1,"parentId"', '"id":1,"name":"private","parentId"'), "REPORT_INVALID"],
    ["observed with null parent", GOOD.replace("null,\"relation\":\"root\"", "1,\"relation\":\"observed\""), "REPORT_INVALID"],
    ["missing parent", GOOD.replace("null,\"relation\":\"root\"", "2,\"relation\":\"observed\""), "REPORT_INVALID"],
    ["cpu too high", GOOD.replace("2500", "10001"), "REPORT_INVALID"],
    ["negative", GOOD.replace("2500", "-1"), "REPORT_INVALID"],
    ["fraction", GOOD.replace("2500", "1.2"), "REPORT_INVALID"],
    ["overflow", GOOD.replace("4096", "9007199254740992"), "REPORT_INVALID"],
    ["overlap", GOOD.replace("[1000,2000", "[900,2000"), "REPORT_INVALID"],
    ["row tuple length", GOOD.replace("1024,0", "1024,0,1"), "REPORT_INVALID"],
    ["duplicate row id", GOOD.replace("1024,0]", "1024,0],[1,null,null,null,null,null]"), "REPORT_INVALID"],
    ["unknown process", GOOD.replace("[1,1250", "[2,1250"), "REPORT_INVALID"],
    ["unknown mark", GOOD.replace("manual", "private"), "REPORT_INVALID"],
    ["data inside gap", GOOD.replace('"gaps":[]', '"gaps":[[10,100,"pause"]]'), "REPORT_INVALID"],
    ["mark outside", GOOD.replace("[2000,", "[2001,"), "REPORT_INVALID"],
    ["depth too deep", GOOD.replace("null", "[[[[[[[[[0]]]]]]]]]"), "REPORT_TOO_LARGE"],
  ];
  for (const [name, text, expected] of cases) {
    expect([name, code(() => parse(text))]).toEqual([name, expected]);
  }
  expect(code(() => parseReport(new Uint8Array()))).toBe("REPORT_INVALID");
  expect(
    code(() =>
      parse({
        format: "mnemis-report",
        version: 1,
        durationMs: 1501,
        processes: [{ id: 1, parentId: null, relation: "root" }],
        samples: Array.from({ length: 1501 }, (_, i) => [i, i + 1, 100, 1, 100, []]),
        gaps: [],
        marks: [],
      }),
    ),
  ).toBe("REPORT_TOO_LARGE");
  expect(code(() => parseReport(new Uint8Array(33 * 1024 * 1024)))).toBe(
    "REPORT_TOO_LARGE",
  );
});

test("cycles and mismatched intervals are rejected", () => {
  const cycle = {
    format: "mnemis-report",
    version: 1,
    durationMs: 1000,
    processes: [
      { id: 1, parentId: 2, relation: "observed" },
      { id: 2, parentId: 1, relation: "observed" },
    ],
    samples: [[0, 1000, 100, 100, 100, []]],
    gaps: [],
    marks: [],
  };
  expect(code(() => parse(cycle))).toBe("REPORT_INVALID");
  expect(
    code(() =>
      parse({
        format: "mnemis-report",
        version: 1,
        durationMs: 1000,
        processes: [],
        samples: [[0, 500, 100, null, null, []]],
        gaps: [],
        marks: [],
      }),
    ),
  ).toBe("REPORT_INVALID");
});
