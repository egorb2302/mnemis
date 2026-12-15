import { expect, test } from "bun:test";
import {
  conditionValueText,
  draftPreview,
  emptyDraft,
  reasonLabel,
  ruleSummary,
  statusLabel,
  validateDraft,
  validateBasename,
} from "../src/watchUi";

test("rule validation rejects paths, wildcards, bad limits and disappearance fields", () => {
  expect(validateBasename("app.exe")).toBe(true);
  expect(validateBasename("мой процесс.exe")).toBe(true);
  for (const bad of ["C:\\app.exe", "dir/app.exe", "a*.exe", "a?.exe", "a|b.exe", "app[1].exe", ""]) {
    expect(validateBasename(bad)).toBe(false);
  }
  const base = { ...emptyDraft("a".repeat(32)), title: "Watch app", targetName: "app.exe" };
  expect(validateDraft(base)).toBe("");
  expect(validateDraft({ ...base, title: " bad" })).toContain("Title");
  expect(validateDraft({ ...base, threshold: 100 })).toContain("CPU threshold");
  expect(validateDraft({ ...base, threshold: 0 })).toContain("CPU threshold");
  expect(validateDraft({ ...base, durationS: 0 })).toContain("Duration");
  expect(validateDraft({ ...base, beforeS: 61 })).toContain("Before");
  expect(validateDraft({ ...base, afterS: 31 })).toContain("After");
  expect(validateDraft({ ...base, cooldownMin: 4 })).toContain("Cooldown");
  const disappearance = {
    ...base,
    condition: "disappear",
    threshold: null,
  };
  expect(validateDraft(disappearance)).toBe("");
  expect(validateDraft({ ...disappearance, scope: "aggregate" })).toContain(
    "instance semantics",
  );
  expect(validateDraft({ ...disappearance, threshold: 1 })).toContain("no numeric");
  const instance = {
    ...base,
    targetKind: "instance",
    targetName: "12-34",
    targetSession: "a".repeat(32),
  };
  expect(validateDraft(instance)).toBe("");
  expect(validateDraft({ ...instance, scope: "aggregate" })).toContain(
    "aggregate scope",
  );
  expect(validateDraft({ ...instance, targetSession: "" })).toContain("session");
});

test("plain-language previews and rule summaries are deterministic in EN and RU", () => {
  const draft = {
    ...emptyDraft("a".repeat(32)),
    title: "Build watch",
    targetName: "msbuild.exe",
    scope: "tree",
    condition: "memory",
    threshold: 4096,
    durationS: 10,
    beforeS: 30,
    afterS: 10,
    cooldownMin: 5,
  };
  const en = draftPreview(draft, "en");
  expect(en).toContain("Exact executable basename: msbuild.exe");
  expect(en).toContain("private memory above 4,096 MiB");
  expect(en).toContain("for 10 s");
  expect(en).toContain("30 s before");
  expect(en).toContain("10 s after");
  const ru = draftPreview(draft, "ru");
  expect(ru).toContain("msbuild.exe");
  expect(ru).toContain("МиБ");
  const disappear = draftPreview(
    { ...draft, condition: "disappear", scope: "instance", threshold: null },
    "en",
  );
  expect(disappear).toContain("two consecutive complete scans");
  expect(draftPreview({ ...draft, targetName: "" }, "en")).toContain(
    "Choose a target",
  );
  expect(ruleSummary(draft, "en")).toContain("Private memory above 4,096 MiB");
  expect(ruleSummary({ ...draft, condition: "cpu", threshold: 85 }, "en")).toContain(
    "CPU percentage of the whole machine above 85%"
  );
});

test("status, reason and value wording cover every documented state", () => {
  for (const state of [
    "paused",
    "disabled",
    "inactive",
    "collecting",
    "triggered",
    "saving",
    "saved",
    "cooling",
    "insufficient",
    "suppressed",
    "waiting",
  ]) {
    expect(statusLabel({ state }, "en").length).toBeGreaterThan(0);
  }
  expect(statusLabel({ state: "waiting", reason: "WAIT_TARGET" }, "en")).toBe(
    "Waiting for target",
  );
  expect(statusLabel({ state: "inactive", reason: "SESSION_CHANGED" }, "en")).toContain(
    "rebind",
  );
  expect(reasonLabel("COOLDOWN", "en")).toContain("Cooldown");
  expect(reasonLabel("MACHINE_PRIORITY", "en")).toContain("priority");
  expect(reasonLabel("INCOMPLETE_SCAN", "en")).toContain("absence");
  expect(reasonLabel("SOME_UNKNOWN", "en")).toBe("SOME_UNKNOWN");
  expect(conditionValueText("cpu", 86.2, "en")).toBe("86.2%");
  expect(conditionValueText("memory", 6144, "en")).toBe("6,144 MiB");
  expect(conditionValueText("write", 50, "en")).toBe("50 MiB/s");
  expect(conditionValueText("disappear", null, "en")).toBe("—");
});
