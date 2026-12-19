use crate::{
    history::{History, Key, cpu, machine, span},
    library::Library,
    snapshot::Snapshot,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeSet, HashMap, HashSet, VecDeque},
    io,
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};

pub const MAX_RULES: usize = 20;
pub const MAX_INSTANCES: usize = 256;
pub const MAX_PENDING_EVENTS: usize = 64;
pub const WATCH_VERSION: u32 = 1;
const S: u64 = 1_000_000;
const MIB: f64 = 1_048_576.0;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct RuleDraft {
    pub title: String,
    #[serde(default)]
    pub enabled: bool,
    pub target_kind: String,
    pub target_name: String,
    #[serde(default)]
    pub target_session: String,
    pub scope: String,
    pub condition: String,
    #[serde(default)]
    pub threshold: Option<u64>,
    pub duration_s: u64,
    pub before_s: u64,
    pub after_s: u64,
    pub cooldown_min: u64,
    #[serde(default)]
    pub notify: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rule {
    pub id: String,
    pub revision: u64,
    pub version: u32,
    pub title: String,
    pub enabled: bool,
    pub target_kind: String,
    pub target_name: String,
    pub target_session: String,
    pub scope: String,
    pub condition: String,
    pub threshold: Option<u64>,
    pub duration_s: u64,
    pub before_s: u64,
    pub after_s: u64,
    pub cooldown_min: u64,
    pub notify: bool,
}
impl Rule {
    pub fn draft(&self) -> RuleDraft {
        RuleDraft {
            title: self.title.clone(),
            enabled: self.enabled,
            target_kind: self.target_kind.clone(),
            target_name: self.target_name.clone(),
            target_session: self.target_session.clone(),
            scope: self.scope.clone(),
            condition: self.condition.clone(),
            threshold: self.threshold,
            duration_s: self.duration_s,
            before_s: self.before_s,
            after_s: self.after_s,
            cooldown_min: self.cooldown_min,
            notify: self.notify,
        }
    }
    pub fn disabled_copy(&self) -> RuleDraft {
        let mut draft = self.draft();
        draft.enabled = false;
        let prefix = "Copy of ";
        let max = 64usize.saturating_sub(prefix.chars().count());
        draft.title = format!(
            "{prefix}{}",
            self.title.chars().take(max).collect::<String>()
        );
        draft
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EventRow {
    pub rule_id: String,
    pub rule_revision: u64,
    pub rule_title: String,
    pub metric: String,
    pub scope: String,
    pub threshold: Option<u64>,
    pub value: Option<f64>,
    pub onset_offset_us: Option<u64>,
    pub detection_offset_us: u64,
    pub last_seen_offset_us: Option<u64>,
    pub first_missing_offset_us: Option<u64>,
    pub shortened: bool,
    pub coalesced: bool,
    pub interrupted: bool,
    pub truncated: bool,
    pub target_name: Option<String>,
    pub target_key: Option<String>,
    pub notify: bool,
}

pub fn validate_title(title: &str) -> Result<(), String> {
    if title.trim() != title
        || title.is_empty()
        || title.chars().count() > 64
        || title.chars().any(char::is_control)
    {
        return Err(
            "WATCH_INVALID · Title must contain 1 to 64 trimmed characters without controls".into(),
        );
    }
    Ok(())
}

pub fn validate_basename(name: &str) -> Result<(), String> {
    if name.trim() != name
        || name.is_empty()
        || name.chars().count() > 255
        || name.chars().any(char::is_control)
        || name.chars().any(|c| {
            matches!(
                c,
                '/' | '\\'
                    | ':'
                    | '*'
                    | '?'
                    | '"'
                    | '<'
                    | '>'
                    | '|'
                    | '^'
                    | '$'
                    | '+'
                    | '('
                    | ')'
                    | '['
                    | ']'
                    | '{'
                    | '}'
                    | ';'
                    | '`'
            )
        })
    {
        return Err("WATCH_INVALID · Target must be an exact executable basename without paths, wildcards or expressions".into());
    }
    Ok(())
}

pub fn parse_key(key: &str) -> Result<Key, String> {
    let (pid, born) = key
        .split_once('-')
        .ok_or("WATCH_INVALID · Invalid process key")?;
    let pid = pid
        .parse::<u32>()
        .map_err(|_| "WATCH_INVALID · Invalid process key")?;
    let born = born
        .parse::<u64>()
        .map_err(|_| "WATCH_INVALID · Invalid process key")?;
    if pid == 0 || born == 0 {
        return Err("WATCH_INVALID · Invalid process key".into());
    }
    Ok((pid, born))
}

fn valid_session(session: &str) -> bool {
    session.len() == 32 && session.chars().all(|c| c.is_ascii_hexdigit())
}

pub fn validate_rule_fields(draft: &RuleDraft) -> Result<(), String> {
    validate_title(&draft.title)?;
    if !matches!(draft.target_kind.as_str(), "basename" | "instance") {
        return Err("WATCH_INVALID · Target kind must be basename or instance".into());
    }
    if draft.target_kind == "basename" {
        validate_basename(&draft.target_name)?;
        if !draft.target_session.is_empty() {
            return Err("WATCH_INVALID · A basename target has no session".into());
        }
    } else {
        parse_key(&draft.target_name).map_err(|_| "WATCH_INVALID · Invalid instance key")?;
        if !valid_session(&draft.target_session) {
            return Err("WATCH_INVALID · An instance target needs a recorder session".into());
        }
    }
    if !matches!(draft.scope.as_str(), "instance" | "aggregate" | "tree") {
        return Err("WATCH_INVALID · Scope must be instance, aggregate or tree".into());
    }
    if draft.target_kind == "instance" && draft.scope == "aggregate" {
        return Err("WATCH_INVALID · A specific instance cannot use the aggregate scope".into());
    }
    if !matches!(
        draft.condition.as_str(),
        "cpu" | "memory" | "write" | "disappear"
    ) {
        return Err("WATCH_INVALID · Unknown watch condition".into());
    }
    if draft.condition == "disappear" {
        if draft.scope != "instance" {
            return Err("WATCH_INVALID · Disappearance requires instance semantics".into());
        }
        if draft.threshold.is_some() {
            return Err("WATCH_INVALID · Disappearance has no numeric threshold".into());
        }
    } else {
        let threshold = draft
            .threshold
            .ok_or("WATCH_INVALID · Numeric condition needs a threshold")?;
        let max = match draft.condition.as_str() {
            "cpu" => {
                if !(1..=99).contains(&threshold) {
                    return Err("WATCH_INVALID · CPU threshold must be 1 to 99 percent".into());
                }
                99
            }
            "memory" => {
                if !(1..=1_048_576).contains(&threshold) {
                    return Err("WATCH_INVALID · Memory threshold must be 1 to 1048576 MiB".into());
                }
                1_048_576
            }
            _ => {
                if !(1..=1_048_576).contains(&threshold) {
                    return Err("WATCH_INVALID · Write threshold must be 1 to 1048576 MiB/s".into());
                }
                1_048_576
            }
        };
        let _ = max;
    }
    if !(1..=60).contains(&draft.duration_s) {
        return Err("WATCH_INVALID · Duration must be 1 to 60 seconds".into());
    }
    if draft.before_s > 60 {
        return Err("WATCH_INVALID · Before must be 0 to 60 seconds".into());
    }
    if draft.after_s > 30 {
        return Err("WATCH_INVALID · After must be 0 to 30 seconds".into());
    }
    if !(5..=1440).contains(&draft.cooldown_min) {
        return Err("WATCH_INVALID · Cooldown must be 5 to 1440 minutes".into());
    }
    Ok(())
}

pub fn validate_rule(rule: &Rule) -> Result<(), String> {
    if rule.id.len() != 32 || !rule.id.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err("WATCH_INVALID · Invalid rule id".into());
    }
    if rule.revision == 0 || rule.version != WATCH_VERSION {
        return Err("WATCH_INVALID · Invalid rule revision or version".into());
    }
    validate_rule_fields(&rule.draft())
}

pub fn presets() -> Value {
    json!([
        {
            "key": "browser-memory",
            "title": "Browser group memory",
            "draft": {
                "title": "Browser group memory", "enabled": false,
                "targetKind": "basename", "targetName": "msedge.exe", "targetSession": "",
                "scope": "tree", "condition": "memory", "threshold": 6144,
                "durationS": 15, "beforeS": 30, "afterS": 10, "cooldownMin": 5, "notify": false
            }
        },
        {
            "key": "game-cpu",
            "title": "Chosen game instance CPU",
            "draft": {
                "title": "Game CPU", "enabled": false,
                "targetKind": "instance", "targetName": "", "targetSession": "",
                "scope": "instance", "condition": "cpu", "threshold": 85,
                "durationS": 10, "beforeS": 30, "afterS": 10, "cooldownMin": 5, "notify": false
            },
            "requiresTarget": true
        },
        {
            "key": "build-tree-memory",
            "title": "Build root and descendants memory",
            "draft": {
                "title": "Build tree memory", "enabled": false,
                "targetKind": "basename", "targetName": "msbuild.exe", "targetSession": "",
                "scope": "tree", "condition": "memory", "threshold": 4096,
                "durationS": 10, "beforeS": 30, "afterS": 10, "cooldownMin": 5, "notify": false
            }
        },
        {
            "key": "sustained-writes",
            "title": "Sustained writes",
            "draft": {
                "title": "Sustained writes", "enabled": false,
                "targetKind": "basename", "targetName": "msedge.exe", "targetSession": "",
                "scope": "instance", "condition": "write", "threshold": 50,
                "durationS": 10, "beforeS": 30, "afterS": 10, "cooldownMin": 5, "notify": false
            }
        },
        {
            "key": "disappearance",
            "title": "Observed disappearance",
            "draft": {
                "title": "Disappearance watch", "enabled": false,
                "targetKind": "instance", "targetName": "", "targetSession": "",
                "scope": "instance", "condition": "disappear", "threshold": null,
                "durationS": 1, "beforeS": 30, "afterS": 10, "cooldownMin": 5, "notify": false
            },
            "requiresTarget": true
        }
    ])
}

#[derive(Clone, Debug, Default)]
pub struct Config {
    pub enabled: bool,
    pub rules: Vec<Rule>,
    pub degraded: bool,
}

#[derive(Clone, Debug)]
pub struct PendingEvent {
    pub rule_id: String,
    pub rule_revision: u64,
    pub rule_title: String,
    pub metric: String,
    pub scope: String,
    pub threshold: Option<u64>,
    pub notify: bool,
    pub value: Option<f64>,
    pub onset_us: Option<u64>,
    pub trigger_us: u64,
    pub before_us: u64,
    pub after_us: u64,
    pub shortened: bool,
    pub coalesced: bool,
    pub target_name: Option<String>,
    pub target_key: Option<String>,
    pub last_seen_us: Option<u64>,
    pub first_missing_us: Option<u64>,
}

#[derive(Clone, Debug)]
pub struct Capture {
    pub events: Vec<PendingEvent>,
    pub from_seq: u64,
    pub to_seq: u64,
    pub first_start_us: u64,
    pub last_start_us: u64,
    pub cutoff_us: u64,
    pub capture_start_us: u64,
    pub anchor_us: u64,
    pub interrupted: bool,
    pub truncated: bool,
    pub segment: u64,
    pub generation: u64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuleStatus {
    pub state: String,
    pub reason: Option<String>,
    pub value: Option<f64>,
    pub onset_ago_ms: Option<u64>,
    pub last_evaluation_ago_ms: Option<u64>,
    pub next_eligible_in_ms: Option<u64>,
    pub coverage_limited: bool,
}

#[derive(Clone, Debug, Default)]
struct UnitState {
    key: Option<Key>,
    state: String,
    reason: Option<String>,
    value: Option<f64>,
    onset_us: Option<u64>,
    accumulated_us: u64,
    emitted: bool,
    suppressed_episode: bool,
    low_since: Option<u64>,
    last_eval_us: Option<u64>,
    last_trigger_us: Option<u64>,
    seen_verified: bool,
    last_seen_us: Option<u64>,
    missing_count: u8,
    first_missing_us: Option<u64>,
    last_members: Vec<Key>,
    absent_ticks: u8,
    coverage_limited: bool,
}

#[derive(Clone, Debug)]
struct RuleState {
    rule: Rule,
    fence_us: u64,
    cooldown_until_us: u64,
    units: HashMap<Option<Key>, UnitState>,
    status: RuleStatus,
    last_outcome: Option<(String, String)>,
}

#[derive(Clone, Debug)]
struct Pending {
    events: Vec<PendingEvent>,
    capture_start_us: u64,
    deadline_us: u64,
    first_trigger_us: u64,
    segment: u64,
    generation: u64,
    truncated: bool,
    coalesced: bool,
}

#[derive(Clone, Copy, Debug)]
struct TickMark {
    seq: u64,
    start: u64,
    segment: u64,
}

struct TickIndex<'a> {
    rows: HashMap<Key, &'a crate::win::Counters>,
    by_name: HashMap<String, Vec<Key>>,
    children: HashMap<Key, Vec<Key>>,
}
impl<'a> TickIndex<'a> {
    fn build(h: &History, tick: &'a crate::history::Tick) -> Self {
        let mut rows = HashMap::new();
        for (k, v) in &tick.rows {
            rows.insert(*k, v);
        }
        let mut keys: Vec<Key> = rows.keys().copied().collect();
        keys.sort_unstable();
        let mut by_name: HashMap<String, Vec<Key>> = HashMap::new();
        let mut children: HashMap<Key, Vec<Key>> = HashMap::new();
        for k in keys {
            let Some(card) = h.cards.get(&k) else {
                continue;
            };
            by_name.entry(card.name.to_lowercase()).or_default().push(k);
            if let Some(parent) = card.parent_at(tick.frame.end) {
                children.entry(parent).or_default().push(k);
            }
        }
        Self {
            rows,
            by_name,
            children,
        }
    }
}

pub struct Engine {
    pub session: String,
    pub global_enabled: bool,
    pub degraded: bool,
    global_fence_us: u64,
    segment_start_us: u64,
    config_generation: u64,
    rules: Vec<RuleState>,
    pending: Option<Pending>,
    last: Option<TickMark>,
    clock_now: u64,
    pub saved_count: u64,
    pub suppressed_count: u64,
    pub last_message: String,
    pub last_code: String,
}
impl Engine {
    pub fn new(session: String) -> Self {
        Self {
            session,
            global_enabled: false,
            degraded: false,
            global_fence_us: 0,
            segment_start_us: 0,
            config_generation: 0,
            rules: vec![],
            pending: None,
            last: None,
            clock_now: 0,
            saved_count: 0,
            suppressed_count: 0,
            last_message: String::new(),
            last_code: String::new(),
        }
    }
    pub fn configure(&mut self, cfg: Config, now_us: u64) {
        self.configure_loaded(cfg, now_us, &[]);
    }
    /// Applies a configuration snapshot. `cooldowns` carries remaining persisted
    /// cooldowns (rule id -> microseconds) so restarts convert the UTC deadline onto
    /// this process's monotonic clock; edits/new revisions use only that persisted state.
    pub fn configure_loaded(&mut self, cfg: Config, now_us: u64, cooldowns: &[(String, u64)]) {
        self.degraded = cfg.degraded;
        self.config_generation = self.config_generation.wrapping_add(1);
        let loaded: HashMap<&str, u64> = cooldowns
            .iter()
            .map(|(id, remaining)| (id.as_str(), *remaining))
            .collect();
        let was_enabled = self.global_enabled;
        if self.pending.is_some() {
            self.suppress_pending(if !cfg.enabled && was_enabled {
                "CANCELLED"
            } else {
                "CONFIG_CHANGED"
            });
        }
        if !cfg.enabled && was_enabled {
            self.global_fence_us = self.global_fence_us.max(now_us);
            self.reset_all_units();
        }
        if cfg.enabled && !was_enabled {
            self.global_fence_us = self.global_fence_us.max(now_us);
            self.reset_all_units();
        }
        self.global_enabled = cfg.enabled;
        let mut old: HashMap<String, RuleState> = self
            .rules
            .drain(..)
            .map(|s| (s.rule.id.clone(), s))
            .collect();
        let mut rules: Vec<Rule> = cfg.rules;
        rules.sort_by(|a, b| a.id.cmp(&b.id));
        for rule in rules {
            let loaded_deadline = loaded
                .get(rule.id.as_str())
                .map(|remaining| now_us.saturating_add(*remaining))
                .unwrap_or(0);
            let mut state = if let Some(previous) = old.remove(&rule.id) {
                let same_rule = previous.rule == rule && previous.rule.enabled == rule.enabled;
                if same_rule && was_enabled == cfg.enabled {
                    previous
                } else {
                    let cooldown_until_us = if same_rule {
                        // Global enable toggling preserves the active in-memory deadline.
                        previous.cooldown_until_us
                    } else {
                        // Rule edits/enables reset the persisted cooldown; a new revision
                        // uses only what the database still reports as remaining.
                        loaded_deadline
                    };
                    let mut fresh = RuleState {
                        fence_us: now_us,
                        cooldown_until_us,
                        units: HashMap::new(),
                        status: RuleStatus {
                            state: "disabled".into(),
                            reason: None,
                            value: None,
                            onset_ago_ms: None,
                            last_evaluation_ago_ms: None,
                            next_eligible_in_ms: None,
                            coverage_limited: false,
                        },
                        last_outcome: None,
                        rule,
                    };
                    fresh.fence_us = fresh.fence_us.max(now_us);
                    fresh
                }
            } else {
                RuleState {
                    fence_us: now_us,
                    cooldown_until_us: loaded_deadline,
                    units: HashMap::new(),
                    status: RuleStatus {
                        state: "disabled".into(),
                        reason: None,
                        value: None,
                        onset_ago_ms: None,
                        last_evaluation_ago_ms: None,
                        next_eligible_in_ms: None,
                        coverage_limited: false,
                    },
                    last_outcome: None,
                    rule,
                }
            };
            if !state.rule.enabled {
                state.units.clear();
            }
            self.rules.push(state);
        }
    }
    pub fn interrupt(&mut self, h: &History, now_us: u64, cancel: bool) -> Vec<Capture> {
        if self.degraded {
            return vec![];
        }
        let mut out = vec![];
        if self.pending.is_some() {
            if cancel {
                self.suppress_pending("CANCELLED");
            } else if let Some(cap) = self.finalize(h, true) {
                out.push(cap);
            }
        }
        self.global_fence_us = self.global_fence_us.max(now_us);
        self.reset_all_units();
        if let Some(last) = self.last {
            self.segment_start_us = last.start;
        }
        out
    }
    pub fn note_saved(&mut self, rule_ids: &[String]) {
        for id in rule_ids {
            if let Some(state) = self.rules.iter_mut().find(|s| &s.rule.id == id) {
                state.last_outcome = Some(("saved".into(), String::new()));
                let value = state
                    .units
                    .values()
                    .find_map(|u| u.value)
                    .or(state.status.value);
                state.status = RuleStatus {
                    state: "saved".into(),
                    reason: None,
                    value,
                    onset_ago_ms: None,
                    last_evaluation_ago_ms: state.status.last_evaluation_ago_ms,
                    next_eligible_in_ms: None,
                    coverage_limited: false,
                };
            }
        }
        self.saved_count += 1;
        self.last_message = "Saved · Watch".into();
        self.last_code = "SAVED".into();
    }
    pub fn note_suppressed(&mut self, rule_ids: &[String], code: &str) {
        for id in rule_ids {
            if let Some(state) = self.rules.iter_mut().find(|s| &s.rule.id == id) {
                state.last_outcome = Some(("suppressed".into(), code.into()));
                state.status.state = "suppressed".into();
                state.status.reason = Some(code.into());
            }
        }
        self.suppressed_count += 1;
        self.last_message = format!("Suppressed · {code}");
        self.last_code = code.into();
    }
    fn suppress_pending(&mut self, code: &str) {
        if let Some(p) = self.pending.take() {
            let ids: Vec<String> = p.events.iter().map(|e| e.rule_id.clone()).collect();
            self.note_suppressed(&ids, code);
        }
    }
    fn reset_all_units(&mut self) {
        for state in &mut self.rules {
            for unit in state.units.values_mut() {
                unit.accumulated_us = 0;
                unit.onset_us = None;
                unit.low_since = None;
                unit.missing_count = 0;
                unit.first_missing_us = None;
                unit.last_members.clear();
                unit.value = None;
                if unit.state == "collecting" || unit.state == "suppressed" {
                    unit.state = "waiting".into();
                    unit.reason = Some("WAIT_TARGET".into());
                }
            }
        }
    }
    pub fn statuses(&self, now_us: u64) -> Value {
        let mut map = serde_json::Map::new();
        for state in &self.rules {
            let mut st = state.status.clone();
            if let Some(onset) = state.units.values().filter_map(|u| u.onset_us).min() {
                st.onset_ago_ms = Some(now_us.saturating_sub(onset) / 1000);
            }
            st.next_eligible_in_ms = (state.cooldown_until_us > now_us)
                .then(|| (state.cooldown_until_us - now_us) / 1000);
            if !self.global_enabled {
                st.state = "paused".into();
                st.reason = Some("GLOBAL_OFF".into());
            } else if !state.rule.enabled {
                st.state = "disabled".into();
                st.reason = Some("DISABLED".into());
            } else if state.rule.target_kind == "instance"
                && state.rule.target_session != self.session
            {
                st.state = "inactive".into();
                st.reason = Some("SESSION_CHANGED".into());
            } else if state.cooldown_until_us > now_us
                && matches!(st.state.as_str(), "waiting" | "cooling" | "collecting")
                && st.state != "collecting"
            {
                st.state = "cooling".into();
                st.reason = Some("COOLDOWN".into());
            }
            map.insert(
                state.rule.id.clone(),
                serde_json::to_value(st).unwrap_or(Value::Null),
            );
        }
        json!({
            "enabled": self.global_enabled,
            "degraded": self.degraded,
            "generation": self.config_generation,
            "saved": self.saved_count,
            "suppressed": self.suppressed_count,
            "pending": self.pending.is_some(),
            "last": self.last_message,
            "lastCode": self.last_code,
            "statuses": map,
        })
    }

    pub fn step(&mut self, h: &History) -> Vec<Capture> {
        if self.degraded || !self.global_enabled {
            return vec![];
        }
        let Some(cur) = h.ticks.back() else {
            return vec![];
        };
        if self.last.is_some_and(|l| l.seq == cur.frame.seq) {
            return vec![];
        }
        let mut captures = vec![];
        let discontinuity = self.last.is_some_and(|last| {
            last.seq.checked_add(1) != Some(cur.frame.seq)
                || last.segment != cur.segment
                || span(last.start, cur.frame.start).is_none()
        });
        if discontinuity {
            if let Some(cap) = self.finalize(h, true) {
                captures.push(cap);
            }
            self.segment_start_us = cur.frame.start;
            self.reset_all_units();
        } else if self
            .pending
            .as_ref()
            .is_some_and(|p| cur.frame.start > p.deadline_us)
            && let Some(cap) = self.finalize(h, false)
        {
            captures.push(cap);
        }
        let prev = if discontinuity {
            None
        } else {
            let last_seq = self.last.map(|l| l.seq);
            h.ticks
                .iter()
                .rev()
                .nth(1)
                .filter(|t| Some(t.frame.seq) == last_seq)
        };
        let cur_tick = cur.as_ref();
        let cur_index = TickIndex::build(h, cur_tick);
        let prev_index = prev.map(|p| TickIndex::build(h, p));
        let mut candidates: Vec<PendingEvent> = Vec::new();
        let rule_count = self.rules.len();
        for ri in 0..rule_count {
            if !self.rules[ri].rule.enabled {
                self.rules[ri].status.state = "disabled".into();
                self.rules[ri].status.reason = Some("DISABLED".into());
                continue;
            }
            let rule = self.rules[ri].rule.clone();
            if rule.target_kind == "instance" && rule.target_session != self.session {
                self.rules[ri].status.state = "inactive".into();
                self.rules[ri].status.reason = Some("SESSION_CHANGED".into());
                self.rules[ri].status.last_evaluation_ago_ms = Some(0);
                continue;
            }
            let fence = self.rules[ri]
                .fence_us
                .max(self.global_fence_us)
                .max(self.segment_start_us);
            let retired = if rule.condition == "disappear" {
                self.eval_disappear(h, cur_tick, &cur_index, ri, fence, &mut candidates)
            } else {
                self.eval_numeric(
                    h,
                    prev,
                    prev_index.as_ref(),
                    cur_tick,
                    &cur_index,
                    ri,
                    fence,
                    &mut candidates,
                );
                Vec::new()
            };
            self.update_rule_status(ri, cur.frame.start);
            for key in retired {
                self.rules[ri].units.remove(&Some(key));
            }
        }
        // Process deterministic triggers in rule id order (rules are sorted by id).
        candidates.sort_by(|a, b| {
            a.rule_id
                .cmp(&b.rule_id)
                .then(a.trigger_us.cmp(&b.trigger_us))
        });
        for event in candidates {
            self.queue_event(cur_tick, event);
        }
        if self
            .pending
            .as_ref()
            .is_some_and(|p| cur.frame.start >= p.deadline_us)
            && let Some(cap) = self.finalize(h, false)
        {
            captures.push(cap);
        }
        self.last = Some(TickMark {
            seq: cur.frame.seq,
            start: cur.frame.start,
            segment: cur.segment,
        });
        self.clock_now = cur.frame.start;
        captures
    }

    #[allow(clippy::too_many_arguments)]
    fn eval_numeric(
        &mut self,
        h: &History,
        prev: Option<&Arc<crate::history::Tick>>,
        prev_index: Option<&TickIndex<'_>>,
        cur: &crate::history::Tick,
        cur_index: &TickIndex<'_>,
        ri: usize,
        fence: u64,
        candidates: &mut Vec<PendingEvent>,
    ) {
        let rule = self.rules[ri].rule.clone();
        let now = cur.frame.start;
        let duration_us = rule.duration_s * S;
        let threshold = rule.threshold.unwrap_or(u64::MAX) as f64;
        {
            // group or fixed instance is one unit (basename instance may have several units).
            let units: Vec<Option<Key>> =
                if rule.scope == "instance" && rule.target_kind == "basename" {
                    self.matching_keys(cur_index, &rule)
                        .into_iter()
                        .map(Some)
                        .collect()
                } else if rule.scope == "instance" && rule.target_kind == "instance" {
                    vec![parse_key(&rule.target_name).ok().map(Some).unwrap_or(None)]
                } else {
                    vec![None]
                };
            if rule.target_kind == "basename" && rule.scope == "instance" {
                // Prune states for instances no longer present for a few ticks and enforce the bound.
                let current_keys: HashSet<Key> = units.iter().flatten().copied().collect();
                let existing_keys: Vec<Option<Key>> =
                    self.rules[ri].units.keys().copied().collect();
                for key in existing_keys {
                    if let Some(k) = key
                        && !current_keys.contains(&k)
                        && let Some(unit) = self.rules[ri].units.get_mut(&Some(k))
                    {
                        unit.absent_ticks = unit.absent_ticks.saturating_add(1);
                        reset_numeric_unit(unit);
                        unit.state = "waiting".into();
                        unit.reason = Some("WAIT_TARGET".into());
                        if unit.absent_ticks >= 3 && !unit.emitted {
                            self.rules[ri].units.remove(&Some(k));
                        }
                    }
                }
            }
            for key in units {
                if let Some(k) = key
                    && !self.rules[ri].units.contains_key(&Some(k))
                    && self.rules[ri].units.len() >= MAX_INSTANCES
                {
                    self.rules[ri].status = RuleStatus {
                        state: "suppressed".into(),
                        reason: Some("STATE_LIMIT".into()),
                        value: None,
                        onset_ago_ms: None,
                        last_evaluation_ago_ms: Some(0),
                        next_eligible_in_ms: None,
                        coverage_limited: true,
                    };
                    continue;
                }
                let eval = self.evaluate_numeric_value(
                    h, prev, prev_index, cur, cur_index, &rule, key, fence, now,
                );
                let mut unit = self.rules[ri]
                    .units
                    .remove(&key)
                    .unwrap_or_else(|| UnitState {
                        key,
                        state: "waiting".into(),
                        reason: Some("WAIT_TARGET".into()),
                        ..Default::default()
                    });
                unit.last_eval_us = Some(now);
                unit.absent_ticks = 0;
                let mut event: Option<PendingEvent> = None;
                let mut cooldown = self.rules[ri].cooldown_until_us;
                apply_numeric(
                    &mut unit,
                    eval,
                    now,
                    duration_us,
                    threshold,
                    fence,
                    &rule,
                    &self.session,
                    &mut event,
                    &mut cooldown,
                );
                self.rules[ri].cooldown_until_us = cooldown;
                if let Some(ev) = event {
                    candidates.push(ev);
                }
                let snapshot_unit = unit.clone();
                self.rules[ri].units.insert(key, unit);
                self.merge_rule_status_from_unit(ri, &snapshot_unit, now);
            }
            if self.rules[ri].units.is_empty() {
                self.rules[ri].status.state = "waiting".into();
                self.rules[ri].status.reason = Some("WAIT_TARGET".into());
                self.rules[ri].status.last_evaluation_ago_ms = Some(0);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn evaluate_numeric_value(
        &self,
        _h: &History,
        prev: Option<&Arc<crate::history::Tick>>,
        prev_index: Option<&TickIndex<'_>>,
        cur: &crate::history::Tick,
        cur_index: &TickIndex<'_>,
        rule: &Rule,
        unit_key: Option<Key>,
        fence: u64,
        now: u64,
    ) -> NumericEval {
        let is_group = unit_key.is_none();
        let keys_cur: Vec<Key> = if is_group {
            self.matching_keys(cur_index, rule).into_iter().collect()
        } else {
            let k = unit_key.unwrap();
            if cur_index.rows.contains_key(&k) {
                vec![k]
            } else {
                vec![]
            }
        };
        if rule.condition == "memory" {
            if now < fence {
                return NumericEval::Invalid("BELOW_FENCE");
            }
            if is_group {
                if cur.frame.incomplete || !cur.unknown.is_empty() {
                    return NumericEval::InvalidCoverage("INCOMPLETE_ENUMERATION");
                }
                if keys_cur.is_empty() {
                    return NumericEval::Empty;
                }
                let members: Vec<Key> = keys_cur.clone();
                let mut sum = 0.0;
                for k in &members {
                    let Some(v) = cur_index.rows.get(k) else {
                        return NumericEval::Invalid("MEMBERSHIP_CHANGE");
                    };
                    let Some(mem) = v.mem else {
                        return NumericEval::Invalid("MISSING_COUNTERS");
                    };
                    sum += mem[0] as f64 / MIB;
                }
                return NumericEval::Value {
                    value: sum,
                    onset: now,
                    dt: 0,
                    members: members.into_iter().collect(),
                    point: true,
                };
            }
            let k = unit_key.unwrap();
            let Some(&v) = cur_index.rows.get(&k) else {
                return NumericEval::Empty;
            };
            let Some(mem) = v.mem else {
                return NumericEval::Invalid("MISSING_COUNTERS");
            };
            return NumericEval::Value {
                value: mem[0] as f64 / MIB,
                onset: now,
                dt: 0,
                members: vec![k].into_iter().collect(),
                point: true,
            };
        }
        let Some(p) = prev else {
            return NumericEval::Invalid("NO_PAIR");
        };
        let prev_start = p.frame.start;
        if prev_start < fence || now < fence {
            return NumericEval::Invalid("BELOW_FENCE");
        }
        if p.segment != cur.segment
            || p.frame.seq.checked_add(1) != Some(cur.frame.seq)
            || span(p.frame.start, cur.frame.start).is_none()
        {
            return NumericEval::Invalid("NO_PAIR");
        }
        let dt = now.saturating_sub(prev_start);
        if dt == 0 {
            return NumericEval::Invalid("NO_PAIR");
        }
        let Some(pi) = prev_index else {
            return NumericEval::Invalid("NO_PAIR");
        };
        let keys_prev: Vec<Key> = if is_group {
            self.matching_keys(pi, rule).into_iter().collect()
        } else {
            let k = unit_key.unwrap();
            if pi.rows.contains_key(&k) {
                vec![k]
            } else {
                vec![]
            }
        };
        if is_group {
            if cur.frame.incomplete
                || !cur.unknown.is_empty()
                || p.frame.incomplete
                || !p.unknown.is_empty()
            {
                return NumericEval::InvalidCoverage("INCOMPLETE_ENUMERATION");
            }
            if keys_cur.is_empty() && keys_prev.is_empty() {
                return NumericEval::Empty;
            }
            if keys_cur != keys_prev {
                return NumericEval::Invalid("MEMBERSHIP_CHANGE");
            }
            if keys_cur.is_empty() {
                return NumericEval::Empty;
            }
        } else {
            let k = unit_key.unwrap();
            let present_cur = cur_index.rows.contains_key(&k);
            let present_prev = pi.rows.contains_key(&k);
            if !present_cur || !present_prev {
                if !present_cur && !present_prev {
                    return NumericEval::Empty;
                }
                return NumericEval::Invalid("MEMBERSHIP_CHANGE");
            }
        }
        let keys = keys_cur;
        let members: BTreeSet<Key> = keys.iter().copied().collect();
        let mut sum = 0.0;
        for k in &keys {
            let Some(&b) = cur_index.rows.get(k) else {
                return NumericEval::Invalid("MISSING_COUNTERS");
            };
            let Some(&a) = pi.rows.get(k) else {
                return NumericEval::Invalid("MEMBERSHIP_CHANGE");
            };
            match rule.condition.as_str() {
                "cpu" => {
                    if p.frame.cores == 0 || p.frame.cores != cur.frame.cores {
                        return NumericEval::Invalid("CORES_CHANGED");
                    }
                    let Some(v) = cpu(*a, *b, cur.frame.cores) else {
                        return NumericEval::Invalid("MISSING_COUNTERS");
                    };
                    sum += v;
                }
                "write" => {
                    let (Some(ai), Some(bi)) = (a.io, b.io) else {
                        return NumericEval::Invalid("MISSING_COUNTERS");
                    };
                    let Some(delta) = bi[1].checked_sub(ai[1]) else {
                        return NumericEval::Invalid("COUNTER_RESET");
                    };
                    let Some(valid) = span(a.at, b.at) else {
                        return NumericEval::Invalid("NO_PAIR");
                    };
                    sum += delta as f64 * 1e6 / valid as f64 / MIB;
                }
                _ => return NumericEval::Invalid("UNKNOWN_CONDITION"),
            }
        }
        let onset = if rule.condition == "memory" {
            now
        } else {
            prev_start
        };
        let _ = machine;
        NumericEval::Value {
            value: sum,
            onset,
            dt,
            members,
            point: false,
        }
    }

    fn merge_rule_status_from_unit(&mut self, ri: usize, unit: &UnitState, now: u64) {
        let state = &mut self.rules[ri];
        let st = &mut state.status;
        st.last_evaluation_ago_ms = Some(0);
        st.coverage_limited |= unit.coverage_limited;
        if unit.state == "collecting" {
            st.state = "collecting".into();
            st.reason = None;
            st.value = unit.value;
        } else if unit.state == "suppressed" {
            st.state = "suppressed".into();
            st.reason = unit.reason.clone();
            st.value = unit.value;
        } else if unit.state == "triggered" {
            st.state = "triggered".into();
            st.reason = Some("EPISODE".into());
            st.value = unit.value;
            st.onset_ago_ms = unit.onset_us.map(|o| now.saturating_sub(o) / 1000);
        } else if unit.state == "saved" {
            st.state = "saved".into();
            st.reason = None;
            st.value = unit.value;
        } else if unit.state == "insufficient" {
            st.state = "insufficient".into();
            st.reason = unit.reason.clone();
        } else if matches!(st.state.as_str(), "disabled" | "paused" | "inactive") {
            // keep
        } else if unit.state == "waiting" {
            if matches!(
                st.state.as_str(),
                "collecting" | "suppressed" | "triggered" | "saving"
            ) {
                // handled elsewhere
            } else {
                st.state = "waiting".into();
                st.reason = unit.reason.clone();
                st.value = unit.value;
            }
        }
        if state.cooldown_until_us > now && st.state != "collecting" && st.state != "saved" {
            st.state = "cooling".into();
            st.reason = Some("COOLDOWN".into());
        }
    }

    fn update_rule_status(&mut self, ri: usize, now: u64) {
        let state = &mut self.rules[ri];
        let st = &mut state.status;
        st.last_evaluation_ago_ms = Some(0);
        if let Some((kind, reason)) = state.last_outcome.clone() {
            match kind.as_str() {
                "saved" => {
                    if matches!(st.state.as_str(), "disabled" | "paused" | "inactive") {
                        st.state = "saved".into();
                    }
                }
                "suppressed" => {
                    st.state = "suppressed".into();
                    st.reason = Some(reason);
                }
                _ => {}
            }
        }
        if state.cooldown_until_us > now && st.state == "waiting" {
            st.state = "cooling".into();
            st.reason = Some("COOLDOWN".into());
        }
        let mut chosen: Option<&UnitState> = None;
        let rank = |s: &str| match s {
            "collecting" => 6,
            "triggered" | "saving" | "saved" => 5,
            "suppressed" => 4,
            "insufficient" => 3,
            "waiting" => 2,
            _ => 1,
        };
        for u in state.units.values() {
            if chosen.is_none_or(|c| rank(&u.state) > rank(&c.state)) {
                chosen = Some(u);
            }
        }
        if let Some(u) = chosen
            && (rank(&u.state) > rank(&st.state)
                || matches!(st.state.as_str(), "disabled" | "paused"))
        {
            st.state = u.state.clone();
            st.reason = u.reason.clone();
            st.value = u.value;
            if let Some(o) = u.onset_us {
                st.onset_ago_ms = Some(now.saturating_sub(o) / 1000);
            }
        }
    }

    fn matching_keys(&self, index: &TickIndex<'_>, rule: &Rule) -> BTreeSet<Key> {
        let roots: Vec<Key> = match rule.target_kind.as_str() {
            "instance" => parse_key(&rule.target_name)
                .ok()
                .filter(|k| index.rows.contains_key(k))
                .into_iter()
                .collect(),
            "basename" => index
                .by_name
                .get(&rule.target_name.to_lowercase())
                .cloned()
                .unwrap_or_default(),
            _ => vec![],
        };
        if rule.scope == "tree" {
            let mut out = BTreeSet::new();
            let mut queue: VecDeque<Key> = roots.into_iter().collect();
            let mut visited = HashSet::new();
            while let Some(k) = queue.pop_front() {
                if !visited.insert(k) || !index.rows.contains_key(&k) {
                    continue;
                }
                if visited.len() > 4096 {
                    break;
                }
                out.insert(k);
                if let Some(children) = index.children.get(&k) {
                    queue.extend(children.iter().copied());
                }
            }
            out
        } else {
            roots.into_iter().collect()
        }
    }

    fn eval_disappear(
        &mut self,
        _h: &History,
        cur: &crate::history::Tick,
        index: &TickIndex<'_>,
        ri: usize,
        fence: u64,
        candidates: &mut Vec<PendingEvent>,
    ) -> Vec<Key> {
        let rule = self.rules[ri].rule.clone();
        let now = cur.frame.start;
        let complete = !cur.frame.incomplete && cur.unknown.is_empty();
        let present: HashSet<Key> = index.rows.keys().copied().collect();
        let matching: Vec<Key> = if rule.target_kind == "instance" {
            parse_key(&rule.target_name).ok().into_iter().collect()
        } else {
            self.matching_keys(index, &rule)
                .into_iter()
                .filter(|k| present.contains(k))
                .collect()
        };
        for k in &matching {
            if !self.rules[ri].units.contains_key(&Some(*k))
                && self.rules[ri].units.len() >= MAX_INSTANCES
            {
                self.rules[ri].status = RuleStatus {
                    state: "suppressed".into(),
                    reason: Some("STATE_LIMIT".into()),
                    value: None,
                    onset_ago_ms: None,
                    last_evaluation_ago_ms: Some(0),
                    next_eligible_in_ms: None,
                    coverage_limited: true,
                };
                continue;
            }
            self.rules[ri]
                .units
                .entry(Some(*k))
                .or_insert_with(|| UnitState {
                    key: Some(*k),
                    state: "waiting".into(),
                    reason: Some("WAIT_TARGET".into()),
                    ..Default::default()
                });
        }
        let keys: Vec<Key> = self.rules[ri].units.keys().filter_map(|k| *k).collect();
        let target_key = parse_key(&rule.target_name).ok();
        let mut cooldown_until = self.rules[ri].cooldown_until_us;
        let mut retired = Vec::new();
        for k in keys {
            if rule.target_kind == "instance" && Some(k) != target_key {
                continue;
            }
            let present_now = present.contains(&k);
            let Some(mut unit) = self.rules[ri].units.remove(&Some(k)) else {
                continue;
            };
            unit.last_eval_us = Some(now);
            let mut candidate: Option<PendingEvent> = None;
            if present_now {
                unit.seen_verified = true;
                unit.last_seen_us = Some(now);
                unit.missing_count = 0;
                unit.first_missing_us = None;
                unit.value = None;
                unit.coverage_limited = false;
                if unit.emitted {
                    unit.emitted = false;
                    unit.suppressed_episode = false;
                }
                unit.state = "collecting".into();
                unit.reason = Some("OBSERVED".into());
            } else if !unit.seen_verified {
                unit.state = "waiting".into();
                unit.reason = Some("WAIT_TARGET".into());
            } else if now < fence || !unit.last_seen_us.is_some_and(|t| t >= fence) {
                unit.missing_count = 0;
                unit.first_missing_us = None;
                unit.state = "waiting".into();
                unit.reason = Some("BELOW_FENCE".into());
            } else if !complete {
                unit.missing_count = 0;
                unit.first_missing_us = None;
                unit.state = "insufficient".into();
                unit.reason = Some("INCOMPLETE_SCAN".into());
                unit.coverage_limited = true;
            } else {
                unit.missing_count = unit.missing_count.saturating_add(1);
                if unit.missing_count == 1 {
                    unit.first_missing_us = Some(now);
                }
                if unit.missing_count >= 2 && !unit.emitted && !unit.suppressed_episode {
                    let detection = now;
                    let last_seen = unit.last_seen_us.unwrap_or(now);
                    retired.push(k);
                    if cooldown_until > detection {
                        unit.emitted = true;
                        unit.suppressed_episode = true;
                        unit.last_trigger_us = Some(detection);
                        unit.state = "suppressed".into();
                        unit.reason = Some("COOLDOWN".into());
                        unit.value = None;
                    } else {
                        unit.emitted = true;
                        unit.last_trigger_us = Some(detection);
                        unit.onset_us = Some(last_seen);
                        unit.value = None;
                        unit.state = "triggered".into();
                        unit.reason = Some("EPISODE".into());
                        cooldown_until = detection.saturating_add(rule.cooldown_min * 60 * S);
                        let target = if rule.target_kind == "instance" {
                            Some(rule.target_name.clone())
                        } else {
                            Some(k.0.to_string())
                        };
                        candidate = Some(PendingEvent {
                            rule_id: rule.id.clone(),
                            rule_revision: rule.revision,
                            rule_title: rule.title.clone(),
                            metric: "disappear".into(),
                            scope: rule.scope.clone(),
                            threshold: None,
                            notify: rule.notify,
                            value: None,
                            onset_us: Some(last_seen),
                            trigger_us: detection,
                            before_us: rule.before_s * S,
                            after_us: rule.after_s * S,
                            shortened: false,
                            coalesced: false,
                            target_name: target,
                            target_key: Some(format!("{}-{}", k.0, k.1)),
                            last_seen_us: Some(last_seen),
                            first_missing_us: unit.first_missing_us,
                        });
                    }
                } else if unit.missing_count == 1 {
                    unit.state = "collecting".into();
                    unit.reason = Some("MISSING_ONCE".into());
                } else if unit.state != "suppressed" && unit.state != "triggered" {
                    unit.state = "waiting".into();
                    unit.reason = Some("ABSENT".into());
                }
            }
            self.rules[ri].units.insert(Some(k), unit);
            if let Some(ev) = candidate {
                candidates.push(ev);
            }
        }
        self.rules[ri].cooldown_until_us = cooldown_until;
        retired
    }

    fn queue_event(&mut self, cur: &crate::history::Tick, mut event: PendingEvent) {
        if self.pending.is_some()
            && self
                .pending
                .as_ref()
                .is_some_and(|p| p.events.len() >= MAX_PENDING_EVENTS)
        {
            self.note_suppressed(&[event.rule_id.clone()], "QUEUE_FULL");
            return;
        }
        let requested_start = event.trigger_us.saturating_sub(event.before_us);
        let fence = self
            .rules
            .iter()
            .find(|r| r.rule.id == event.rule_id)
            .map(|r| {
                r.fence_us
                    .max(self.global_fence_us)
                    .max(self.segment_start_us)
            })
            .unwrap_or(self.global_fence_us.max(self.segment_start_us));
        let allowed_start = requested_start.max(fence);
        if allowed_start > event.trigger_us {
            self.note_suppressed(&[event.rule_id.clone()], "BELOW_FENCE");
            return;
        }
        let event_deadline = event.trigger_us.saturating_add(event.after_us);
        let event_rule_id = event.rule_id.clone();
        if self.pending.is_some() {
            let mut suppression: Option<&'static str> = None;
            {
                let pending = self.pending.as_mut().unwrap();
                if event.trigger_us > pending.deadline_us {
                    suppression = Some("INCOMPATIBLE_WINDOW");
                } else {
                    if allowed_start > pending.capture_start_us {
                        let oldest = pending
                            .events
                            .iter()
                            .filter_map(|e| e.onset_us.or(Some(e.trigger_us)))
                            .chain(std::iter::once(pending.first_trigger_us))
                            .min()
                            .unwrap_or(pending.first_trigger_us);
                        if allowed_start > oldest {
                            suppression = Some("INCOMPATIBLE_WINDOW");
                        } else {
                            pending.capture_start_us = allowed_start;
                            pending.truncated = true;
                            for e in &mut pending.events {
                                e.shortened = true;
                            }
                        }
                    } else if allowed_start < pending.capture_start_us {
                        event.shortened = true;
                    }
                    if suppression.is_none() {
                        if event_deadline > pending.deadline_us {
                            event.shortened = true;
                        }
                        if allowed_start > requested_start {
                            event.shortened = true;
                        }
                        event.coalesced = true;
                        pending.coalesced = true;
                        pending.events.push(event);
                    }
                }
            }
            if let Some(code) = suppression {
                self.note_suppressed(&[event_rule_id], code);
            }
            return;
        }
        if allowed_start > requested_start {
            event.shortened = true;
        }
        let rule_id = event.rule_id.clone();
        self.pending = Some(Pending {
            events: vec![event],
            capture_start_us: allowed_start,
            deadline_us: event_deadline,
            first_trigger_us: cur.frame.start,
            segment: cur.segment,
            generation: self.config_generation,
            truncated: false,
            coalesced: false,
        });
        if let Some(state) = self.rules.iter_mut().find(|s| s.rule.id == rule_id) {
            state.status.state = "triggered".into();
            state.status.reason = Some("EPISODE".into());
        }
    }
    fn finalize(&mut self, h: &History, interrupted: bool) -> Option<Capture> {
        let pending = self.pending.take()?;
        if pending.events.is_empty() {
            return None;
        }
        let rule_ids: Vec<String> = pending.events.iter().map(|e| e.rule_id.clone()).collect();
        let cutoff = if interrupted {
            self.last.map(|l| l.start).unwrap_or(pending.deadline_us)
        } else {
            pending.deadline_us
        };
        let mut selected: Vec<&Arc<crate::history::Tick>> = vec![];
        for t in &h.ticks {
            if t.frame.start < pending.capture_start_us {
                continue;
            }
            if t.frame.start > cutoff {
                break;
            }
            if t.segment != pending.segment {
                if selected.is_empty() {
                    continue;
                }
                break;
            }
            if let Some(prev) = selected.last()
                && (t.frame.seq != prev.frame.seq + 1
                    || t.segment != prev.segment
                    || span(prev.frame.start, t.frame.start).is_none())
            {
                break;
            }
            selected.push(t);
        }
        let Some(first) = selected.first().copied() else {
            self.note_suppressed(&rule_ids, "HISTORY_EVICTED");
            return None;
        };
        let last = *selected.last().unwrap();
        for e in &pending.events {
            if e.trigger_us < first.frame.start
                || e.trigger_us > last.frame.start
                || !selected.iter().any(|t| t.frame.start == e.trigger_us)
            {
                self.note_suppressed(&rule_ids, "HISTORY_EVICTED");
                return None;
            }
        }
        let mut truncated = pending.truncated;
        let mut events = pending.events;
        for e in &mut events {
            if first.frame.start > e.trigger_us.saturating_sub(e.before_us) {
                e.shortened = true;
                truncated = true;
            }
            if last.frame.start < e.trigger_us
                || last.frame.start < e.trigger_us.saturating_add(e.after_us)
            {
                e.shortened = true;
            }
        }
        let all_tails = events
            .iter()
            .all(|e| e.trigger_us.saturating_add(e.after_us) <= last.frame.start);
        let interrupted = interrupted || !all_tails;
        let capture = Capture {
            events,
            from_seq: first.frame.seq,
            to_seq: last.frame.seq,
            first_start_us: first.frame.start,
            last_start_us: last.frame.start,
            cutoff_us: cutoff,
            capture_start_us: pending.capture_start_us,
            anchor_us: pending.first_trigger_us,
            interrupted,
            truncated,
            segment: pending.segment,
            generation: pending.generation,
        };
        for id in &rule_ids {
            if let Some(state) = self.rules.iter_mut().find(|s| &s.rule.id == id) {
                state.status.state = "saving".into();
                state.status.reason = Some("SAVING".into());
            }
        }
        Some(capture)
    }
}

enum NumericEval {
    Value {
        value: f64,
        onset: u64,
        dt: u64,
        members: BTreeSet<Key>,
        point: bool,
    },
    Invalid(&'static str),
    InvalidCoverage(&'static str),
    Empty,
}

fn reset_numeric_unit(unit: &mut UnitState) {
    unit.accumulated_us = 0;
    unit.onset_us = None;
    unit.value = None;
    unit.low_since = None;
    unit.last_members.clear();
    if unit.state == "collecting" || unit.state == "insufficient" {
        unit.state = "waiting".into();
        unit.reason = Some("WAIT_TARGET".into());
    }
}

#[allow(clippy::too_many_arguments)]
fn apply_numeric(
    unit: &mut UnitState,
    eval: NumericEval,
    now: u64,
    duration_us: u64,
    threshold: f64,
    fence: u64,
    rule: &Rule,
    _session: &str,
    event: &mut Option<PendingEvent>,
    rule_cooldown: &mut u64,
) {
    match eval {
        NumericEval::Empty => {
            reset_numeric_unit(unit);
            unit.state = "waiting".into();
            unit.reason = Some("WAIT_TARGET".into());
            unit.last_eval_us = Some(now);
        }
        NumericEval::Invalid(reason) | NumericEval::InvalidCoverage(reason) => {
            let coverage = matches!(reason, "INCOMPLETE_ENUMERATION")
                || matches!(
                    reason,
                    "MISSING_COUNTERS" | "COUNTER_RESET" | "CORES_CHANGED" | "NO_PAIR"
                );
            reset_numeric_unit(unit);
            unit.state = "insufficient".into();
            unit.reason = Some(reason.into());
            unit.coverage_limited = coverage;
            unit.last_eval_us = Some(now);
            if reason == "BELOW_FENCE" || reason == "MEMBERSHIP_CHANGE" {
                unit.state = "waiting".into();
                unit.reason = Some(if reason == "BELOW_FENCE" {
                    "BELOW_FENCE".into()
                } else {
                    "BELOW_THRESHOLD".into()
                });
            }
        }
        NumericEval::Value {
            value,
            onset,
            dt,
            members,
            point,
        } => {
            let members_vec: Vec<Key> = members.into_iter().collect();
            if members_vec != unit.last_members && !unit.last_members.is_empty() {
                reset_numeric_unit(unit);
                unit.last_members = members_vec;
                unit.state = "waiting".into();
                unit.reason = Some("MEMBERSHIP_CHANGE".into());
                unit.last_eval_us = Some(now);
                return;
            }
            if unit.last_members.is_empty() {
                unit.last_members = members_vec;
            }
            unit.last_eval_us = Some(now);
            unit.coverage_limited = false;
            let high = value > threshold;
            if high {
                unit.value = Some(value);
                unit.low_since = None;
                if unit.emitted || unit.suppressed_episode {
                    if *rule_cooldown > now {
                        unit.state = "cooling".into();
                        unit.reason = Some("COOLDOWN".into());
                    } else {
                        unit.state = "cooling".into();
                        unit.reason = Some("REARM_WAIT".into());
                    }
                    return;
                }
                if unit.onset_us.is_none() {
                    unit.onset_us = Some(onset);
                    unit.accumulated_us = 0;
                }
                if point {
                    unit.accumulated_us = now.saturating_sub(unit.onset_us.unwrap_or(now));
                } else {
                    unit.accumulated_us = unit.accumulated_us.saturating_add(dt);
                }
                if unit.accumulated_us >= duration_us && now >= fence {
                    let detection = now;
                    let onset_us = unit.onset_us;
                    if *rule_cooldown > detection {
                        unit.emitted = true;
                        unit.suppressed_episode = true;
                        unit.last_trigger_us = Some(detection);
                        unit.state = "suppressed".into();
                        unit.reason = Some("COOLDOWN".into());
                    } else {
                        unit.emitted = true;
                        unit.last_trigger_us = Some(detection);
                        unit.state = "triggered".into();
                        unit.reason = Some("EPISODE".into());
                        *rule_cooldown = detection.saturating_add(rule.cooldown_min * 60 * S);
                        *event = Some(PendingEvent {
                            rule_id: rule.id.clone(),
                            rule_revision: rule.revision,
                            rule_title: rule.title.clone(),
                            metric: rule.condition.clone(),
                            scope: rule.scope.clone(),
                            threshold: rule.threshold,
                            notify: rule.notify,
                            value: Some(value),
                            onset_us,
                            trigger_us: detection,
                            before_us: rule.before_s * S,
                            after_us: rule.after_s * S,
                            shortened: false,
                            coalesced: false,
                            target_name: Some(rule.target_name.clone()),
                            target_key: unit.key.map(|k| format!("{}-{}", k.0, k.1)),
                            last_seen_us: None,
                            first_missing_us: None,
                        });
                    }
                } else {
                    unit.state = "collecting".into();
                    unit.reason = None;
                }
            } else {
                unit.value = Some(value);
                unit.accumulated_us = 0;
                unit.onset_us = None;
                if unit.emitted || unit.suppressed_episode {
                    let low_since = *unit.low_since.get_or_insert(now);
                    if now.saturating_sub(low_since) >= 5 * S {
                        unit.emitted = false;
                        unit.suppressed_episode = false;
                        unit.state = if *rule_cooldown > now {
                            "cooling".into()
                        } else {
                            "waiting".into()
                        };
                        unit.reason = Some(if *rule_cooldown > now {
                            "COOLDOWN".into()
                        } else {
                            "BELOW_THRESHOLD".into()
                        });
                    } else {
                        unit.state = "cooling".into();
                        unit.reason = Some(if *rule_cooldown > now {
                            "COOLDOWN".into()
                        } else {
                            "REARM_WAIT".into()
                        });
                    }
                } else {
                    unit.low_since = Some(now);
                    unit.state = "waiting".into();
                    unit.reason = Some("BELOW_THRESHOLD".into());
                }
            }
        }
    }
}

// ---------- Runner / worker ----------

enum Job {
    Save {
        snapshot: Arc<Snapshot>,
        events: Vec<EventRow>,
        title: String,
        interrupted: bool,
        generation: u64,
        rule_ids: Vec<String>,
        notify: bool,
    },
    Barrier(mpsc::SyncSender<()>),
}

#[derive(Clone, Debug)]
pub struct Outcome {
    pub snapshot_id: String,
    pub rule_ids: Vec<String>,
    pub notify: bool,
    pub code: &'static str,
}

#[derive(Default)]
struct WorkerStatus {
    saved: u64,
    suppressed: u64,
    pending: usize,
    last: String,
    last_code: String,
}

#[cfg(test)]
type BeforeDbHook = dyn Fn() + Send + Sync;
#[cfg(test)]
type BeforeDbSlot = Arc<Mutex<Option<Arc<BeforeDbHook>>>>;

pub struct Runner {
    pub engine: Engine,
    tx: Option<mpsc::SyncSender<Job>>,
    worker: Option<thread::JoinHandle<()>>,
    status: Arc<Mutex<WorkerStatus>>,
    outcomes: Arc<Mutex<VecDeque<Outcome>>>,
    generation: Arc<AtomicU64>,
    dir: PathBuf,
    #[cfg(test)]
    before_db: BeforeDbSlot,
}
impl Runner {
    pub fn new(dir: PathBuf, session: String, cfg: Config, now_us: u64) -> io::Result<Self> {
        let (tx, rx) = mpsc::sync_channel::<Job>(4);
        let status = Arc::new(Mutex::new(WorkerStatus::default()));
        let outcomes = Arc::new(Mutex::new(VecDeque::new()));
        let generation = Arc::new(AtomicU64::new(0));
        #[cfg(test)]
        let before_db: BeforeDbSlot = Arc::new(Mutex::new(None));
        #[cfg(test)]
        let worker_before_db = before_db.clone();
        let worker_status = status.clone();
        let worker_outcomes = outcomes.clone();
        let worker_generation = generation.clone();
        let worker_dir = dir.clone();
        let worker = thread::Builder::new()
            .name("mnemis-watch".into())
            .spawn(move || {
                for job in rx {
                    match job {
                        Job::Barrier(reply) => {
                            let _ = reply.send(());
                        }
                        Job::Save {
                            snapshot,
                            events,
                            title,
                            interrupted,
                            generation: job_generation,
                            rule_ids,
                            notify,
                        } => {
                            if worker_generation.load(Ordering::SeqCst) != job_generation {
                                let mut st = worker_status.lock().unwrap();
                                st.pending = st.pending.saturating_sub(1);
                                st.suppressed += 1;
                                st.last = "Suppressed · CANCELLED".into();
                                st.last_code = "CANCELLED".into();
                                drop(st);
                                worker_outcomes.lock().unwrap().push_back(Outcome {
                                    snapshot_id: format!("{:032x}", snapshot.id()),
                                    rule_ids,
                                    notify: false,
                                    code: "CANCELLED",
                                });
                                continue;
                            }
                            #[cfg(test)]
                            {
                                let hook = worker_before_db.lock().unwrap().clone();
                                if let Some(hook) = hook {
                                    hook();
                                }
                            }
                            let result = Library::open(&worker_dir).and_then(|mut db| {
                                db.save_watch_checked(
                                    &snapshot,
                                    &title,
                                    &events,
                                    interrupted,
                                    Some((job_generation, worker_generation.as_ref())),
                                )
                            });
                            let mut st = worker_status.lock().unwrap();
                            st.pending = st.pending.saturating_sub(1);
                            match result {
                                Ok(receipt) => {
                                    st.saved += 1;
                                    st.last = "Saved · Watch".into();
                                    st.last_code = "SAVED".into();
                                    drop(st);
                                    worker_outcomes.lock().unwrap().push_back(Outcome {
                                        snapshot_id: receipt.id,
                                        rule_ids,
                                        notify,
                                        code: "SAVED",
                                    });
                                }
                                Err(e) => {
                                    let message = e.to_string();
                                    let cancelled = message.starts_with("WATCH_CANCELLED");
                                    let code = if cancelled {
                                        "CANCELLED"
                                    } else if message.contains("Automatic snapshot limit") {
                                        "LIMIT"
                                    } else if message.contains("Library limit")
                                        || message.contains("Queue is full")
                                        || message.contains("Not enough space")
                                    {
                                        "STORE_FULL"
                                    } else {
                                        "WRITE_ERROR"
                                    };
                                    st.suppressed += 1;
                                    st.last = format!("Suppressed · {code}");
                                    st.last_code = code.into();
                                    drop(st);
                                    worker_outcomes.lock().unwrap().push_back(Outcome {
                                        snapshot_id: format!("{:032x}", snapshot.id()),
                                        rule_ids,
                                        notify: false,
                                        code,
                                    });
                                }
                            }
                        }
                    }
                }
            })?;
        let initial_cooldowns =
            if cfg.degraded || !dir.join("history.sqlite3").try_exists().unwrap_or(false) {
                Vec::new()
            } else {
                Library::open(&dir)
                    .and_then(|db| db.watch_state_with_cooldowns(crate::win::utc()))
                    .map(|(_, _, _, cooldowns)| cooldowns)
                    .unwrap_or_default()
            };
        let mut engine = Engine::new(session);
        if cfg.degraded {
            engine.degraded = true;
        } else {
            engine.configure_loaded(cfg, now_us, &initial_cooldowns);
        }
        generation.store(engine.config_generation, Ordering::SeqCst);
        Ok(Self {
            engine,
            tx: Some(tx),
            worker: Some(worker),
            status,
            outcomes,
            generation,
            dir,
            #[cfg(test)]
            before_db,
        })
    }
    #[cfg(test)]
    pub(crate) fn set_before_db_hook(&self, hook: impl Fn() + Send + Sync + 'static) {
        *self.before_db.lock().unwrap() = Some(Arc::new(hook));
    }
    pub fn configure(&mut self, cfg: Config, now_us: u64) {
        self.configure_loaded(cfg, now_us, &[]);
    }
    pub fn configure_loaded(&mut self, cfg: Config, now_us: u64, cooldowns: &[(String, u64)]) {
        if cfg.degraded {
            self.engine.degraded = true;
            self.generation.fetch_add(1, Ordering::SeqCst);
            if self.engine.pending.is_some() {
                self.engine.configure(
                    Config {
                        enabled: false,
                        rules: vec![],
                        degraded: true,
                    },
                    now_us,
                );
            }
        } else {
            self.engine.configure_loaded(cfg, now_us, cooldowns);
            self.generation
                .store(self.engine.config_generation, Ordering::SeqCst);
        }
        self.fence_worker();
    }
    fn fence_worker(&self) {
        if let Some(tx) = &self.tx {
            let (done_tx, done_rx) = mpsc::sync_channel(1);
            if tx.try_send(Job::Barrier(done_tx)).is_ok() {
                let _ = done_rx.recv_timeout(Duration::from_secs(2));
            }
        }
    }
    pub fn interrupt(&mut self, h: &History, now_us: u64, cancel: bool) {
        let captures = self.engine.interrupt(h, now_us, cancel);
        self.submit(h, captures);
    }
    pub fn observe(&mut self, h: &History, machine_priority: bool) {
        let captures = self.engine.step(h);
        if machine_priority && !captures.is_empty() {
            for capture in captures {
                let ids: Vec<String> = capture.events.iter().map(|e| e.rule_id.clone()).collect();
                self.engine.note_suppressed(&ids, "MACHINE_PRIORITY");
            }
            return;
        }
        self.submit(h, captures);
    }
    fn submit(&mut self, h: &History, captures: Vec<Capture>) {
        for capture in captures {
            let rule_ids: Vec<String> = capture.events.iter().map(|e| e.rule_id.clone()).collect();
            let notify = capture.events.iter().any(|e| e.notify);
            let (from, to) = match h.interval(capture.from_seq, capture.to_seq) {
                Ok(_) => (capture.from_seq, capture.to_seq),
                Err(_) => {
                    self.engine.note_suppressed(&rule_ids, "HISTORY_EVICTED");
                    continue;
                }
            };
            let mut snapshot = match h.freeze(from, to, None) {
                Ok(s) => s,
                Err(e) => {
                    let code = if e.to_string().contains("16 MiB") {
                        "STORE_FULL"
                    } else {
                        "HISTORY_EVICTED"
                    };
                    self.engine.note_suppressed(&rule_ids, code);
                    continue;
                }
            };
            // Strip guard ticks and anything outside the capture window.
            let ticks: Vec<_> = snapshot
                .data
                .ticks
                .iter()
                .filter(|t| {
                    t.frame.start >= capture.capture_start_us
                        && t.frame.start
                            <= last_allowed(
                                capture.interrupted,
                                capture.cutoff_us,
                                capture.last_start_us,
                            )
                        && t.segment == capture.segment
                })
                .cloned()
                .collect();
            let Some((first_seq, first_start)) =
                ticks.first().map(|t| (t.frame.seq, t.frame.start))
            else {
                self.engine.note_suppressed(&rule_ids, "HISTORY_EVICTED");
                continue;
            };
            if first_seq != capture.from_seq
                || ticks.last().map(|t| t.frame.seq) != Some(capture.to_seq)
            {
                self.engine.note_suppressed(&rule_ids, "HISTORY_EVICTED");
                continue;
            }
            snapshot.data.ticks = ticks.into();
            // Keep only cards referenced by the retained visible ticks and their ancestors.
            let mut keep = HashSet::new();
            for t in &snapshot.data.ticks {
                for (k, _) in &t.rows {
                    let mut cursor = Some(*k);
                    for _ in 0..64 {
                        let Some(key) = cursor else { break };
                        if !keep.insert(key) {
                            break;
                        }
                        cursor = snapshot.data.cards.get(&key).and_then(|c| c.parent);
                    }
                }
            }
            snapshot.data.cards.retain(|k, _| keep.contains(k));
            let rows: Vec<EventRow> = capture
                .events
                .iter()
                .map(|e| EventRow {
                    rule_id: e.rule_id.clone(),
                    rule_revision: e.rule_revision,
                    rule_title: e.rule_title.clone(),
                    metric: e.metric.clone(),
                    scope: e.scope.clone(),
                    threshold: e.threshold,
                    value: e.value,
                    onset_offset_us: e.onset_us.map(|o| o.saturating_sub(first_start)),
                    detection_offset_us: e.trigger_us.saturating_sub(first_start),
                    last_seen_offset_us: e.last_seen_us.map(|o| o.saturating_sub(first_start)),
                    first_missing_offset_us: e
                        .first_missing_us
                        .map(|o| o.saturating_sub(first_start)),
                    shortened: e.shortened,
                    coalesced: e.coalesced,
                    interrupted: capture.interrupted,
                    truncated: capture.truncated,
                    target_name: e.target_name.clone(),
                    target_key: e.target_key.clone(),
                    notify: e.notify,
                })
                .collect();
            let title = if capture.events.len() == 1 {
                format!("Watch · {}", capture.events[0].rule_title)
            } else {
                format!(
                    "Watch · {} +{}",
                    capture.events[0].rule_title,
                    capture.events.len() - 1
                )
            };
            let title: String = title.chars().take(120).collect();
            if let Some(tx) = &self.tx {
                let job = Job::Save {
                    snapshot: Arc::new(snapshot),
                    events: rows,
                    title,
                    interrupted: capture.interrupted,
                    generation: capture.generation,
                    rule_ids: rule_ids.clone(),
                    notify,
                };
                match tx.try_send(job) {
                    Ok(()) => {
                        if let Ok(mut st) = self.status.lock() {
                            st.pending += 1;
                        }
                        for id in &rule_ids {
                            let _ = id;
                        }
                    }
                    Err(_) => {
                        self.engine.note_suppressed(&rule_ids, "QUEUE_FULL");
                    }
                }
            } else {
                self.engine.note_suppressed(&rule_ids, "QUEUE_FULL");
            }
        }
    }
    pub fn poll_outcomes(&mut self, now_us: u64) -> Vec<Outcome> {
        let mut out = vec![];
        loop {
            let next = self.outcomes.lock().ok().and_then(|mut q| q.pop_front());
            let Some(outcome) = next else { break };
            match outcome.code {
                "SAVED" => self.engine.note_saved(&outcome.rule_ids),
                code => self.engine.note_suppressed(&outcome.rule_ids, code),
            }
            let _ = now_us;
            out.push(outcome);
        }
        out
    }
    pub fn pending(&self) -> bool {
        self.engine.pending.is_some() || self.status.lock().map(|s| s.pending > 0).unwrap_or(false)
    }
    pub fn diagnostics(&self, now_us: u64) -> Value {
        let mut value = self.engine.statuses(now_us);
        if let Ok(st) = self.status.lock() {
            value["workerSaved"] = json!(st.saved);
            value["workerSuppressed"] = json!(st.suppressed);
            value["workerPending"] = json!(st.pending);
            value["workerLast"] = json!(st.last);
            value["workerLastCode"] = json!(st.last_code);
        }
        value
    }
    pub fn dir(&self) -> &PathBuf {
        &self.dir
    }
}
impl Drop for Runner {
    fn drop(&mut self) {
        self.tx.take();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn last_allowed(interrupted: bool, cutoff_us: u64, last_start_us: u64) -> u64 {
    if interrupted {
        last_start_us
    } else {
        cutoff_us
    }
}

pub fn freeze_watch_snapshot(h: &History, capture: &Capture) -> io::Result<Snapshot> {
    let mut snapshot = h.freeze(capture.from_seq, capture.to_seq, None)?;
    snapshot.data.ticks.retain(|t| {
        t.frame.start >= capture.capture_start_us && t.frame.start <= capture.cutoff_us
    });
    Ok(snapshot)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::win::{Counters, Frame, Raw};
    use rusqlite::params;

    fn rid(n: u32) -> String {
        format!("{:032x}", n)
    }

    fn session() -> String {
        "a".repeat(32)
    }

    #[allow(clippy::too_many_arguments)]
    fn rule(
        n: u32,
        target_kind: &str,
        target_name: &str,
        target_session: &str,
        scope: &str,
        condition: &str,
        threshold: Option<u64>,
        duration_s: u64,
        before_s: u64,
        after_s: u64,
        cooldown_min: u64,
    ) -> Rule {
        Rule {
            id: rid(n),
            revision: 1,
            version: WATCH_VERSION,
            title: format!("Rule {n}"),
            enabled: true,
            target_kind: target_kind.into(),
            target_name: target_name.into(),
            target_session: target_session.into(),
            scope: scope.into(),
            condition: condition.into(),
            threshold,
            duration_s,
            before_s,
            after_s,
            cooldown_min,
            notify: false,
        }
    }

    fn engine_with(rules: Vec<Rule>, now_us: u64) -> Engine {
        let mut e = Engine::new(session());
        e.configure(
            Config {
                enabled: true,
                rules,
                degraded: false,
            },
            now_us,
        );
        e
    }

    #[allow(clippy::too_many_arguments)]
    fn proc_row(
        pid: u32,
        born: u64,
        parent: u32,
        name: &str,
        t: u64,
        cpu: u64,
        mem_mib: Option<u64>,
        io: Option<[u64; 2]>,
    ) -> Raw {
        Raw {
            pid,
            parent,
            name: name.into(),
            sample: Some((
                born,
                Counters {
                    at: t,
                    cpu,
                    mem: mem_mib.map(|m| [m << 20, m << 19]),
                    io,
                },
            )),
        }
    }

    fn tick(h: &mut History, seq: u64, rows: Vec<Raw>, incomplete: bool, boundary: bool) {
        tick_at(h, seq, seq, rows, incomplete, boundary);
    }

    fn tick_at(
        h: &mut History,
        seq: u64,
        at_s: u64,
        rows: Vec<Raw>,
        incomplete: bool,
        boundary: bool,
    ) {
        let t = at_s * S;
        h.push(
            Frame {
                seq,
                start: t,
                end: t + 100,
                utc: 10_000_000 + at_s * 10_000_000,
                cores: 4,
                system: Some([at_s * 1_000_000, 0, at_s * 800_000]),
                ram: Some([4 << 30, 8 << 30, 50, 100]),
                rows,
                incomplete,
                ..Default::default()
            },
            boundary,
        );
    }

    fn cpu_history(rates: &[Option<u64>]) -> History {
        let mut h = History::new().unwrap();
        let mut cumulative = 0u64;
        for (i, rate) in rates.iter().enumerate() {
            let seq = i as u64;
            let t = seq * S;
            if let Some(rate) = rate {
                cumulative = cumulative.saturating_add(rate * 400_000);
                tick(
                    &mut h,
                    seq,
                    vec![proc_row(
                        10,
                        5,
                        0,
                        "game.exe",
                        t,
                        cumulative,
                        Some(100),
                        Some([0, 0]),
                    )],
                    false,
                    false,
                );
            } else {
                tick(&mut h, seq, vec![], false, false);
            }
        }
        h
    }

    fn run_engine(engine: &mut Engine, h: &History) -> Vec<Capture> {
        let mut out = vec![];
        for i in 0..h.ticks.len() {
            let mut partial = History::new().unwrap();
            partial.id = h.id;
            for t in h.ticks.iter().take(i + 1) {
                partial.ticks.push_back(t.clone());
            }
            partial.cards = h.cards.clone();
            out.extend(engine.step(&partial));
        }
        out
    }

    #[test]
    fn pw02_cpu_threshold_duration_missing_pair_and_memory_onset() {
        // Exactly 85 is not above the strict 85 threshold.
        // Make all pairs after tick 0 exactly 85%.
        let mut h = History::new().unwrap();
        let mut cum = 0u64;
        for i in 0..=12u64 {
            let t = i * S;
            if i > 0 {
                cum += 85 * 400_000;
            }
            tick(
                &mut h,
                i,
                vec![proc_row(
                    10,
                    5,
                    0,
                    "game.exe",
                    t,
                    cum,
                    Some(100),
                    Some([0, 0]),
                )],
                false,
                false,
            );
        }
        let mut engine = engine_with(
            vec![rule(
                1,
                "basename",
                "game.exe",
                "",
                "instance",
                "cpu",
                Some(85),
                10,
                30,
                10,
                5,
            )],
            0,
        );
        assert!(
            run_engine(&mut engine, &h).is_empty(),
            "exact threshold must not trigger"
        );

        // 86% for 9 s, one missing pair, then 10 valid seconds emits once.
        let mut rates = vec![Some(10)];
        rates.extend(std::iter::repeat_n(Some(86), 9));
        rates.push(None);
        rates.push(Some(10));
        rates.push(Some(10));
        rates.extend(std::iter::repeat_n(Some(86), 10));
        rates.extend(std::iter::repeat_n(Some(90), 25));
        let h2 = cpu_history(&rates);
        let mut engine2 = engine_with(
            vec![rule(
                1,
                "basename",
                "game.exe",
                "",
                "instance",
                "cpu",
                Some(85),
                10,
                30,
                10,
                5,
            )],
            0,
        );
        let caps = run_engine(&mut engine2, &h2);
        assert_eq!(caps.len(), 1);
        let cap = &caps[0];
        assert_eq!(cap.events.len(), 1);
        let ev = &cap.events[0];
        assert_eq!(ev.metric, "cpu");
        assert!(ev.value.unwrap() > 85.0);
        // Onset is the beginning of the first high interval, detection 10 s later.
        assert_eq!(ev.trigger_us - ev.onset_us.unwrap(), 10 * S);

        // Memory point reading starts the timer at the first qualifying observation.
        let mut h3 = History::new().unwrap();
        for i in 0..=4u64 {
            let t = i * S;
            let mem = if i >= 1 { 200 } else { 50 };
            tick(
                &mut h3,
                i,
                vec![proc_row(
                    10,
                    5,
                    0,
                    "game.exe",
                    t,
                    0,
                    Some(mem),
                    Some([0, 0]),
                )],
                false,
                false,
            );
        }
        let mut engine3 = engine_with(
            vec![rule(
                1,
                "basename",
                "game.exe",
                "",
                "instance",
                "memory",
                Some(100),
                2,
                30,
                0,
                5,
            )],
            0,
        );
        let caps3 = run_engine(&mut engine3, &h3);
        assert_eq!(caps3.len(), 1);
        assert_eq!(caps3[0].events[0].onset_us, Some(S));
        assert_eq!(caps3[0].events[0].trigger_us, 3 * S);
        assert!(!caps3[0].events[0].shortened);
    }

    #[test]
    fn pw03_group_sum_simultaneous_memory_dedupe_and_incomplete_scans() {
        // Two 3500 MiB instances at the same tick trigger aggregate 6144.
        let mut h = History::new().unwrap();
        for i in 0..=2u64 {
            let t = i * S;
            tick(
                &mut h,
                i,
                vec![
                    proc_row(10, 1, 0, "game.exe", t, 0, Some(3500), Some([0, 0])),
                    proc_row(11, 2, 0, "game.exe", t, 0, Some(3500), Some([0, 0])),
                ],
                false,
                false,
            );
        }
        let mut e = engine_with(
            vec![rule(
                1,
                "basename",
                "game.exe",
                "",
                "aggregate",
                "memory",
                Some(6144),
                1,
                30,
                0,
                5,
            )],
            0,
        );
        let caps = run_engine(&mut e, &h);
        assert_eq!(caps.len(), 1);
        assert!(caps[0].events[0].value.unwrap() > 6144.0);

        // Separate peaks on different ticks must not add.
        let mut h2 = History::new().unwrap();
        for i in 0..=3u64 {
            let t = i * S;
            let (a, b) = if i % 2 == 0 { (3500, 100) } else { (100, 3500) };
            tick(
                &mut h2,
                i,
                vec![
                    proc_row(10, 1, 0, "game.exe", t, 0, Some(a), Some([0, 0])),
                    proc_row(11, 2, 0, "game.exe", t, 0, Some(b), Some([0, 0])),
                ],
                false,
                false,
            );
        }
        let mut e2 = engine_with(
            vec![rule(
                1,
                "basename",
                "game.exe",
                "",
                "aggregate",
                "memory",
                Some(6144),
                1,
                30,
                0,
                5,
            )],
            0,
        );
        assert!(run_engine(&mut e2, &h2).is_empty());

        // Nested matching descendants are counted once in tree scope.
        let mut h3 = History::new().unwrap();
        for i in 0..=1u64 {
            let t = i * S;
            tick(
                &mut h3,
                i,
                vec![
                    proc_row(10, 1, 0, "match.exe", t, 0, Some(600), Some([0, 0])),
                    proc_row(11, 2, 10, "match.exe", t, 0, Some(600), Some([0, 0])),
                ],
                false,
                false,
            );
        }
        let mut e3 = engine_with(
            vec![rule(
                1,
                "basename",
                "match.exe",
                "",
                "tree",
                "memory",
                Some(1500),
                1,
                30,
                0,
                5,
            )],
            0,
        );
        assert!(
            run_engine(&mut e3, &h3).is_empty(),
            "double counting nested match"
        );

        // Incomplete enumeration and unknown identities suppress group memory.
        let mut h4 = History::new().unwrap();
        for i in 0..=2u64 {
            let t = i * S;
            let mut rows = vec![
                proc_row(10, 1, 0, "game.exe", t, 0, Some(3500), Some([0, 0])),
                proc_row(11, 2, 0, "game.exe", t, 0, Some(3500), Some([0, 0])),
            ];
            if i == 1 {
                rows.push(Raw {
                    pid: 99,
                    parent: 0,
                    name: "hidden.exe".into(),
                    sample: None,
                });
            }
            tick(&mut h4, i, rows, i == 2, false);
        }
        let mut e4 = engine_with(
            vec![rule(
                1,
                "basename",
                "game.exe",
                "",
                "aggregate",
                "memory",
                Some(6144),
                1,
                30,
                0,
                5,
            )],
            0,
        );
        assert!(run_engine(&mut e4, &h4).is_empty());
    }

    #[test]
    fn pw04_disappearance_needs_two_complete_scans_and_verified_observation() {
        let mut h = History::new().unwrap();
        // tick 0,1 present; tick 2,3 absent complete; tick 4..13 context.
        for i in 0..=13u64 {
            let t = i * S;
            let rows = if i <= 1 {
                vec![proc_row(10, 1, 0, "gone.exe", t, 0, Some(10), Some([0, 0]))]
            } else {
                vec![]
            };
            tick(&mut h, i, rows, false, false);
        }
        let r = rule(
            1,
            "instance",
            "10-1",
            &session(),
            "instance",
            "disappear",
            None,
            1,
            30,
            10,
            5,
        );
        let mut e = engine_with(vec![r.clone()], 0);
        let caps = run_engine(&mut e, &h);
        assert_eq!(caps.len(), 1);
        let ev = &caps[0].events[0];
        assert_eq!(ev.metric, "disappear");
        assert_eq!(ev.last_seen_us, Some(S));
        assert_eq!(ev.first_missing_us, Some(2 * S));
        assert_eq!(ev.trigger_us, 3 * S);
        assert_eq!(caps[0].from_seq, 0);
        assert_eq!(caps[0].to_seq, 13);

        // One missing scan followed by a present scan never triggers.
        let mut h2 = History::new().unwrap();
        for i in 0..=4u64 {
            let t = i * S;
            let rows = if i == 2 {
                vec![]
            } else {
                vec![proc_row(10, 1, 0, "gone.exe", t, 0, Some(10), Some([0, 0]))]
            };
            tick(&mut h2, i, rows, false, false);
        }
        let mut e2 = engine_with(vec![r.clone()], 0);
        assert!(run_engine(&mut e2, &h2).is_empty());

        // Unknown/incomplete scan resets missing evidence.
        let mut h3 = History::new().unwrap();
        for i in 0..=5u64 {
            let t = i * S;
            let mut rows = if i == 0 {
                vec![proc_row(10, 1, 0, "gone.exe", t, 0, Some(10), Some([0, 0]))]
            } else {
                vec![]
            };
            if i == 2 {
                rows.push(Raw {
                    pid: 77,
                    parent: 0,
                    name: "hidden.exe".into(),
                    sample: None,
                });
            }
            tick(&mut h3, i, rows, false, false);
        }
        let mut e3 = engine_with(vec![r.clone()], 0);
        assert!(run_engine(&mut e3, &h3).is_empty());

        // Never observed target does not trigger.
        let mut h4 = History::new().unwrap();
        for i in 0..=5u64 {
            tick(&mut h4, i, vec![], false, false);
        }
        let mut e4 = engine_with(vec![r.clone()], 0);
        assert!(run_engine(&mut e4, &h4).is_empty());

        // New process with the same PID (new creation time) is a distinct key.
        let mut h5 = History::new().unwrap();
        for i in 0..=12u64 {
            let t = i * S;
            let rows = if i == 0 {
                vec![proc_row(10, 1, 0, "gone.exe", t, 0, Some(10), Some([0, 0]))]
            } else {
                vec![proc_row(10, 2, 0, "gone.exe", t, 0, Some(10), Some([0, 0]))]
            };
            tick(&mut h5, i, rows, false, false);
        }
        let mut e5 = engine_with(vec![r.clone()], 0);
        let caps5 = run_engine(&mut e5, &h5);
        // Old key 10-1 disappears after two complete absent scans; new key 10-2 is observed.
        assert_eq!(caps5.len(), 1);
        assert_eq!(caps5[0].events[0].rule_id, r.id);
        assert!(caps5[0].events[0].last_seen_us.is_some());
        let new_rule = rule(
            2,
            "instance",
            "10-2",
            &session(),
            "instance",
            "disappear",
            None,
            1,
            30,
            10,
            5,
        );
        let mut e6 = engine_with(vec![new_rule], 0);
        assert!(run_engine(&mut e6, &h5).is_empty());
    }

    #[test]
    fn pw04_disappearance_retires_completed_keys_and_churns_beyond_limit() {
        let r = rule(
            1,
            "basename",
            "churn.exe",
            "",
            "instance",
            "disappear",
            None,
            1,
            30,
            10,
            5,
        );
        let mut h = History::new().unwrap();
        let mut engine = engine_with(vec![r.clone()], 0);
        let mut captures = vec![];
        let rows: Vec<Raw> = (1..=256u32)
            .map(|pid| {
                proc_row(
                    pid,
                    pid as u64,
                    0,
                    "churn.exe",
                    0,
                    0,
                    Some(10),
                    Some([0, 0]),
                )
            })
            .collect();
        tick(&mut h, 0, rows, false, false);
        captures.extend(engine.step(&h));
        for i in 1..=12u64 {
            tick(&mut h, i, vec![], false, false);
            captures.extend(engine.step(&h));
            if i == 2 {
                assert!(
                    engine.rules[0].units.is_empty(),
                    "confirmed exits retire all completed keys including cooldown-suppressed ones"
                );
            }
        }
        assert_eq!(captures.len(), 1);
        assert_eq!(captures[0].events[0].trigger_us, 2 * S);
        assert_eq!(captures[0].events[0].metric, "disappear");
        // The cooldown expires at 302 s. A new key present at 310 s and missing at
        // 311 and 312 must be captured at 312, not hidden behind a full state map.
        for i in 13..=309u64 {
            tick(&mut h, i, vec![], false, false);
            captures.extend(engine.step(&h));
        }
        tick(
            &mut h,
            310,
            vec![proc_row(
                999,
                999,
                0,
                "churn.exe",
                310 * S,
                0,
                Some(10),
                Some([0, 0]),
            )],
            false,
            false,
        );
        captures.extend(engine.step(&h));
        for i in 311..=322u64 {
            tick(&mut h, i, vec![], false, false);
            captures.extend(engine.step(&h));
        }
        assert_eq!(
            captures.len(),
            2,
            "new episode after cooldown must be captured"
        );
        assert_eq!(captures[1].events[0].trigger_us, 312 * S);
        assert_eq!(captures[1].events[0].target_key.as_deref(), Some("999-999"));
        assert!(engine.rules[0].units.is_empty());

        // Sequential churn through 300 distinct keys never exhausts the 256-slot map.
        let mut churn = History::new().unwrap();
        let mut engine = engine_with(vec![r], 0);
        let mut seq = 0u64;
        let mut total_captures = 0usize;
        for round in 0..300u32 {
            let pid = 10_000 + round;
            let at = seq;
            tick(
                &mut churn,
                seq,
                vec![proc_row(
                    pid,
                    pid as u64,
                    0,
                    "churn.exe",
                    at * S,
                    0,
                    Some(10),
                    Some([0, 0]),
                )],
                false,
                false,
            );
            total_captures += engine.step(&churn).len();
            seq += 1;
            for _ in 0..2 {
                tick(&mut churn, seq, vec![], false, false);
                total_captures += engine.step(&churn).len();
                seq += 1;
            }
            assert!(
                engine.rules[0].units.is_empty(),
                "round {round} key must be retired after confirmed absence"
            );
        }
        assert!(total_captures >= 1);
    }

    #[test]
    fn pw02_restart_restores_cooldown_expires_and_edit_clears() {
        let dir = std::env::temp_dir().join(format!(
            "mnemis-watch-cooldown-{:032x}",
            crate::win::uuid().unwrap()
        ));
        let draft = RuleDraft {
            title: "Long memory".into(),
            enabled: true,
            target_kind: "basename".into(),
            target_name: "game.exe".into(),
            target_session: String::new(),
            scope: "instance".into(),
            condition: "memory".into(),
            threshold: Some(50),
            duration_s: 5,
            before_s: 0,
            after_s: 0,
            cooldown_min: 60,
            notify: false,
        };
        let mut db = Library::open(&dir).unwrap();
        db.set_watch_config(true, 0).unwrap();
        let stored = db.create_watch_rule(&draft).unwrap();
        // Persist a real cooldown through the normal save path.
        let mut sh = History::new().unwrap();
        tick(
            &mut sh,
            0,
            vec![proc_row(
                10,
                5,
                0,
                "game.exe",
                0,
                0,
                Some(200),
                Some([0, 0]),
            )],
            false,
            false,
        );
        let snap = sh.overview().unwrap();
        let event = EventRow {
            rule_id: stored.id.clone(),
            rule_revision: stored.revision,
            rule_title: stored.title.clone(),
            metric: "memory".into(),
            scope: "instance".into(),
            threshold: Some(50),
            value: Some(70.0),
            onset_offset_us: Some(0),
            detection_offset_us: 1_000_000,
            last_seen_offset_us: None,
            first_missing_offset_us: None,
            shortened: false,
            coalesced: false,
            interrupted: false,
            truncated: false,
            target_name: Some("game.exe".into()),
            target_key: None,
            notify: false,
        };
        db.save_watch(&snap, "Watch · Long memory", &[event], false)
            .unwrap();
        // Simulate restart at minute 6: move the persisted deadline and shared
        // five-minute auto-rate stamp six minutes into the past.
        let six_minutes = 6 * 60 * 10_000_000u64;
        {
            let conn = rusqlite::Connection::open(dir.join("history.sqlite3")).unwrap();
            conn.execute(
                "UPDATE watch_rule SET cooldown_until=cooldown_until-?1 WHERE id=?2",
                params![i64::try_from(six_minutes).unwrap(), &stored.id],
            )
            .unwrap();
            conn.execute(
                "UPDATE auto_rate SET stamp=stamp-?1",
                [i64::try_from(six_minutes).unwrap()],
            )
            .unwrap();
        }
        let (enabled, _, rules, cooldowns) =
            db.watch_state_with_cooldowns(crate::win::utc()).unwrap();
        assert!(enabled);
        assert!(!cooldowns.is_empty());
        let mut runner = Runner::new(dir.clone(), session(), Config::default(), 0).unwrap();
        runner.configure_loaded(
            Config {
                enabled,
                rules: rules.clone(),
                degraded: false,
            },
            0,
            &cooldowns,
        );
        let mut h = History::new().unwrap();
        for i in 0..=5u64 {
            tick(
                &mut h,
                i,
                vec![proc_row(
                    10,
                    5,
                    0,
                    "game.exe",
                    i * S,
                    0,
                    Some(200),
                    Some([0, 0]),
                )],
                false,
                false,
            );
            runner.observe(&h, false);
        }
        // Rule cooldown suppresses the episode even though the shared five-minute
        // limit has expired; no pending job/outcome and no new snapshot.
        assert!(runner.engine.pending.is_none());
        assert!(
            runner
                .engine
                .statuses(5 * S)
                .to_string()
                .contains("COOLDOWN"),
            "{}",
            runner.engine.statuses(5 * S)
        );
        std::thread::sleep(std::time::Duration::from_millis(120));
        assert!(runner.poll_outcomes(5 * S).is_empty());
        assert_eq!(db.list().unwrap().len(), 1);
        // After the persisted deadline expires (and low rearm), a fresh episode saves.
        for i in 6..=11u64 {
            tick(
                &mut h,
                i,
                vec![proc_row(
                    10,
                    5,
                    0,
                    "game.exe",
                    i * S,
                    0,
                    Some(10),
                    Some([0, 0]),
                )],
                false,
                false,
            );
            runner.observe(&h, false);
        }
        for (seq, at) in (12u64..).zip(3300..=3305u64) {
            tick_at(
                &mut h,
                seq,
                at,
                vec![proc_row(
                    10,
                    5,
                    0,
                    "game.exe",
                    at * S,
                    0,
                    Some(200),
                    Some([0, 0]),
                )],
                false,
                false,
            );
            runner.observe(&h, false);
        }
        let start = std::time::Instant::now();
        let mut outcomes = vec![];
        while outcomes.is_empty() && start.elapsed() < std::time::Duration::from_secs(3) {
            std::thread::sleep(std::time::Duration::from_millis(20));
            outcomes.extend(runner.poll_outcomes(3305 * S));
        }
        assert_eq!(outcomes.len(), 1, "expired cooldown allows a new save");
        assert_eq!(outcomes[0].code, "SAVED");
        assert!(!outcomes[0].notify);
        assert_eq!(db.list().unwrap().len(), 2);
        drop(runner);
        // Editing the rule clears the persisted cooldown and the in-memory deadline
        // on the next configure, so a new revision can trigger immediately.
        let edited = db
            .update_watch_rule(
                &stored.id,
                stored.revision,
                &RuleDraft {
                    title: "Edited long memory".into(),
                    ..draft.clone()
                },
            )
            .unwrap();
        assert!(edited.revision > stored.revision);
        let (enabled, _, rules, cooldowns) =
            db.watch_state_with_cooldowns(crate::win::utc()).unwrap();
        assert!(cooldowns.is_empty());
        let mut engine = Engine::new(session());
        let now = 4000 * S;
        engine.configure_loaded(
            Config {
                enabled,
                rules,
                degraded: false,
            },
            now,
            &cooldowns,
        );
        let mut edit_history = History::new().unwrap();
        let mut caps = vec![];
        for (index, at) in (4000..=4005u64).enumerate() {
            tick_at(
                &mut edit_history,
                index as u64,
                at,
                vec![proc_row(
                    10,
                    5,
                    0,
                    "game.exe",
                    at * S,
                    0,
                    Some(200),
                    Some([0, 0]),
                )],
                false,
                false,
            );
            caps.extend(engine.step(&edit_history));
        }
        assert_eq!(caps.len(), 1, "edit must clear persisted cooldown");
        assert_eq!(caps[0].events[0].trigger_us, 4005 * S);
        assert_eq!(caps[0].events[0].rule_revision, edited.revision);
        drop(db);
        let _ = std::fs::remove_file(dir.join("history.sqlite3"));
        let _ = std::fs::remove_dir(&dir);
    }

    #[test]
    fn pw06_runner_race_cancels_stale_jobs_without_save_or_notification() {
        use std::sync::Barrier;
        fn setup(label: &str) -> (PathBuf, Library, Rule, Runner, Arc<Barrier>, Arc<Barrier>) {
            let dir = std::env::temp_dir().join(format!(
                "mnemis-watch-race-{label}-{:032x}",
                crate::win::uuid().unwrap()
            ));
            let mut db = Library::open(&dir).unwrap();
            db.set_watch_config(true, 0).unwrap();
            let draft = RuleDraft {
                title: "Guarded".into(),
                enabled: true,
                target_kind: "basename".into(),
                target_name: "game.exe".into(),
                target_session: String::new(),
                scope: "instance".into(),
                condition: "memory".into(),
                threshold: Some(50),
                duration_s: 1,
                before_s: 0,
                after_s: 0,
                cooldown_min: 5,
                notify: true,
            };
            let stored = db.create_watch_rule(&draft).unwrap();
            let mut runner = Runner::new(
                dir.clone(),
                session(),
                Config {
                    enabled: true,
                    rules: vec![stored.clone()],
                    degraded: false,
                },
                0,
            )
            .unwrap();
            let entered = Arc::new(Barrier::new(2));
            let release = Arc::new(Barrier::new(2));
            let entered_hook = entered.clone();
            let release_hook = release.clone();
            runner.set_before_db_hook(move || {
                entered_hook.wait();
                release_hook.wait();
            });
            let mut h = History::new().unwrap();
            for i in 0..=1u64 {
                tick(
                    &mut h,
                    i,
                    vec![proc_row(
                        10,
                        5,
                        0,
                        "game.exe",
                        i * S,
                        0,
                        Some(200),
                        Some([0, 0]),
                    )],
                    false,
                    false,
                );
                runner.observe(&h, false);
            }
            entered.wait();
            (dir, db, stored, runner, entered, release)
        }
        fn cleanup(dir: &PathBuf) {
            let _ = std::fs::remove_file(dir.join("history.sqlite3"));
            let _ = std::fs::remove_dir(dir);
        }
        fn outcome(runner: &mut Runner, now: u64) -> Outcome {
            let start = std::time::Instant::now();
            while start.elapsed() < std::time::Duration::from_secs(3) {
                let out = runner.poll_outcomes(now);
                if let Some(first) = out.into_iter().next() {
                    return first;
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            panic!("no worker outcome");
        }

        // Rapid global off/on: DB opt-in is true again and the rule is unchanged, so
        // only the in-transaction generation check can reject the stale job.
        let (dir, mut db, stored, mut runner, _entered, release) = setup("offon");
        let rev = db.watch_config().unwrap().1;
        let rev = db.set_watch_config(false, rev).unwrap();
        db.set_watch_config(true, rev).unwrap();
        assert_eq!(db.list().unwrap().len(), 0);
        let generation = runner.generation.clone();
        let before = generation.load(Ordering::SeqCst);
        let cfg = Config {
            enabled: true,
            rules: vec![stored.clone()],
            degraded: false,
        };
        std::thread::scope(|scope| {
            let configure = scope.spawn(|| runner.configure(cfg, S));
            let start = std::time::Instant::now();
            while generation.load(Ordering::SeqCst) == before
                && start.elapsed() < std::time::Duration::from_secs(2)
            {
                std::thread::yield_now();
            }
            assert_ne!(
                generation.load(Ordering::SeqCst),
                before,
                "configure updated the generation before the fence"
            );
            release.wait();
            configure.join().unwrap();
        });
        let result = outcome(&mut runner, 2 * S);
        assert_eq!(result.code, "CANCELLED");
        assert!(!result.notify);
        assert_eq!(db.list().unwrap().len(), 0);
        let rate: i64 = rusqlite::Connection::open(dir.join("history.sqlite3"))
            .unwrap()
            .query_row("SELECT count(*) FROM auto_rate", [], |r| r.get(0))
            .unwrap();
        assert_eq!(rate, 0, "cancelled job did not reserve quota");
        drop(runner);
        drop(db);
        cleanup(&dir);

        // Rule deletion while the job is between validation and SQLite access.
        let (dir, mut db, stored, mut runner, _entered, release) = setup("delete");
        db.delete_watch_rule(&stored.id, stored.revision).unwrap();
        let generation = runner.generation.clone();
        let before = generation.load(Ordering::SeqCst);
        let cfg = Config {
            enabled: true,
            rules: vec![],
            degraded: false,
        };
        std::thread::scope(|scope| {
            let configure = scope.spawn(|| runner.configure(cfg, S));
            let start = std::time::Instant::now();
            while generation.load(Ordering::SeqCst) == before
                && start.elapsed() < std::time::Duration::from_secs(2)
            {
                std::thread::yield_now();
            }
            assert_ne!(generation.load(Ordering::SeqCst), before);
            release.wait();
            configure.join().unwrap();
        });
        let result = outcome(&mut runner, 2 * S);
        assert_eq!(result.code, "CANCELLED");
        assert!(!result.notify);
        assert_eq!(db.list().unwrap().len(), 0);
        let rate: i64 = rusqlite::Connection::open(dir.join("history.sqlite3"))
            .unwrap()
            .query_row("SELECT count(*) FROM auto_rate", [], |r| r.get(0))
            .unwrap();
        assert_eq!(rate, 0);
        drop(runner);
        drop(db);
        cleanup(&dir);

        // Full worker queue: the fence barrier cannot be enqueued, but the active job
        // still validates opt-in and generation inside its write transaction.
        let (dir, mut db, stored, mut runner, _entered, release) = setup("full");
        for _ in 0..4 {
            let (tx, _rx) = mpsc::sync_channel(1);
            runner
                .tx
                .as_ref()
                .unwrap()
                .try_send(Job::Barrier(tx))
                .unwrap();
        }
        let rev = db.watch_config().unwrap().1;
        db.set_watch_config(false, rev).unwrap();
        let cfg = Config {
            enabled: false,
            rules: vec![stored.clone()],
            degraded: false,
        };
        runner.configure(cfg, S);
        release.wait();
        let result = outcome(&mut runner, 2 * S);
        assert_eq!(result.code, "CANCELLED");
        assert!(!result.notify);
        assert_eq!(db.list().unwrap().len(), 0);
        let rate: i64 = rusqlite::Connection::open(dir.join("history.sqlite3"))
            .unwrap()
            .query_row("SELECT count(*) FROM auto_rate", [], |r| r.get(0))
            .unwrap();
        assert_eq!(rate, 0);
        drop(runner);
        drop(db);
        cleanup(&dir);
    }

    #[test]
    fn pw05_fence_context_window_and_final_frame_offsets() {
        // Grid 0..130 s; high CPU starts at tick 90..100, detector fires at T=100 s.
        let mut h = History::new().unwrap();
        let mut cum = 0u64;
        for i in 0..=130u64 {
            let t = i * S;
            if i > 0 {
                let high = (91..=100).contains(&i);
                cum += if high { 90 * 400_000 } else { 10 * 400_000 };
            }
            tick(
                &mut h,
                i,
                vec![proc_row(
                    10,
                    5,
                    0,
                    "game.exe",
                    t,
                    cum,
                    Some(100),
                    Some([0, 0]),
                )],
                false,
                false,
            );
        }
        let r = rule(
            1,
            "basename",
            "game.exe",
            "",
            "instance",
            "cpu",
            Some(85),
            10,
            30,
            10,
            5,
        );
        // Fence at 82 s via configure time.
        let mut engine = engine_with(vec![r], 82 * S);
        let caps = run_engine(&mut engine, &h);
        assert_eq!(caps.len(), 1);
        let cap = &caps[0];
        assert_eq!(cap.events[0].trigger_us, 100 * S);
        assert_eq!(cap.first_start_us, 82 * S);
        assert_eq!(cap.last_start_us, 110 * S);
        assert_eq!(cap.events[0].trigger_us - cap.first_start_us, 18 * S);
        assert!(cap.events[0].shortened, "short pre-context must be flagged");
        assert!(cap.truncated);
        assert!(!cap.interrupted);
        // Frozen snapshot keeps exactly the eligible ticks, no guard ticks and no legacy marker.
        let frozen = freeze_watch_snapshot(&h, cap).unwrap();
        assert_eq!(frozen.marker(), None);
        let starts: Vec<u64> = frozen.view().ticks.iter().map(|t| t.frame.start).collect();
        assert_eq!(starts.first(), Some(&(82 * S)));
        assert_eq!(starts.last(), Some(&(110 * S)));
        assert!(starts.iter().all(|t| *t >= 82 * S && *t <= 110 * S));
        // Report v1 projection has no legacy marks for a watch snapshot.
        let report = crate::report::Report::project(&frozen, 82, 110, 0).unwrap();
        assert!(report.preview(0, 0)["marks"].as_array().unwrap().is_empty());

        // Zero tail finalizes at detection including the trigger sample.
        let r0 = rule(
            2,
            "basename",
            "game.exe",
            "",
            "instance",
            "cpu",
            Some(85),
            10,
            30,
            0,
            5,
        );
        let mut engine0 = engine_with(vec![r0], 0);
        let caps0 = run_engine(&mut engine0, &h);
        assert_eq!(caps0.len(), 1);
        assert_eq!(caps0[0].last_start_us, 100 * S);
        assert_eq!(caps0[0].events[0].trigger_us, 100 * S);

        // Gap at 104 finalizes the pre-gap part as interrupted.
        let mut hg = History::new().unwrap();
        let mut cum = 0u64;
        for i in 0..=112u64 {
            let t = i * S;
            if i == 104 {
                continue;
            }
            if i > 0 {
                let high = (91..=103).contains(&i);
                cum += if high { 90 * 400_000 } else { 10 * 400_000 };
            }
            tick(
                &mut hg,
                i,
                vec![proc_row(
                    10,
                    5,
                    0,
                    "game.exe",
                    t,
                    cum,
                    Some(100),
                    Some([0, 0]),
                )],
                false,
                false,
            );
        }
        let mut eg = engine_with(
            vec![rule(
                1,
                "basename",
                "game.exe",
                "",
                "instance",
                "cpu",
                Some(85),
                10,
                30,
                10,
                5,
            )],
            0,
        );
        let capsg = run_engine(&mut eg, &hg);
        assert_eq!(capsg.len(), 1);
        assert!(capsg[0].interrupted);
        assert!(capsg[0].last_start_us < 104 * S);
        assert!(capsg[0].events[0].shortened);
    }

    #[test]
    fn pw06_coalescing_keeps_deadline_and_rejects_incompatible_fence() {
        let mut h = History::new().unwrap();
        let mut cum = 0u64;
        for i in 0..=150u64 {
            let t = i * S;
            if i > 0 {
                let high = (91..=100).contains(&i);
                cum += if high { 90 * 400_000 } else { 10 * 400_000 };
            }
            let rows = vec![
                proc_row(10, 5, 0, "game.exe", t, cum, Some(100), Some([0, 0])),
                proc_row(20, 6, 0, "other.exe", t, cum, Some(100), Some([0, 0])),
            ];
            tick(&mut h, i, rows, false, false);
        }
        let r1 = rule(
            1,
            "basename",
            "game.exe",
            "",
            "instance",
            "cpu",
            Some(85),
            10,
            30,
            10,
            5,
        );
        // Second rule enabled at 105 s, triggers at 110 s during the tail.
        let r2 = rule(
            2,
            "basename",
            "other.exe",
            "",
            "instance",
            "cpu",
            Some(85),
            10,
            5,
            10,
            5,
        );
        let mut engine = engine_with(vec![r1, r2], 0);
        // Simulate new fence for r2 mid-tail by reconfiguring at 105 s before tick 106.
        let mut caps = vec![];
        for i in 0..=130usize {
            let mut partial = History::new().unwrap();
            partial.id = h.id;
            for t in h.ticks.iter().take(i + 1) {
                partial.ticks.push_back(t.clone());
            }
            partial.cards = h.cards.clone();
            if i == 105 {
                let rule1 = engine
                    .rules
                    .iter()
                    .find(|r| r.rule.id == rid(1))
                    .unwrap()
                    .rule
                    .clone();
                let mut rule2 = engine
                    .rules
                    .iter()
                    .find(|r| r.rule.id == rid(2))
                    .unwrap()
                    .rule
                    .clone();
                rule2.revision = 2;
                engine.configure(
                    Config {
                        enabled: true,
                        rules: vec![rule1, rule2],
                        degraded: false,
                    },
                    105 * S,
                );
            }
            caps.extend(engine.step(&partial));
        }
        // New config cancels pending first episode; r2 only starts after its 105 s fence.
        assert!(
            caps.is_empty()
                || caps.iter().all(|c| c
                    .events
                    .iter()
                    .all(|e| e.rule_id != rid(2) || e.trigger_us >= 115 * S))
        );

        // Same-sample coalescing and deterministic ordering.
        let mut h2 = History::new().unwrap();
        let mut cum = 0u64;
        for i in 0..=130u64 {
            let t = i * S;
            if i > 0 {
                let high = (91..=100).contains(&i);
                cum += if high { 90 * 400_000 } else { 10 * 400_000 };
            }
            tick(
                &mut h2,
                i,
                vec![
                    proc_row(10, 5, 0, "game.exe", t, cum, Some(100), Some([0, 0])),
                    proc_row(20, 6, 0, "other.exe", t, cum, Some(100), Some([0, 0])),
                ],
                false,
                false,
            );
        }
        let a = rule(
            1,
            "basename",
            "game.exe",
            "",
            "instance",
            "cpu",
            Some(85),
            10,
            30,
            10,
            5,
        );
        let b = rule(
            2,
            "basename",
            "other.exe",
            "",
            "instance",
            "cpu",
            Some(85),
            10,
            30,
            20,
            5,
        );
        let mut e2 = engine_with(vec![a, b], 0);
        let caps2 = run_engine(&mut e2, &h2);
        assert_eq!(caps2.len(), 1);
        assert_eq!(caps2[0].events.len(), 2);
        assert_eq!(caps2[0].events[0].rule_id, rid(1));
        assert_eq!(caps2[0].events[1].rule_id, rid(2));
        assert!(caps2[0].events[1].coalesced);
        assert!(
            caps2[0].events[1].shortened,
            "later rule tail is shorter than requested"
        );
        assert_eq!(caps2[0].last_start_us, 110 * S);
    }

    #[test]
    fn runner_persists_pw05_capture_without_legacy_marker_and_offsets() {
        let dir = std::env::temp_dir().join(format!(
            "mnemis-watch-runner-{:032x}",
            crate::win::uuid().unwrap()
        ));
        let draft = RuleDraft {
            title: "Rule 1".into(),
            enabled: true,
            target_kind: "basename".into(),
            target_name: "game.exe".into(),
            target_session: String::new(),
            scope: "instance".into(),
            condition: "cpu".into(),
            threshold: Some(85),
            duration_s: 10,
            before_s: 30,
            after_s: 10,
            cooldown_min: 5,
            notify: false,
        };
        let db = Library::open(&dir).unwrap();
        let mut db = db;
        db.set_watch_config(true, 0).unwrap();
        let stored = db.create_watch_rule(&draft).unwrap();
        drop(db);
        let mut runner = Runner::new(
            dir.clone(),
            session(),
            Config {
                enabled: true,
                rules: vec![stored],
                degraded: false,
            },
            82 * S,
        )
        .unwrap();
        let mut h = History::new().unwrap();
        let mut cum = 0u64;
        let mut outcomes = vec![];
        for i in 0..=130u64 {
            let t = i * S;
            if i > 0 {
                let high = (91..=100).contains(&i);
                cum += if high { 90 * 400_000 } else { 10 * 400_000 };
            }
            tick(
                &mut h,
                i,
                vec![proc_row(
                    10,
                    5,
                    0,
                    "game.exe",
                    t,
                    cum,
                    Some(100),
                    Some([0, 0]),
                )],
                false,
                false,
            );
            runner.observe(&h, false);
            outcomes.extend(runner.poll_outcomes(t));
        }
        let start = std::time::Instant::now();
        while outcomes.is_empty() && start.elapsed() < std::time::Duration::from_secs(5) {
            std::thread::sleep(std::time::Duration::from_millis(20));
            outcomes.extend(runner.poll_outcomes(130 * S));
        }
        assert_eq!(outcomes.len(), 1, "expected one durable watch save");
        assert_eq!(outcomes[0].code, "SAVED");
        assert!(!outcomes[0].notify);
        drop(runner);
        let db = Library::open(&dir).unwrap();
        let entries = db.list().unwrap();
        assert_eq!(entries.len(), 1);
        assert!(entries[0].title.starts_with("Watch · Rule 1"));
        assert_eq!(db.auto_kind(&entries[0].id).unwrap(), Some("watch".into()));
        assert_eq!(
            db.auto_info(&entries[0].id).unwrap(),
            Some((0, false, false))
        );
        let snap = db.load(&entries[0].id).unwrap();
        assert!(snap.marker().is_none());
        let starts: Vec<u64> = snap.view().ticks.iter().map(|t| t.frame.start).collect();
        assert_eq!(starts.first(), Some(&(82 * S)));
        assert_eq!(starts.last(), Some(&(110 * S)));
        let events = db.watch_events(&entries[0].id).unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].detection_offset_us, 18 * S);
        assert_eq!(events[0].onset_offset_us, Some(8 * S));
        assert!(events[0].shortened);
        assert!(events[0].truncated);
        assert!(!events[0].interrupted);
        assert!(!events[0].coalesced);
        let report =
            crate::report::Report::project(&snap, snap.bounds().0, snap.bounds().1, 0).unwrap();
        assert!(report.preview(0, 0)["marks"].as_array().unwrap().is_empty());
        let card = crate::analysis::card_projection(snap.view(), None, None, false).unwrap();
        assert!(!card.to_string().contains("Rule 1"));
        drop(db);
        let _ = std::fs::remove_file(dir.join("history.sqlite3"));
        let _ = std::fs::remove_dir(dir);
    }

    #[test]
    fn pw02_rearm_cooling_and_opt_out_cancel_pending() {
        // Memory rule after=0 so each eligible episode produces an immediate capture.
        let r = rule(
            1,
            "basename",
            "game.exe",
            "",
            "instance",
            "memory",
            Some(100),
            5,
            30,
            0,
            5,
        );
        let mut h = History::new().unwrap();
        let mut captures = vec![];
        let mut engine = engine_with(vec![r.clone()], 0);
        // High from tick 0..=5 triggers at tick 5 (5 s); sustained high after cooldown never retriggers.
        for i in 0..=310u64 {
            let t = i * S;
            tick(
                &mut h,
                i,
                vec![proc_row(
                    10,
                    5,
                    0,
                    "game.exe",
                    t,
                    0,
                    Some(200),
                    Some([0, 0]),
                )],
                false,
                false,
            );
            captures.extend(engine.step(&h));
        }
        assert_eq!(captures.len(), 1);
        // Five uninterrupted low seconds rearm; cooldown has elapsed so a new high episode triggers.
        for i in 311..=316u64 {
            let t = i * S;
            tick(
                &mut h,
                i,
                vec![proc_row(10, 5, 0, "game.exe", t, 0, Some(10), Some([0, 0]))],
                false,
                false,
            );
            captures.extend(engine.step(&h));
        }
        for i in 317..=321u64 {
            let t = i * S;
            tick(
                &mut h,
                i,
                vec![proc_row(10, 5, 0, "game.exe", t, 0, Some(10), Some([0, 0]))],
                false,
                false,
            );
            captures.extend(engine.step(&h));
        }
        for i in 322..=327u64 {
            let t = i * S;
            tick(
                &mut h,
                i,
                vec![proc_row(
                    10,
                    5,
                    0,
                    "game.exe",
                    t,
                    0,
                    Some(200),
                    Some([0, 0]),
                )],
                false,
                false,
            );
            captures.extend(engine.step(&h));
        }
        assert_eq!(captures.len(), 2);

        // Cooldown suppression: rearm, then an episode during cooldown is suppressed once, not retried.
        let mut h2 = History::new().unwrap();
        let mut e2 = engine_with(vec![r.clone()], 0);
        let mut caps2 = vec![];
        for i in 0..=70u64 {
            let t = i * S;
            let mem = if i <= 5 {
                200
            } else if i <= 11 {
                10
            } else {
                200
            };
            tick(
                &mut h2,
                i,
                vec![proc_row(
                    10,
                    5,
                    0,
                    "game.exe",
                    t,
                    0,
                    Some(mem),
                    Some([0, 0]),
                )],
                false,
                false,
            );
            caps2.extend(e2.step(&h2));
        }
        assert_eq!(caps2.len(), 1, "cooling episode must not retry");
        assert!(e2.statuses(70 * S).to_string().contains("COOLDOWN"));

        // Opt-out cancels a pending capture with explicit CANCELLED and emits nothing afterward.
        let rx = rule(
            1,
            "basename",
            "game.exe",
            "",
            "instance",
            "memory",
            Some(100),
            5,
            30,
            10,
            5,
        );
        let mut h3 = History::new().unwrap();
        let mut e3 = engine_with(vec![rx], 0);
        let mut caps3 = vec![];
        for i in 0..=5u64 {
            let t = i * S;
            tick(
                &mut h3,
                i,
                vec![proc_row(
                    10,
                    5,
                    0,
                    "game.exe",
                    t,
                    0,
                    Some(200),
                    Some([0, 0]),
                )],
                false,
                false,
            );
            caps3.extend(e3.step(&h3));
        }
        assert!(caps3.is_empty());
        e3.configure(
            Config {
                enabled: false,
                rules: vec![],
                degraded: false,
            },
            6 * S,
        );
        caps3.extend(e3.interrupt(&h3, 6 * S, false));
        for i in 6..=25u64 {
            let t = i * S;
            tick(
                &mut h3,
                i,
                vec![proc_row(
                    10,
                    5,
                    0,
                    "game.exe",
                    t,
                    0,
                    Some(200),
                    Some([0, 0]),
                )],
                false,
                false,
            );
            caps3.extend(e3.step(&h3));
        }
        assert!(caps3.is_empty());
        assert!(e3.statuses(25 * S).to_string().contains("CANCELLED"));

        // Session-bound instance rule is inactive after a recorder restart and does not run.
        let inst = rule(
            9,
            "instance",
            "10-5",
            &"b".repeat(32),
            "instance",
            "memory",
            Some(1),
            1,
            30,
            5,
            5,
        );
        let mut e4 = engine_with(vec![inst], 0);
        let mut h4 = History::new().unwrap();
        tick(
            &mut h4,
            0,
            vec![proc_row(10, 5, 0, "old.exe", 0, 0, Some(200), Some([0, 0]))],
            false,
            false,
        );
        assert!(e4.step(&h4).is_empty());
        assert!(e4.statuses(S).to_string().contains("SESSION_CHANGED"));
    }

    #[test]
    fn validation_rejects_paths_wildcards_limits_and_presets_are_disabled() {
        let base = RuleDraft {
            title: "Watch app".into(),
            enabled: false,
            target_kind: "basename".into(),
            target_name: "app.exe".into(),
            target_session: String::new(),
            scope: "instance".into(),
            condition: "cpu".into(),
            threshold: Some(50),
            duration_s: 5,
            before_s: 30,
            after_s: 10,
            cooldown_min: 5,
            notify: false,
        };
        assert!(validate_rule_fields(&base).is_ok());
        for bad in [
            "C:\\app.exe",
            "sub/app.exe",
            "a*.exe",
            "a?.exe",
            "a|b.exe",
            "app[1].exe",
            "",
        ] {
            let mut d = base.clone();
            d.target_name = bad.into();
            assert!(validate_rule_fields(&d).is_err(), "{bad}");
        }
        let mut d = base.clone();
        d.condition = "disappear".into();
        d.scope = "aggregate".into();
        assert!(validate_rule_fields(&d).is_err());
        d.scope = "instance".into();
        d.threshold = Some(1);
        assert!(validate_rule_fields(&d).is_err());
        d.threshold = None;
        assert!(validate_rule_fields(&d).is_ok());
        let mut d = base.clone();
        d.threshold = Some(100);
        assert!(validate_rule_fields(&d).is_err());
        d.threshold = Some(0);
        assert!(validate_rule_fields(&d).is_err());
        let mut d = base.clone();
        d.target_kind = "instance".into();
        d.target_name = "12-34".into();
        d.target_session = session();
        assert!(validate_rule_fields(&d).is_ok());
        d.scope = "aggregate".into();
        assert!(validate_rule_fields(&d).is_err());
        let p = presets();
        assert_eq!(p.as_array().unwrap().len(), 5);
        for preset in p.as_array().unwrap() {
            assert_eq!(preset["draft"]["enabled"], false);
        }
    }
}
