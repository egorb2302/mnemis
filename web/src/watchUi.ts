import { formatNumber, translate, unit, type Lang } from "./i18n";

export type WatchRuleStatus = {
  state: string;
  reason?: string | null;
  value?: number | null;
  onsetAgoMs?: number | null;
  lastEvaluationAgoMs?: number | null;
  nextEligibleInMs?: number | null;
  coverageLimited?: boolean;
};
export type RuleDraft = {
  title: string;
  enabled: boolean;
  targetKind: string;
  targetName: string;
  targetSession: string;
  scope: string;
  condition: string;
  threshold: number | null;
  durationS: number;
  beforeS: number;
  afterS: number;
  cooldownMin: number;
  notify: boolean;
};
export type WatchRule = RuleDraft & {
  id: string;
  revision: number;
  version: number;
  status?: WatchRuleStatus;
};
export type WatchPreset = {
  key: string;
  title: string;
  draft: RuleDraft;
  requiresTarget?: boolean;
};
export type WatchEvent = {
  ruleId?: string;
  ruleRevision?: number;
  ruleTitle: string;
  metric: string;
  scope: string;
  threshold?: number | null;
  value?: number | null;
  onsetOffsetMs?: number | null;
  detectionOffsetMs: number;
  lastSeenOffsetMs?: number | null;
  firstMissingOffsetMs?: number | null;
  shortened?: boolean;
  coalesced?: boolean;
  interrupted?: boolean;
  truncated?: boolean;
  targetName?: string | null;
  targetKey?: string | null;
  snapshotId?: string;
  ordinal?: number;
  time?: string;
  title?: string;
  captured?: number;
  jumpFrom?: number;
  jumpTo?: number;
  jumpStartMs?: number;
  jumpEndMs?: number;
};
export type WatchData = {
  degraded: boolean;
  error?: string | null;
  config: { enabled: boolean; revision: number };
  rules: WatchRule[];
  presets: WatchPreset[];
  events: WatchEvent[];
  session?: string;
};

export const emptyDraft = (session = ""): RuleDraft => ({
  title: "",
  enabled: false,
  targetKind: "basename",
  targetName: "",
  targetSession: "",
  scope: "instance",
  condition: "cpu",
  threshold: 50,
  durationS: 5,
  beforeS: 30,
  afterS: 10,
  cooldownMin: 5,
  notify: false,
});

export function draftFromRule(rule: WatchRule): RuleDraft {
  return {
    title: rule.title,
    enabled: rule.enabled,
    targetKind: rule.targetKind,
    targetName: rule.targetName,
    targetSession: rule.targetSession,
    scope: rule.scope,
    condition: rule.condition,
    threshold: rule.threshold,
    durationS: rule.durationS,
    beforeS: rule.beforeS,
    afterS: rule.afterS,
    cooldownMin: rule.cooldownMin,
    notify: rule.notify,
  };
}

export function validateBasename(name: string): boolean {
  if (!name || name.trim() !== name || name.length > 255) return false;
  for (const ch of name) {
    const code = ch.codePointAt(0)!;
    if (code < 32 || code === 127) return false;
    if ('/\\:*?"<>|^$+()[]{};`'.includes(ch)) return false;
  }
  return true;
}

export function validateDraft(draft: RuleDraft): string {
  if (
    !draft.title.trim() ||
    draft.title.trim() !== draft.title ||
    [...draft.title].length > 64 ||
    [...draft.title].some((c) => c.charCodeAt(0) < 32)
  )
    return "Title must contain 1 to 64 trimmed characters without controls";
  if (!["basename", "instance"].includes(draft.targetKind))
    return "Choose a target";
  if (draft.targetKind === "basename") {
    if (!validateBasename(draft.targetName))
      return "Target must be an exact executable basename without paths, wildcards or expressions";
  } else {
    const match = /^(\d+)-(\d+)$/.exec(draft.targetName);
    if (!match || Number(match[1]) === 0 || Number(match[2]) === 0)
      return "Choose a currently observed process instance";
    if (!/^[0-9a-fA-F]{32}$/.test(draft.targetSession))
      return "The instance needs the current recorder session";
  }
  if (!["instance", "aggregate", "tree"].includes(draft.scope))
    return "Choose a scope";
  if (draft.targetKind === "instance" && draft.scope === "aggregate")
    return "A specific instance cannot use the aggregate scope";
  if (!["cpu", "memory", "write", "disappear"].includes(draft.condition))
    return "Choose a condition";
  if (draft.condition === "disappear") {
    if (draft.scope !== "instance")
      return "Disappearance requires instance semantics";
    if (draft.threshold != null)
      return "Disappearance has no numeric threshold";
  } else {
    if (
      draft.threshold == null ||
      !Number.isInteger(draft.threshold) ||
      draft.threshold < 1
    )
      return draft.condition === "cpu"
        ? "CPU threshold must be 1 to 99 percent"
        : draft.condition === "memory"
          ? "Memory threshold must be 1 to 1048576 MiB"
          : "Write threshold must be 1 to 1048576 MiB/s";
    if (draft.condition === "cpu" && draft.threshold > 99)
      return "CPU threshold must be 1 to 99 percent";
    if (
      (draft.condition === "memory" || draft.condition === "write") &&
      draft.threshold > 1048576
    )
      return draft.condition === "memory"
        ? "Memory threshold must be 1 to 1048576 MiB"
        : "Write threshold must be 1 to 1048576 MiB/s";
  }
  if (
    !Number.isInteger(draft.durationS) ||
    draft.durationS < 1 ||
    draft.durationS > 60
  )
    return "Duration must be 1 to 60 seconds";
  if (!Number.isInteger(draft.beforeS) || draft.beforeS < 0 || draft.beforeS > 60)
    return "Before must be 0 to 60 seconds";
  if (!Number.isInteger(draft.afterS) || draft.afterS < 0 || draft.afterS > 30)
    return "After must be 0 to 30 seconds";
  if (
    !Number.isInteger(draft.cooldownMin) ||
    draft.cooldownMin < 5 ||
    draft.cooldownMin > 1440
  )
    return "Cooldown must be 5 to 1440 minutes";
  return "";
}

export function conditionLabel(condition: string, lang: Lang) {
  const mapping: Record<string, string> = {
    cpu: "CPU percentage of the whole machine",
    memory: "Private memory",
    write: "Observed write rate",
    disappear: "Observed disappearance",
  };
  return translate(lang, mapping[condition] ?? condition);
}
export function scopeLabel(scope: string, lang: Lang) {
  const mapping: Record<string, string> = {
    instance: "Each matching instance independently",
    aggregate: "Aggregate matching instances",
    tree: "Matching roots and verified descendants",
  };
  return translate(lang, mapping[scope] ?? scope);
}
export function targetLabel(rule: RuleDraft, lang: Lang) {
  if (rule.targetKind === "instance")
    return translate(lang, "Instance {key}", { key: rule.targetName || "—" });
  return translate(lang, "Exact executable basename: {name}", {
    name: rule.targetName || "—",
  });
}
export function thresholdText(draft: RuleDraft, lang: Lang) {
  if (draft.condition === "disappear" || draft.threshold == null) return "";
  const n = formatNumber(lang, draft.threshold, 0);
  if (draft.condition === "cpu") return n + "%";
  if (draft.condition === "memory") return n + " " + unit(lang, "MiB");
  return n + " " + unit(lang, "MiB") + "/" + unit(lang, "s");
}

export function draftPreview(draft: RuleDraft, lang: Lang) {
  const t = (text: string, vars?: Record<string, string | number>) =>
    translate(lang, text, vars);
  if (
    (draft.targetKind === "basename" && !draft.targetName.trim()) ||
    (draft.targetKind === "instance" && !draft.targetName.trim())
  ) {
    return t("Choose a target to preview this rule.");
  }
  const target = targetLabel(draft, lang);
  const scope = scopeLabel(draft.scope, lang);
  const duration = t("{n} s", { n: draft.durationS });
  if (draft.condition === "disappear") {
    return t(
      "Watch {target} ({scope}). Trigger once when the instance is no longer observed in two consecutive complete scans, keeping {before} s before and {after} s after detection. Then wait {cooldown} min before another capture.",
      {
        target,
        scope,
        before: draft.beforeS,
        after: draft.afterS,
        cooldown: draft.cooldownMin,
      },
    );
  }
  const condition =
    draft.condition === "cpu"
      ? t("CPU above {threshold}", { threshold: thresholdText(draft, lang) })
      : draft.condition === "memory"
        ? t("private memory above {threshold}", {
            threshold: thresholdText(draft, lang),
          })
        : t("observed write rate above {threshold}", {
            threshold: thresholdText(draft, lang),
          });
  return t(
    "Watch {target} ({scope}). Trigger once when {condition} for {duration}, keeping {before} s before and {after} s after detection. Then wait {cooldown} min before another capture.",
    {
      target,
      scope,
      condition,
      duration,
      before: draft.beforeS,
      after: draft.afterS,
      cooldown: draft.cooldownMin,
    },
  );
}

export function statusLabel(status: WatchRuleStatus | undefined, lang: Lang) {
  const t = (text: string) => translate(lang, text);
  if (!status) return t("Waiting for target");
  switch (status.state) {
    case "paused":
      return t("Paused");
    case "disabled":
      return t("Disabled");
    case "inactive":
      return t("Inactive · rebind required");
    case "collecting":
      return t("Collecting");
    case "triggered":
      return t("Triggered");
    case "saving":
      return t("Saving");
    case "saved":
      return t("Saved");
    case "cooling":
      return t("Cooling down");
    case "insufficient":
      return t("Insufficient data");
    case "suppressed":
      return t("Suppressed");
    case "waiting":
      return status.reason === "WAIT_TARGET"
        ? t("Waiting for target")
        : t("Waiting");
    default:
      return t("Waiting");
  }
}

export function reasonLabel(reason: string | null | undefined, lang: Lang) {
  if (!reason) return "";
  const mapping: Record<string, string> = {
    GLOBAL_OFF: "Process Watch is off globally",
    DISABLED: "Rule is disabled",
    SESSION_CHANGED: "Recorder restarted; choose a current instance to rebind",
    WAIT_TARGET: "Target has not been observed yet",
    BELOW_THRESHOLD: "Observed value is at or below the threshold",
    REARM_WAIT: "Waiting for five uninterrupted seconds below the threshold",
    COOLDOWN: "Cooldown is active",
    EPISODE: "Threshold duration was reached",
    SAVING: "Saving the captured context",
    OBSERVED: "Instance is currently observed",
    MISSING_ONCE: "One complete scan without the instance",
    ABSENT: "Not observed in the latest complete scan",
    BELOW_FENCE: "Waiting for the activation fence",
    INCOMPLETE_SCAN: "Enumeration was incomplete; absence is unproven",
    INCOMPLETE_ENUMERATION: "Process enumeration is incomplete",
    MEMBERSHIP_CHANGE: "Matched membership changed; streak reset",
    MISSING_COUNTERS: "Required counters are unavailable",
    COUNTER_RESET: "Counter reset; pairing is invalid",
    CORES_CHANGED: "Logical CPU count changed; pairing is invalid",
    NO_PAIR: "No valid adjacent sample pair",
    STATE_LIMIT: "Instance state limit reached; tracking suppressed",
    LIMIT: "Shared automatic capture limit reached",
    QUEUE_FULL: "Watch capture queue is full",
    STORE_FULL: "Automatic storage budget is full",
    WRITE_ERROR: "Watch snapshot could not be written",
    MACHINE_PRIORITY: "An automatic machine capture took priority",
    INCOMPATIBLE_WINDOW: "Context window was incompatible with the pending capture",
    HISTORY_EVICTED: "History was evicted before the capture could be frozen",
    CANCELLED: "Uncommitted capture was cancelled",
    CONFIG_CHANGED: "Rule changed while a capture was pending",
  };
  const text = mapping[reason];
  return text ? translate(lang, text) : reason;
}

export function conditionValueText(
  condition: string,
  value: number | null | undefined,
  lang: Lang,
) {
  if (value == null) return "—";
  if (condition === "cpu") return formatNumber(lang, value, 1) + "%";
  if (condition === "memory")
    return formatNumber(lang, value, 0) + " " + unit(lang, "MiB");
  if (condition === "write")
    return (
      formatNumber(lang, value, 1) + " " + unit(lang, "MiB") + "/" + unit(lang, "s")
    );
  return formatNumber(lang, value, 1);
}

export function ruleSummary(rule: RuleDraft, lang: Lang) {
  const t = (text: string, vars?: Record<string, string | number>) =>
    translate(lang, text, vars);
  const scope = scopeLabel(rule.scope, lang);
  const condition =
    rule.condition === "disappear"
      ? t("no longer observed in two complete scans")
      : t("{condition} above {threshold} for {duration} s", {
          condition: conditionLabel(rule.condition, lang),
          threshold: thresholdText(rule, lang),
          duration: rule.durationS,
        });
  return t("{target} · {scope} · {condition}", {
    target: targetLabel(rule, lang),
    scope,
    condition,
  });
}
