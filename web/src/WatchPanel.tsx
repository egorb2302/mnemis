import React, { useEffect, useState } from "react";
import { formatNumber, translate, type Lang } from "./i18n";
import {
  conditionLabel,
  conditionValueText,
  draftFromRule,
  draftPreview,
  emptyDraft,
  reasonLabel,
  ruleSummary,
  scopeLabel,
  statusLabel,
  validateDraft,
  type RuleDraft,
  type WatchData,
  type WatchEvent,
  type WatchRule,
} from "./watchUi";

type Observed = { key: string; label: string };

export function WatchPanel({
  data,
  loading,
  error,
  session,
  paused,
  lang,
  observed,
  prefill,
  onPrefillConsumed,
  onOp,
  onOpenSnapshot,
}: {
  data?: WatchData;
  loading: boolean;
  error: string;
  session: string;
  paused: boolean;
  lang: Lang;
  observed: Observed[];
  prefill?: { id: number; draft: RuleDraft };
  onPrefillConsumed: () => void;
  onOp: (op: string, fields: Record<string, unknown>) => Promise<boolean>;
  onOpenSnapshot: (event: WatchEvent) => void;
}) {
  const t = (text: string, vars?: Record<string, string | number>) =>
    translate(lang, text, vars);
  const [formOpen, setFormOpen] = useState(false);
  const [editing, setEditing] = useState<WatchRule>();
  const [draft, setDraft] = useState<RuleDraft>(emptyDraft());
  const [formError, setFormError] = useState("");
  const [confirmDelete, setConfirmDelete] = useState<WatchRule>();
  const [presetKey, setPresetKey] = useState("");
  const [saving, setSaving] = useState(false);
  const [configDraft, setConfigDraft] = useState<boolean>();
  useEffect(() => {
    setConfigDraft(undefined);
  }, [data?.config.enabled, data?.config.revision]);
  const degraded = !!data?.degraded;
  const busy = loading || saving || !data || degraded;
  const effectiveSession = session || data?.session || "";

  useEffect(() => {
    if (!prefill) return;
    setEditing(undefined);
    setPresetKey("");
    setFormOpen(true);
    setFormError("");
    setDraft({ ...emptyDraft(effectiveSession), ...prefill.draft });
    onPrefillConsumed();
  }, [prefill]);

  function openNew() {
    setEditing(undefined);
    setPresetKey("");
    setFormError("");
    setDraft({ ...emptyDraft(effectiveSession), targetKind: "basename" });
    setFormOpen(true);
  }
  function openPreset(presetKeyValue: string) {
    const preset = data?.presets.find((p) => p.key === presetKeyValue);
    if (!preset) return;
    setEditing(undefined);
    setPresetKey(presetKeyValue);
    setFormError("");
    const base = emptyDraft(effectiveSession);
    const merged: RuleDraft = { ...base, ...preset.draft, enabled: false };
    if (merged.targetKind === "instance") {
      merged.targetSession = effectiveSession;
      if (!merged.targetName && observed.length)
        merged.targetName = observed[0].key;
    }
    setDraft(merged);
    setFormOpen(true);
  }
  function openEdit(rule: WatchRule) {
    setEditing(rule);
    setPresetKey("");
    setFormError("");
    setDraft(draftFromRule(rule));
    setFormOpen(true);
  }
  async function saveForm() {
    if (saving || busy && !data) return;
    const problem = validateDraft(draft);
    if (problem) {
      setFormError(translate(lang, problem));
      return;
    }
    setSaving(true);
    setFormError("");
    try {
      const ok = editing
        ? await onOp("watchUpdate", {
            id: editing.id,
            revision: editing.revision,
            draft,
          })
        : await onOp("watchCreate", { draft });
      if (ok) {
        setFormOpen(false);
        setEditing(undefined);
        setPresetKey("");
      }
    } finally {
      setSaving(false);
    }
  }
  const update = (patch: Partial<RuleDraft>) =>
    setDraft((current) => ({ ...current, ...patch }));
  const statusDetails = (rule: WatchRule) => {
    const status = rule.status;
    if (!status) return null;
    const bits: string[] = [];
    if (status.value != null)
      bits.push(
        t("Observed: {value}", {
          value: conditionValueText(rule.condition, status.value, lang),
        }),
      );
    if (status.lastEvaluationAgoMs != null)
      bits.push(
        t("Evaluated {n} s ago", {
          n: formatNumber(lang, status.lastEvaluationAgoMs / 1000, 1),
        }),
      );
    if (status.nextEligibleInMs != null)
      bits.push(
        t("Next eligible in {n} s", {
          n: formatNumber(lang, status.nextEligibleInMs / 1000, 0),
        }),
      );
    if (status.onsetAgoMs != null)
      bits.push(
        t("Onset {n} s ago", {
          n: formatNumber(lang, status.onsetAgoMs / 1000, 1),
        }),
      );
    const reason = reasonLabel(status.reason, lang);
    return (
      <div className="watchStatusLine">
        <span className={`watchState ${status.state}`}>{statusLabel(status, lang)}</span>
        {reason && <span>{reason}</span>}
        {bits.length > 0 && <small>{bits.join(" · ")}</small>}
      </div>
    );
  };
  const eventsFor = (rule: WatchRule) =>
    (data?.events ?? []).filter((event) => event.ruleId === rule.id).slice(0, 8);
  const eventItem = (event: WatchEvent, key: string | number) => (
    <li key={key}>
      <div>
        <strong>{event.ruleTitle}</strong>{" "}
        <span>
          {t("Watch · {time}", {
            time: t("{n} s", {
              n: formatNumber(lang, event.detectionOffsetMs / 1000, 1),
            }),
          })}
        </span>
        {event.time && <small> · {event.time}</small>}
        {event.title && <small> · {event.title}</small>}
        <small>
          {" "}
          · {conditionLabel(event.metric, lang)}
          {event.value != null
            ? " " + conditionValueText(event.metric, event.value, lang)
            : ""}
        </small>
        <div className="watchFlags">
          {event.shortened && <em>{t("short context")}</em>}
          {event.coalesced && <em>{t("coalesced")}</em>}
          {event.interrupted && <em>{t("interrupted")}</em>}
          {event.truncated && <em>{t("truncated")}</em>}
        </div>
      </div>
      {event.snapshotId && (
        <button disabled={loading} onClick={() => onOpenSnapshot(event)}>
          {t("Open snapshot")}
        </button>
      )}
    </li>
  );
  return (
    <section className="watchPanel" aria-label={t("Watchlist")}>
      <div className="bar compact">
        <h1>{t("Watchlist")}</h1>
        <button onClick={openNew} disabled={busy}>
          {t("New rule")}
        </button>
        <button disabled={loading} onClick={() => void onOp("watchList", {})}>
          {t("Refresh")}
        </button>
        <div className="spacer" />
        {loading && <span role="status">{t("Loading…")}</span>}
      </div>
      <p className="watchIntro">
        {t(
          "Process Watch chooses what to capture automatically, then saves a local snapshot around the detected event. It is off by default on fresh install and upgrade, requires recording consent, and continues in the tray with the window closed. It is separate from machine-level Automatic captures.",
        )}
      </p>
      {paused && (
        <p className="watchNotice">
          {t("Recording is paused. Watch rules only evaluate while recording.")}
        </p>
      )}
      {degraded && (
        <div className="error" role="alert">
          {t(
            "Watch evaluation is disabled because the watch state could not be loaded. Manual recording continues.",
          )}
          {data?.error ? " " + translate(lang, data.error) : ""}
        </div>
      )}
      {error && (
        <div className="error" role="alert">
          {translate(lang, error)}
        </div>
      )}
      {data && (
        <>
          <section className="watchGlobal">
            <label>
              <input
                type="checkbox"
                checked={configDraft ?? !!data.config.enabled}
                disabled={busy}
                onChange={(e) => {
                  const next = e.target.checked;
                  setConfigDraft(next);
                  void onOp("watchConfig", {
                    enabled: next,
                    expectedRevision: data.config.revision,
                  }).then((ok) => {
                    if (!ok) setConfigDraft(undefined);
                  });
                }}
              />{" "}
              <strong>{t("Enable Process Watch")}</strong>
            </label>
            <small>
              {t(
                "Creating or enabling rules never starts recording. Rules only count measurements after consent, resume, enable or edit, and the current uninterrupted segment.",
              )}
            </small>
            <small>
              {t("Limits shared with Automatic captures: 6 saves per hour with a 5-minute pause, 20 unkept captures, 128 MiB and 7 days. Keep moves one snapshot to the manual quota.")}
            </small>
          </section>

          <section className="watchPresets">
            <h2>{t("Presets · editable and disabled until enabled")}</h2>
            <p>
              {t("Thresholds are examples and do not fit every machine. Choose one, review the target and limits, then enable explicitly.")}
            </p>
            <div className="watchPresetList">
              {(data.presets ?? []).map((preset) => (
                <button
                  key={preset.key}
                  disabled={busy}
                  className="watchPreset"
                  onClick={() => openPreset(preset.key)}
                >
                  <strong>{t(preset.title)}</strong>
                  <small>
                    {draftPreview(
                      {
                        ...preset.draft,
                        targetSession:
                          preset.draft.targetKind === "instance"
                            ? effectiveSession
                            : "",
                      },
                      lang,
                    )}
                  </small>
                </button>
              ))}
            </div>
          </section>

          {formOpen && (
            <section className="watchForm" aria-label={editing ? t("Edit rule") : t("New rule")}>
              <h2>
                {editing
                  ? t("Edit rule · {title}", { title: editing.title })
                  : presetKey
                    ? t("Review preset")
                    : t("New rule")}
              </h2>
              <div className="watchGrid">
                <label>
                  {t("Title")}
                  <input
                    maxLength={64}
                    value={draft.title}
                    disabled={saving}
                    placeholder={t("For example, Build tree memory")}
                    onChange={(e) => update({ title: e.target.value })}
                  />
                </label>
                <label>
                  {t("Target")}
                  <select
                    value={draft.targetKind}
                    disabled={saving}
                    onChange={(e) => {
                      const kind = e.target.value;
                      update({
                        targetKind: kind,
                        targetName:
                          kind === "instance"
                            ? (observed[0]?.key ?? "")
                            : draft.targetKind === "instance"
                              ? ""
                              : draft.targetName,
                        targetSession: kind === "instance" ? effectiveSession : "",
                        scope:
                          kind === "instance" && draft.scope === "aggregate"
                            ? "instance"
                            : draft.scope,
                        condition:
                          kind === "instance" ? draft.condition : draft.condition,
                      });
                    }}
                  >
                    <option value="basename">{t("Exact executable basename")}</option>
                    <option value="instance">{t("Current process instance")}</option>
                  </select>
                </label>
                {draft.targetKind === "basename" ? (
                  <label>
                    {t("Executable basename")}
                    <input
                      value={draft.targetName}
                      maxLength={255}
                      disabled={saving}
                      placeholder="app.exe"
                      onChange={(e) => update({ targetName: e.target.value })}
                    />
                  </label>
                ) : (
                  <label>
                    {t("Observed instance")}
                    <select
                      value={draft.targetName}
                      disabled={saving}
                      onChange={(e) =>
                        update({
                          targetName: e.target.value,
                          targetSession: effectiveSession,
                        })
                      }
                    >
                      {!observed.some((o) => o.key === draft.targetName) && (
                        <option value={draft.targetName}>
                          {draft.targetName || t("Choose an observed process")}
                        </option>
                      )}
                      {observed.map((o) => (
                        <option key={o.key} value={o.key}>
                          {o.label}
                        </option>
                      ))}
                    </select>
                  </label>
                )}
                <label>
                  {t("Scope")}
                  <select
                    value={draft.scope}
                    disabled={saving}
                    onChange={(e) => update({ scope: e.target.value })}
                  >
                    <option value="instance">{scopeLabel("instance", lang)}</option>
                    {draft.condition !== "disappear" && draft.targetKind !== "instance" && (
                      <option value="aggregate">{scopeLabel("aggregate", lang)}</option>
                    )}
                    {draft.condition !== "disappear" && (
                      <option value="tree">{scopeLabel("tree", lang)}</option>
                    )}
                  </select>
                </label>
                <label>
                  {t("Condition")}
                  <select
                    value={draft.condition}
                    disabled={saving}
                    onChange={(e) => {
                      const condition = e.target.value;
                      update({
                        condition,
                        scope: condition === "disappear" ? "instance" : draft.scope,
                        threshold:
                          condition === "disappear"
                            ? null
                            : (draft.threshold ??
                              (condition === "cpu"
                                ? 50
                                : condition === "memory"
                                  ? 1024
                                  : 50)),
                      });
                    }}
                  >
                    <option value="cpu">{conditionLabel("cpu", lang)}</option>
                    <option value="memory">{conditionLabel("memory", lang)}</option>
                    <option value="write">{conditionLabel("write", lang)}</option>
                    <option value="disappear">
                      {conditionLabel("disappear", lang)}
                    </option>
                  </select>
                </label>
                {draft.condition !== "disappear" && (
                  <label>
                    {t("Threshold above")}
                    <input
                      type="number"
                      min={1}
                      max={
                        draft.condition === "cpu"
                          ? 99
                          : 1_048_576
                      }
                      value={draft.threshold ?? ""}
                      disabled={saving}
                      onChange={(e) =>
                        update({
                          threshold:
                            e.target.value === ""
                              ? null
                              : Number(e.target.value),
                        })
                      }
                    />
                  </label>
                )}
                <label>
                  {t("Duration, s")}
                  <input
                    type="number"
                    min={1}
                    max={60}
                    value={draft.durationS}
                    disabled={saving}
                    onChange={(e) => update({ durationS: Number(e.target.value) })}
                  />
                </label>
                <label>
                  {t("Before, s")}
                  <input
                    type="number"
                    min={0}
                    max={60}
                    value={draft.beforeS}
                    disabled={saving}
                    onChange={(e) => update({ beforeS: Number(e.target.value) })}
                  />
                </label>
                <label>
                  {t("After, s")}
                  <input
                    type="number"
                    min={0}
                    max={30}
                    value={draft.afterS}
                    disabled={saving}
                    onChange={(e) => update({ afterS: Number(e.target.value) })}
                  />
                </label>
                <label>
                  {t("Cooldown, min")}
                  <input
                    type="number"
                    min={5}
                    max={1440}
                    value={draft.cooldownMin}
                    disabled={saving}
                    onChange={(e) => update({ cooldownMin: Number(e.target.value) })}
                  />
                </label>
              </div>
              <div className="watchChecks">
                <label>
                  <input
                    type="checkbox"
                    checked={draft.notify}
                    disabled={saving}
                    onChange={(e) => update({ notify: e.target.checked })}
                  />{" "}
                  {t("Local Windows notification (generic, off by default)")}
                </label>
                <label>
                  <input
                    type="checkbox"
                    checked={draft.enabled}
                    disabled={saving}
                    onChange={(e) => update({ enabled: e.target.checked })}
                  />{" "}
                  {t("Enable this rule (explicit activation)")}
                </label>
              </div>
              <div className="watchPreview">
                <strong>{t("Preview")}</strong>
                <p>{draftPreview(draft, lang)}</p>
                <small>
                  {t("A basename match cannot establish publisher or provenance. Nothing is enabled until you confirm.")}
                </small>
              </div>
              {formError && (
                <p className="error" role="alert">
                  {formError}
                </p>
              )}
              <div className="watchFormActions">
                <button
                  className="primary"
                  disabled={saving || !!degraded}
                  onClick={() => void saveForm()}
                >
                  {saving
                    ? t("Saving…")
                    : editing
                      ? t("Save changes")
                      : t("Save rule")}
                </button>
                <button
                  disabled={saving}
                  onClick={() => {
                    setFormOpen(false);
                    setEditing(undefined);
                    setPresetKey("");
                    setFormError("");
                  }}
                >
                  {t("Cancel")}
                </button>
              </div>
            </section>
          )}

          <section className="watchRules">
            <h2>{t("Rules · {n} of 20", { n: data.rules.length })}</h2>
            {data.rules.length === 0 && (
              <div className="empty">
                {t("No watch rules yet. Create one or start from a disabled preset.")}
              </div>
            )}
            {data.rules.map((rule) => (
              <article className="watchRule" key={rule.id}>
                <div className="watchRuleHead">
                  <div>
                    <strong>{rule.title}</strong>
                    <small>{ruleSummary(rule, lang)}</small>
                  </div>
                  <span
                    className={
                      "watchState " +
                      (rule.status?.state ?? (rule.enabled ? "waiting" : "disabled"))
                    }
                  >
                    {statusLabel(rule.status, lang)}
                  </span>
                </div>
                {statusDetails(rule)}
                <div className="watchRuleMeta">
                  <small>
                    {t("Context: {before} s before · {after} s after · cooldown {cooldown} min", {
                      before: rule.beforeS,
                      after: rule.afterS,
                      cooldown: rule.cooldownMin,
                    })}
                  </small>
                  <small>
                    {rule.notify
                      ? t("Notification on · generic text")
                      : t("Notification off")}
                  </small>
                  {rule.status?.coverageLimited && (
                    <small>{t("Group coverage may be incomplete.")}</small>
                  )}
                </div>
                <div className="watchRuleActions">
                  <button
                    disabled={busy}
                    onClick={() =>
                      void onOp("watchEnable", {
                        id: rule.id,
                        revision: rule.revision,
                        enabled: !rule.enabled,
                      })
                    }
                  >
                    {rule.enabled ? t("Disable") : t("Enable")}
                  </button>
                  <button disabled={busy} onClick={() => openEdit(rule)}>
                    {rule.status?.reason === "SESSION_CHANGED"
                      ? t("Rebind…")
                      : t("Edit")}
                  </button>
                  <button
                    disabled={busy}
                    onClick={() =>
                      void onOp("watchDuplicate", {
                        id: rule.id,
                        revision: rule.revision,
                      })
                    }
                  >
                    {t("Duplicate as disabled")}
                  </button>
                  <button
                    disabled={busy}
                    className="danger"
                    onClick={() => setConfirmDelete(rule)}
                  >
                    {t("Delete")}
                  </button>
                </div>
                {confirmDelete?.id === rule.id && (
                  <div className="watchConfirm" role="alertdialog" aria-label={t("Delete rule?")}>
                    <p>
                      {t("Delete rule “{title}”? Saved snapshots and their event records stay in the library.", {
                        title: rule.title,
                      })}
                    </p>
                    <button
                      className="danger"
                      disabled={busy}
                      onClick={() => {
                        const target = confirmDelete;
                        setConfirmDelete(undefined);
                        if (target)
                          void onOp("watchDelete", {
                            id: target.id,
                            revision: target.revision,
                          });
                      }}
                    >
                      {t("Delete rule")}
                    </button>
                    <button disabled={busy} onClick={() => setConfirmDelete(undefined)}>
                      {t("Cancel")}
                    </button>
                  </div>
                )}
                <details className="watchEventsForRule">
                  <summary>
                    {t("Event history · {n}", {
                      n: (data.events ?? []).filter((e) => e.ruleId === rule.id).length,
                    })}
                  </summary>
                  {eventsFor(rule).length === 0 ? (
                    <p>{t("No saved events yet.")}</p>
                  ) : (
                    <ul className="watchEventList">
                      {eventsFor(rule).map((event, i) =>
                        eventItem(event, event.snapshotId + "-" + i),
                      )}
                    </ul>
                  )}
                </details>
              </article>
            ))}
          </section>

          <section className="watchRecent">
            <h2>{t("Recent watch events")}</h2>
            {(data.events ?? []).length === 0 ? (
              <p>{t("No saved watch events yet.")}</p>
            ) : (
              <ul className="watchEventList">
                {(data.events ?? []).slice(0, 20).map((event, i) =>
                  eventItem(event, (event.snapshotId ?? "") + "-" + (event.ordinal ?? i)),
                )}
              </ul>
            )}
          </section>
        </>
      )}
    </section>
  );
}
