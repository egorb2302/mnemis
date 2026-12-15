use crate::{
    history::{Key, Tick, cpu, machine, pct, span},
    snapshot::Snapshot,
};
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    io::{self, Error, ErrorKind},
};

pub const MIN_COMPARE_US: u64 = 3_000_000;
pub const MIN_COVERAGE: f64 = 80.0;
pub const CARD_BUDGET: usize = 1200;
const MIB: f64 = 1_048_576.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window {
    pub start: u64,
    pub end: u64,
}
impl Window {
    pub fn len(&self) -> u64 {
        self.end.saturating_sub(self.start)
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    fn overlap(&self, a: u64, b: u64) -> u64 {
        let lo = self.start.max(a);
        let hi = self.end.min(b);
        hi.saturating_sub(lo)
    }
}

#[derive(Clone, Default, Debug)]
pub struct ProcWindow {
    pub cpu_integral: f64,
    pub cpu_us: u64,
    pub mem_peak: Option<u64>,
    pub mem_us: u64,
    pub mem_samples: u32,
    pub first_seen: Option<u64>,
    pub last_seen: Option<u64>,
    pub samples: u32,
    pub io_bytes_mib: [f64; 2],
    pub io_us: [u64; 2],
}
impl ProcWindow {
    pub fn contribution(&self, duration: u64) -> Option<f64> {
        (duration > 0 && self.cpu_us > 0).then(|| self.cpu_integral / duration as f64)
    }
    pub fn cpu_coverage(&self, duration: u64) -> f64 {
        coverage(self.cpu_us, duration)
    }
    pub fn memory_coverage(&self, duration: u64) -> f64 {
        coverage(self.mem_us, duration)
    }
    pub fn io_rate(&self, dir: usize) -> Option<f64> {
        (self.io_us[dir] > 0).then(|| self.io_bytes_mib[dir] * 1e6 / self.io_us[dir] as f64)
    }
    pub fn io_coverage(&self, dir: usize, duration: u64) -> f64 {
        coverage(self.io_us[dir], duration)
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CpuSpan {
    pub start_ms: u64,
    pub end_ms: u64,
    pub cpu: Option<f64>,
    pub gap: bool,
}

#[derive(Clone, Debug)]
pub struct WindowAnalysis {
    pub window: Window,
    pub sys_integral: f64,
    pub sys_us: u64,
    pub sys_peak: Option<f64>,
    pub sys_peak_span: Option<(u64, u64)>,
    pub ram_min: Option<u64>,
    pub ram_us: u64,
    pub commit_peak: Option<f64>,
    pub commit_us: u64,
    pub proc_peak: Option<u32>,
    pub proc_us: u64,
    pub enum_us: u64,
    pub io_integral: [f64; 2],
    pub io_val_us: [u64; 2],
    pub io_complete_us: [u64; 2],
    pub io_partial: bool,
    pub io_peak: Option<f64>,
    pub io_peak_seen: bool,
    pub procs: BTreeMap<Key, ProcWindow>,
    pub spans: Vec<(u64, u64, Option<f64>, bool)>,
    pub pair_count: u32,
    pub instant: Option<u64>,
    pub instant_proc_peak: Option<u32>,
    pub instant_ram: Option<u64>,
    pub instant_commit: Option<f64>,
    pub instant_procs: BTreeMap<Key, (Option<u64>, Option<u64>)>,
}
impl WindowAnalysis {
    pub fn cpu_mean(&self) -> Option<f64> {
        (self.sys_us > 0).then(|| self.sys_integral / self.sys_us as f64)
    }
    pub fn cpu_coverage(&self, duration: u64) -> f64 {
        coverage(self.sys_us, duration)
    }
    pub fn ram_min_mib(&self) -> Option<f64> {
        self.ram_min.map(|v| v as f64 / MIB)
    }
    pub fn ram_coverage(&self, duration: u64) -> f64 {
        coverage(self.ram_us, duration)
    }
    pub fn commit_coverage(&self, duration: u64) -> f64 {
        coverage(self.commit_us, duration)
    }
    pub fn process_coverage(&self, duration: u64) -> f64 {
        coverage(self.proc_us, duration)
    }
    pub fn enumeration_coverage(&self, duration: u64) -> f64 {
        coverage(self.enum_us, duration)
    }
    pub fn io_rate(&self, dir: usize) -> Option<f64> {
        (self.io_val_us[dir] > 0).then(|| self.io_integral[dir] / self.io_val_us[dir] as f64)
    }
    pub fn io_coverage(&self, dir: usize, duration: u64) -> f64 {
        coverage(self.io_complete_us[dir], duration)
    }
}

pub fn coverage(valid: u64, total: u64) -> f64 {
    if total == 0 {
        80.0
    } else {
        (100.0 * valid as f64 / total as f64).clamp(0.0, 100.0)
    }
}

pub fn analyze_window(h: &crate::history::History, w: Window) -> WindowAnalysis {
    let mut out = WindowAnalysis {
        window: w,
        sys_integral: 0.0,
        sys_us: 0,
        sys_peak: None,
        sys_peak_span: None,
        ram_min: None,
        ram_us: 0,
        commit_peak: None,
        commit_us: 0,
        proc_peak: None,
        proc_us: 0,
        enum_us: 0,
        io_integral: [0.0; 2],
        io_val_us: [0; 2],
        io_complete_us: [0; 2],
        io_partial: false,
        io_peak: None,
        io_peak_seen: false,
        procs: BTreeMap::new(),
        spans: Vec::new(),
        pair_count: 0,
        instant: None,
        instant_proc_peak: None,
        instant_ram: None,
        instant_commit: None,
        instant_procs: BTreeMap::new(),
    };
    if w.end <= w.start {
        let tick = h.ticks.iter().find(|t| t.frame.start == w.start);
        if let Some(t) = tick {
            out.instant = Some(w.start);
            out.instant_ram = t.frame.ram.map(|r| r[0]);
            out.ram_min = out.instant_ram;
            out.instant_commit = t.frame.ram.and_then(|r| pct(r[2], r[3]));
            out.commit_peak = out.instant_commit;
            if !t.frame.incomplete {
                out.instant_proc_peak = Some((t.rows.len() + t.unknown.len()) as u32);
                out.proc_peak = out.instant_proc_peak;
            }
            for (k, v) in &t.rows {
                out.instant_procs.insert(*k, (v.mem.map(|m| m[0]), None));
                let p = out.procs.entry(*k).or_default();
                p.samples = 1;
                p.mem_peak = v.mem.map(|m| m[0]);
                p.mem_samples = 1;
            }
        }
        return out;
    }
    let ticks = &h.ticks;
    if ticks.is_empty() {
        return out;
    }
    let start_idx = ticks
        .partition_point(|t| t.frame.start < w.start)
        .saturating_sub(1);
    let mut last_span_end = w.start;
    for idx in start_idx..ticks.len() {
        let cur = &ticks[idx];
        let prev = idx.checked_sub(1).map(|i| &ticks[i]);
        if let Some(p) = prev {
            if p.frame.start >= w.end {
                break;
            }
        } else if cur.frame.start > w.end {
            break;
        }
        if let Some(p) = prev {
            let dt = w.overlap(p.frame.start, cur.frame.start);
            if dt > 0 {
                process_pair(p, cur, dt, &mut out);
                let span_start = p.frame.start.max(w.start);
                let span_end = cur.frame.start.min(w.end);
                if span_start < span_end {
                    last_span_end = last_span_end.max(span_end);
                    let adjacent =
                        p.segment == cur.segment && span(p.frame.start, cur.frame.start).is_some();
                    let cpu_value =
                        if adjacent && p.frame.cores == cur.frame.cores && cur.frame.cores > 0 {
                            p.frame
                                .system
                                .zip(cur.frame.system)
                                .and_then(|(a, b)| machine(a, b))
                        } else {
                            None
                        };
                    out.spans.push((span_start, span_end, cpu_value, !adjacent));
                }
            }
        }
        if cur.frame.start > w.start && cur.frame.start <= w.end {
            process_point(prev, cur, &mut out);
        }
    }
    // Include the tail up to the window end when the source has no pair there.
    if last_span_end < w.end
        && let Some(last) = out.spans.last_mut()
        && !last.3
        && last.2.is_some()
        && last.1 == last_span_end
    {
        // The grid normally ends on a tick start. Keep the axis honest if it does not.
        last.1 = w.end;
    }
    if out.spans.is_empty() {
        out.spans.push((w.start, w.end, None, true));
    }
    let _ = &h.cards;
    out
}

fn process_point(
    prev: Option<&std::sync::Arc<Tick>>,
    cur: &std::sync::Arc<Tick>,
    out: &mut WindowAnalysis,
) {
    let w = out.window;
    let point_in_window = cur.frame.start > w.start && cur.frame.start <= w.end;
    let valid_adjacent = prev.is_some_and(|p| {
        p.segment == cur.segment && span(p.frame.start, cur.frame.start).is_some()
    });
    let cover = if valid_adjacent {
        let p = prev.unwrap();
        w.overlap(p.frame.start, cur.frame.start)
    } else {
        0
    };
    if !point_in_window {
        return;
    }
    if let Some(ram) = cur.frame.ram {
        out.ram_min = Some(out.ram_min.map_or(ram[0], |v| v.min(ram[0])));
        out.commit_peak = pct(ram[2], ram[3]).map(|v| out.commit_peak.map_or(v, |old| old.max(v)));
        if cover > 0 {
            out.ram_us += cover;
            if pct(ram[2], ram[3]).is_some() {
                out.commit_us += cover;
            }
        }
        let _ = ram;
    }
    if !cur.frame.incomplete {
        let count = (cur.rows.len() + cur.unknown.len()) as u32;
        out.proc_peak = Some(out.proc_peak.map_or(count, |v| v.max(count)));
        if cover > 0 {
            out.proc_us += cover;
            if cur.unknown.is_empty() {
                out.enum_us += cover;
            }
        }
    }
    for (k, v) in &cur.rows {
        let p = out.procs.entry(*k).or_default();
        p.samples += 1;
        p.first_seen = Some(
            p.first_seen
                .map_or(cur.frame.start, |x| x.min(cur.frame.start)),
        );
        p.last_seen = Some(
            p.last_seen
                .map_or(cur.frame.start, |x| x.max(cur.frame.start)),
        );
        if let Some(mem) = v.mem {
            p.mem_samples += 1;
            p.mem_peak = Some(p.mem_peak.map_or(mem[0], |x| x.max(mem[0])));
        }
    }
}

fn process_pair(
    p: &std::sync::Arc<Tick>,
    cur: &std::sync::Arc<Tick>,
    dt: u64,
    out: &mut WindowAnalysis,
) {
    let w = out.window;
    let adjacent = p.segment == cur.segment && span(p.frame.start, cur.frame.start).is_some();
    if !adjacent {
        return;
    }
    out.pair_count += 1;
    let full_frame = cur.frame.start.saturating_sub(p.frame.start);
    if full_frame == 0 {
        return;
    }
    let same_cpu = p.frame.cores == cur.frame.cores && cur.frame.cores > 0;
    if same_cpu
        && let Some(v) = p
            .frame
            .system
            .zip(cur.frame.system)
            .and_then(|(a, b)| machine(a, b))
    {
        out.sys_integral += v * dt as f64;
        out.sys_us += dt;
        if out.sys_peak.is_none_or(|old| v > old) {
            out.sys_peak = Some(v);
            out.sys_peak_span = Some((p.frame.start.max(w.start), cur.frame.start.min(w.end)));
        }
    }
    let pt = cur.frame.start > w.start && cur.frame.start <= w.end;
    let cover_dt = if pt {
        w.overlap(p.frame.start, cur.frame.start)
    } else {
        0
    };
    if pt && cover_dt > 0 {
        if let Some(ram) = cur.frame.ram {
            out.ram_us += cover_dt;
            if pct(ram[2], ram[3]).is_some() {
                out.commit_us += cover_dt;
            }
        }
        if !cur.frame.incomplete {
            out.proc_us += cover_dt;
            if cur.unknown.is_empty() {
                out.enum_us += cover_dt;
            }
        }
    }
    let prev_map: HashMap<Key, &crate::win::Counters> =
        p.rows.iter().map(|(k, v)| (*k, v)).collect();
    let cur_map: HashMap<Key, &crate::win::Counters> =
        cur.rows.iter().map(|(k, v)| (*k, v)).collect();
    let mut pair_bytes = [0.0f64; 2];
    let mut contributors = [0usize; 2];
    let mut all_io = [true; 2];
    let mut all_delta = true;
    let mut all_pairs_present = p.rows.len() == cur.rows.len();
    for (k, b) in &cur.rows {
        let Some(a) = prev_map.get(k) else {
            all_pairs_present = false;
            all_io = [false, false];
            all_delta = false;
            continue;
        };
        if same_cpu && let Some(v) = cpu(**a, *b, cur.frame.cores) {
            let acc = out.procs.entry(*k).or_default();
            acc.cpu_integral += v * dt as f64;
            acc.cpu_us += dt;
        }
        if let Some((x, y)) = a.io.zip(b.io) {
            let measured = span(a.at, b.at).unwrap_or(full_frame).max(1);
            let _ = measured;
            for i in 0..2 {
                if let Some(delta) = y[i].checked_sub(x[i]) {
                    let bytes = delta as f64 * dt as f64 / full_frame as f64;
                    pair_bytes[i] += bytes;
                    contributors[i] += 1;
                    let acc = out.procs.entry(*k).or_default();
                    acc.io_bytes_mib[i] += bytes / MIB;
                    acc.io_us[i] += dt;
                } else {
                    all_io[i] = false;
                    all_delta = false;
                }
            }
        } else {
            all_io = [false, false];
            all_delta = false;
        }
        if pt && cover_dt > 0 && b.mem.is_some() && a.mem.is_some() {
            let acc = out.procs.entry(*k).or_default();
            acc.mem_us += cover_dt;
        }
    }
    for (k, _) in &p.rows {
        if !cur_map.contains_key(k) {
            all_pairs_present = false;
            all_io = [false, false];
            all_delta = false;
        }
    }
    let base_complete = !p.frame.incomplete
        && !cur.frame.incomplete
        && p.unknown.is_empty()
        && cur.unknown.is_empty()
        && all_pairs_present
        && all_delta;
    let empty_complete = base_complete && cur.rows.is_empty() && p.rows.is_empty();
    for i in 0..2 {
        let complete = base_complete && all_io[i];
        if contributors[i] > 0 || empty_complete {
            let bytes_mib = pair_bytes[i] / MIB;
            let rate = bytes_mib * 1e6 / dt as f64;
            if contributors[i] > 0 || empty_complete {
                out.io_integral[i] += rate * dt as f64;
                out.io_val_us[i] += dt;
            }
            if complete {
                out.io_complete_us[i] += dt;
            }
        }
        if !complete && (!cur.rows.is_empty() || !p.rows.is_empty()) {
            out.io_partial = true;
        }
    }
    if (contributors[0] > 0 || contributors[1] > 0 || empty_complete)
        && (contributors[0] > 0 || empty_complete)
        && (contributors[1] > 0 || empty_complete)
    {
        let combined = (pair_bytes[0] + pair_bytes[1]) / MIB * 1e6 / dt as f64;
        if !out.io_peak_seen || out.io_peak.is_none_or(|v| combined > v) {
            out.io_peak = Some(combined);
            out.io_peak_seen = true;
        }
    }
}

pub fn selection_window(s: &Snapshot, from: u64, to: u64) -> io::Result<Window> {
    let h = s.view();
    let (a, b) = h.interval(from, to)?;
    Ok(Window {
        start: a.frame.start,
        end: b.frame.start,
    })
}

pub fn full_window(s: &Snapshot) -> io::Result<Window> {
    let h = s.view();
    let first = h
        .ticks
        .front()
        .ok_or_else(|| Error::new(ErrorKind::InvalidInput, "Snapshot is empty"))?;
    let last = h.ticks.back().unwrap();
    Ok(Window {
        start: first.frame.start,
        end: last.frame.start,
    })
}

fn rounded_ms(us: u64) -> u64 {
    us.saturating_add(500) / 1000
}

fn sanitize_name(raw: &str) -> String {
    let base = raw.rsplit(['/', '\\']).next().unwrap_or(raw);
    let mut out = String::new();
    for ch in base.chars() {
        if ch.is_control()
            || matches!(
                ch,
                '\u{200e}'
                    | '\u{200f}'
                    | '\u{202a}'..='\u{202e}'
                    | '\u{2066}'..='\u{2069}'
                    | '\u{061c}'
                    | '\u{2028}'
                    | '\u{2029}'
                    | '\u{feff}'
            )
        {
            continue;
        }
        if ch.is_whitespace() {
            if !out.ends_with(' ') {
                out.push(' ');
            }
        } else {
            out.push(ch);
        }
    }
    let trimmed = out.trim();
    let mut result: String = trimmed.chars().take(64).collect();
    if trimmed.chars().count() > 64 {
        result = result.chars().take(61).collect::<String>() + "...";
    }
    result
}

fn reduce_spans(
    spans: &[(u64, u64, Option<f64>, bool)],
    max: usize,
) -> Vec<(u64, u64, Option<f64>, bool)> {
    if spans.len() <= max {
        return spans.to_vec();
    }
    let mut mandatory = BTreeSet::new();
    for (i, s) in spans.iter().enumerate() {
        if s.3 {
            mandatory.insert(i);
            if i > 0 {
                mandatory.insert(i - 1);
            }
            if i + 1 < spans.len() {
                mandatory.insert(i + 1);
            }
        }
    }
    mandatory.insert(0);
    mandatory.insert(spans.len() - 1);
    let mut peak_idx = 0usize;
    let mut peak_val = f64::NEG_INFINITY;
    for (i, s) in spans.iter().enumerate() {
        if let Some(v) = s.2
            && v > peak_val
        {
            peak_val = v;
            peak_idx = i;
        }
    }
    mandatory.insert(peak_idx);
    if mandatory.len() >= max {
        let mut keep: Vec<usize> = mandatory.into_iter().collect();
        if keep.len() > max {
            // Keep gaps as far as the budget allows, earliest first, then peak and bounds.
            let mut priority = vec![0, peak_idx, spans.len() - 1];
            for (i, s) in spans.iter().enumerate() {
                if s.3 {
                    priority.push(i);
                }
            }
            priority.sort_unstable();
            priority.dedup();
            keep = priority.into_iter().take(max).collect();
        }
        return keep
            .into_iter()
            .filter_map(|i| spans.get(i).cloned())
            .collect();
    }
    let remaining = max - mandatory.len();
    let free: Vec<usize> = (0..spans.len())
        .filter(|i| !mandatory.contains(i))
        .collect();
    let mut chosen: BTreeSet<usize> = mandatory;
    if remaining > 0 && !free.is_empty() {
        let buckets = remaining.min(free.len());
        for b in 0..buckets {
            let lo = b * free.len() / buckets;
            let hi = ((b + 1) * free.len() / buckets).max(lo + 1);
            let mut best = free[lo];
            let mut best_val = spans[best].2.unwrap_or(f64::NEG_INFINITY);
            for &idx in &free[lo..hi.min(free.len())] {
                let val = spans[idx].2.unwrap_or(f64::NEG_INFINITY);
                if val > best_val {
                    best_val = val;
                    best = idx;
                }
            }
            chosen.insert(best);
        }
    }
    chosen
        .into_iter()
        .filter_map(|i| spans.get(i).cloned())
        .collect()
}

fn process_rows(
    h: &crate::history::History,
    a: &WindowAnalysis,
    visible: bool,
) -> (Vec<Value>, bool, Option<&'static str>) {
    let duration = a.window.len();
    let cpu_cov = a.cpu_coverage(duration);
    let enum_cov = a.enumeration_coverage(duration);
    let ranked = duration > 0 && cpu_cov >= MIN_COVERAGE && enum_cov >= MIN_COVERAGE;
    let reason = if duration == 0 {
        Some("no_duration")
    } else if enum_cov < MIN_COVERAGE {
        Some("incomplete_enumeration")
    } else if cpu_cov < MIN_COVERAGE {
        Some("low_cpu_coverage")
    } else {
        None
    };
    let mut rows: Vec<(Key, &ProcWindow)> = a
        .procs
        .iter()
        .filter(|(_, p)| p.cpu_us > 0)
        .map(|(k, p)| (*k, p))
        .collect();
    rows.sort_by(|x, y| {
        let xc = x.1.contribution(duration).unwrap_or(f64::NEG_INFINITY);
        let yc = y.1.contribution(duration).unwrap_or(f64::NEG_INFINITY);
        yc.partial_cmp(&xc)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| x.1.first_seen.cmp(&y.1.first_seen))
            .then_with(|| x.0.cmp(&y.0))
    });
    let rows: Vec<_> = rows.into_iter().take(3).collect();
    let processes: Vec<Value> = rows
        .iter()
        .enumerate()
        .map(|(i, (key, p))| {
            let cov = p.cpu_coverage(duration);
            let mut obj = json!({
                "alias": format!("Process {}", i + 1),
                "cpuContributionPp": p.contribution(duration),
                "coverage": cov,
                "partial": cov < MIN_COVERAGE,
            });
            if visible {
                let name = h
                    .cards
                    .get(key)
                    .map(|c| sanitize_name(&c.name))
                    .unwrap_or_default();
                obj["name"] = json!(name);
            }
            obj
        })
        .collect();
    let reason_out = if processes.is_empty() && reason.is_none() {
        Some("no_process_cpu_pairs")
    } else {
        reason
    };
    (processes, ranked, reason_out)
}

pub fn card_projection(
    h: &crate::history::History,
    from: Option<(u64, u64)>,
    selection: Option<(u64, u64)>,
    visible: bool,
) -> io::Result<Value> {
    let first = h
        .ticks
        .front()
        .ok_or_else(|| Error::other("CARD_EMPTY · Snapshot has no samples"))?;
    let last = h.ticks.back().unwrap();
    let full_bounds = (first.frame.seq, last.frame.seq);
    let resolve = |pair: (u64, u64)| -> io::Result<Window> {
        let (a, b) = h.interval(pair.0, pair.1).map_err(|_| {
            Error::other("CARD_UNSUPPORTED · Choose a valid range inside the snapshot")
        })?;
        if a.frame.seq > b.frame.seq {
            return Err(Error::other("CARD_UNSUPPORTED · Range bounds are reversed"));
        }
        Ok(Window {
            start: a.frame.start,
            end: b.frame.start,
        })
    };
    // `from` None means export the whole snapshot. Some means export that range.
    let (plot, scope, selected_range, highlight_selected) = match from {
        Some(bounds) => {
            let plot = resolve(bounds)?;
            if plot.is_empty() {
                if full_bounds.0 == full_bounds.1 && bounds == full_bounds {
                    (plot, "snapshot", None, false)
                } else {
                    return Err(Error::other(
                        "CARD_UNSUPPORTED · Choose a range with at least two samples",
                    ));
                }
            } else {
                (plot, "selection", None, false)
            }
        }
        None => {
            let plot = resolve(full_bounds)?;
            let sel = if let Some(s) = selection {
                if s.0 >= full_bounds.0 && s.1 <= full_bounds.1 && s.0 <= s.1 {
                    let w = resolve(s)?;
                    (!w.is_empty()).then_some(w)
                } else {
                    None
                }
            } else {
                None
            };
            (plot, "snapshot", sel, true)
        }
    };
    let analysis = analyze_window(h, plot);
    let duration = plot.len();
    let duration_ms = rounded_ms(duration);
    let rel = |t: u64| -> u64 { rounded_ms(t.saturating_sub(plot.start)) };
    let (processes, ranked, rank_reason) = process_rows(h, &analysis, visible);
    let highlight = if highlight_selected && let Some(s) = selected_range {
        Some(json!({
            "startMs": rel(s.start),
            "endMs": rel(s.end),
            "kind": "selected",
        }))
    } else {
        analysis.sys_peak_span.filter(|(a, b)| b > a).map(|(a, b)| {
            json!({
                "startMs": rel(a),
                "endMs": rel(b),
                "kind": "peak",
            })
        })
    };
    let selected_range_json = selected_range.map(|s| {
        json!({
            "startMs": rel(s.start),
            "endMs": rel(s.end),
        })
    });
    let reduced = reduce_spans(&analysis.spans, CARD_BUDGET);
    let intervals: Vec<Value> = reduced
        .iter()
        .map(|(a, b, cpu, gap)| {
            json!({
                "startMs": rel(*a),
                "endMs": rel(*b),
                "cpu": cpu,
                "gap": gap,
            })
        })
        .collect();
    let cpu_coverage = analysis.cpu_coverage(duration);
    let ram_coverage = analysis.ram_coverage(duration);
    let io_coverage = analysis
        .io_coverage(0, duration)
        .min(analysis.io_coverage(1, duration));
    let gaps = reduced.iter().filter(|s| s.3).count();
    let partial_processes = processes.iter().any(|p| p["partial"] == true);
    let low_coverage = duration > 0
        && (cpu_coverage < MIN_COVERAGE
            || ram_coverage < MIN_COVERAGE
            || io_coverage < MIN_COVERAGE
            || analysis.io_partial
            || !ranked && !processes.is_empty());
    let stats = json!({
        "cpuPeak": analysis.sys_peak,
        "ramMinMiB": analysis.ram_min.map(|v| v as f64 / MIB),
        "ioPeakMiBps": analysis.io_peak,
        "cpuCoverage": cpu_coverage,
        "ramCoverage": ram_coverage,
        "ioCoverage": io_coverage,
        "ioPartial": analysis.io_partial,
        "gaps": gaps,
        "singleSample": duration == 0,
    });
    Ok(json!({
        "format": "mnemis-incident-card",
        "version": 1,
        "scope": scope,
        "durationMs": duration_ms,
        "selectedRange": selected_range_json,
        "highlight": highlight,
        "intervals": intervals,
        "stats": stats,
        "processes": processes,
        "processLabel": if ranked { "top" } else { "observed" },
        "ranked": ranked,
        "rankReason": rank_reason,
        "warnings": {
            "lowCoverage": low_coverage,
            "gaps": gaps > 0,
            "partialProcesses": partial_processes,
        },
        "namesHidden": !visible,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::History;
    use crate::win::{Counters, Frame, Raw};
    const S: u64 = 1_000_000;
    fn raw(
        pid: u32,
        born: u64,
        name: &str,
        t: u64,
        cpu10: u64,
        mem_mib: u64,
        io: Option<[u64; 2]>,
    ) -> Raw {
        Raw {
            pid,
            parent: 0,
            name: name.into(),
            sample: Some((
                born,
                Counters {
                    at: t,
                    cpu: cpu10,
                    mem: Some([mem_mib << 20, mem_mib << 19]),
                    io,
                },
            )),
        }
    }
    #[test]
    fn weighted_cpu_and_coverage_respect_boundaries() {
        let mut h = History::new().unwrap();
        // Ticks at 0, 1, 2 and 4 seconds. Pair values: 80%, 20%, 60%.
        let ticks = [
            (0u64, 0u64, 0u64),
            (1, 1000, 200),
            (2, 2000, 1000),
            (4, 3000, 1400),
        ];
        for (i, (t, total, idle)) in ticks.into_iter().enumerate() {
            h.push(
                Frame {
                    seq: i as u64,
                    start: t * S,
                    end: t * S + 100,
                    utc: 10 + i as u64 * 10,
                    cores: 4,
                    system: Some([total, 0, idle]),
                    ram: Some([4 << 30, 8 << 30, 10, 100]),
                    ..Default::default()
                },
                false,
            );
        }
        let a = analyze_window(
            &h,
            Window {
                start: 0,
                end: 2 * S,
            },
        );
        assert_eq!(a.cpu_mean().unwrap(), 50.0);
        assert_eq!(a.cpu_coverage(2 * S), 100.0);
        let b = analyze_window(
            &h,
            Window {
                start: 0,
                end: 3 * S,
            },
        );
        assert!((b.cpu_mean().unwrap() - 160.0 / 3.0).abs() < 1e-9);
        assert_eq!(b.cpu_coverage(3 * S), 100.0);
    }
    #[test]
    fn card_hidden_dto_omits_private_strings_and_sanitizes_visible_names() {
        let mut h = History::new().unwrap();
        for i in 0..=3u64 {
            let t = i * S;
            h.push(
                Frame {
                    seq: i,
                    start: t,
                    end: t + 100,
                    utc: 10_000_000 + i * 10_000_000,
                    cores: 4,
                    system: Some([i * 1_000_000, 0, 0]),
                    ram: Some([4 << 30, 8 << 30, 10, 100]),
                    rows: vec![raw(
                        7,
                        9,
                        "C:\\private\\тоя\u{202e}x.exe",
                        t,
                        i * 10_000_000,
                        10,
                        Some([i * 100, 0]),
                    )],
                    ..Default::default()
                },
                false,
            );
        }
        let mut snap = h.freeze(0, 3, None).unwrap();
        snap.set_label((7, 9), Some("SECRET-LABEL".into())).unwrap();
        let hidden = card_projection(snap.view(), Some((0, 3)), None, false).unwrap();
        let text = hidden.to_string();
        for needle in ["SECRET-LABEL", "C:\\private", "x.exe", "тоя"] {
            assert!(!text.contains(needle), "leaked {needle}");
        }
        assert_eq!(hidden["processes"][0]["alias"], "Process 1");
        let visible = card_projection(snap.view(), Some((0, 3)), None, true).unwrap();
        let name = visible["processes"][0]["name"].as_str().unwrap();
        assert!(name.contains("тояx.exe"), "{name}");
        assert!(!name.contains("private"));
        assert!(sanitize_name(&"a".repeat(100)).chars().count() <= 64);
        assert_eq!(sanitize_name("  dir\\file\u{200f}.exe \n"), "file.exe");
    }
    #[test]
    fn right_endpoint_reading_belongs_to_the_preceding_window_only() {
        let mut h = History::new().unwrap();
        for i in 0..=3u64 {
            let t = i * S;
            h.push(
                Frame {
                    seq: i,
                    start: t,
                    end: t + 100,
                    utc: 10 + i * 10,
                    cores: 4,
                    system: Some([i * 1_000_000, 0, 0]),
                    ram: Some([(100 + i * 100) << 20, 8 << 30, 10, 100]),
                    ..Default::default()
                },
                false,
            );
        }
        let a = analyze_window(&h, Window { start: 0, end: S });
        let b = analyze_window(
            &h,
            Window {
                start: S,
                end: 2 * S,
            },
        );
        assert_eq!(a.ram_min, Some(200 << 20));
        assert_eq!(b.ram_min, Some(300 << 20));
        assert_eq!(a.ram_coverage(S), 100.0);
        assert_eq!(b.ram_coverage(S), 100.0);
        // A single tick still exposes instantaneous values without a duration.
        let instant = analyze_window(&h, Window { start: 0, end: 0 });
        assert_eq!(instant.instant, Some(0));
        assert_eq!(instant.ram_min, Some(100 << 20));
        assert_eq!(instant.cpu_mean(), None);
    }
    #[test]
    fn segment_gaps_missing_counters_and_known_zero_io_are_distinct() {
        let mut h = History::new().unwrap();
        for i in 0..=3u64 {
            let t = i * S;
            let missing_ram = i == 2;
            let io = match i {
                0 => Some([0, 0]),
                1 => Some([1 << 20, 0]),
                2 => None,
                _ => Some([3 << 20, 0]),
            };
            h.push(
                Frame {
                    seq: i,
                    start: t,
                    end: t + 100,
                    utc: 10 + i * 10,
                    cores: 4,
                    system: Some([i * 1_000_000, 0, (i * 1_000_000) / 2]),
                    ram: if missing_ram {
                        None
                    } else {
                        Some([4 << 30, 8 << 30, 10, 100])
                    },
                    rows: vec![
                        raw(1, 1, "same.exe", t, i * 50 * 400_000, 10, io),
                        raw(2, 2, "same.exe", t, i * 10 * 400_000, 20, None),
                    ],
                    ..Default::default()
                },
                i == 2,
            );
        }
        let w = Window {
            start: 0,
            end: 3 * S,
        };
        let a = analyze_window(&h, w);
        // Pairs 0-1 and 2-3 are valid; 1-2 crosses a segment boundary.
        assert_eq!(a.pair_count, 2);
        assert!((a.cpu_coverage(3 * S) - 200.0 / 3.0).abs() < 0.01);
        assert_eq!(a.spans.iter().filter(|s| s.3).count(), 1);
        let p1 = &a.procs[&(1, 1)];
        assert!(p1.io_rate(0).unwrap() > 0.0);
        assert!(p1.io_coverage(0, 3 * S) < 80.0);
        let p2 = &a.procs[&(2, 2)];
        assert_eq!(p2.io_rate(0), None);
        assert_eq!(p2.io_coverage(0, 3 * S), 0.0);
        assert!(a.io_partial);
        // Known zero delta is a measured zero, not missing counters.
        let mut z = History::new().unwrap();
        for i in 0..=2u64 {
            let t = i * S;
            z.push(
                Frame {
                    seq: i,
                    start: t,
                    end: t + 100,
                    utc: 10 + i * 10,
                    cores: 4,
                    system: Some([i * 1_000_000, 0, (i * 1_000_000) / 2]),
                    rows: vec![raw(1, 1, "idle.exe", t, 0, 10, Some([0, 0]))],
                    ..Default::default()
                },
                false,
            );
        }
        let za = analyze_window(
            &z,
            Window {
                start: 0,
                end: 2 * S,
            },
        );
        assert_eq!(za.io_rate(0), Some(0.0));
        assert_eq!(za.io_rate(1), Some(0.0));
        assert_eq!(za.io_coverage(0, 2 * S), 100.0);
        assert_eq!(za.io_peak, Some(0.0));
    }
    #[test]
    fn single_sample_card_and_unsupported_selection_errors() {
        let mut h = History::new().unwrap();
        h.push(
            Frame {
                seq: 0,
                start: 5 * S,
                end: 5 * S + 100,
                utc: 10,
                cores: 4,
                system: Some([1000, 0, 500]),
                ram: Some([2048 << 20, 8 << 30, 10, 100]),
                rows: vec![raw(7, 1, "one.exe", 5 * S, 0, 12, Some([0, 0]))],
                ..Default::default()
            },
            false,
        );
        let snap = h.freeze(0, 0, None).unwrap();
        let card = card_projection(snap.view(), None, None, false).unwrap();
        assert_eq!(card["durationMs"], 0);
        assert_eq!(card["stats"]["singleSample"], true);
        assert_eq!(card["stats"]["cpuPeak"], Value::Null);
        assert!((card["stats"]["ramMinMiB"].as_f64().unwrap() - 2048.0).abs() < 0.01);
        let mut multi = History::new().unwrap();
        for i in 0..=2u64 {
            let t = i * S;
            multi.push(
                Frame {
                    seq: i,
                    start: t,
                    end: t + 100,
                    utc: 10 + i * 10,
                    cores: 4,
                    system: Some([i * 1_000_000, 0, 0]),
                    ram: Some([4 << 30, 8 << 30, 10, 100]),
                    rows: vec![raw(1, 1, "same.exe", t, i * 10, 10, Some([0, 0]))],
                    ..Default::default()
                },
                false,
            );
        }
        let msnap = multi.freeze(0, 2, None).unwrap();
        let err = card_projection(msnap.view(), Some((1, 1)), None, false)
            .unwrap_err()
            .to_string();
        assert!(err.starts_with("CARD_UNSUPPORTED"), "{err}");
    }
    #[test]
    fn duplicate_names_pid_reuse_and_ranking_are_deterministic() {
        let mut h = History::new().unwrap();
        for i in 0..=5u64 {
            let t = i * S;
            let mut rows = vec![
                raw(
                    10,
                    1,
                    "runner.exe",
                    t,
                    i * 20 * 400_000,
                    30,
                    Some([i << 20, 0]),
                ),
                raw(
                    11,
                    2,
                    "runner.exe",
                    t,
                    i * 20 * 400_000,
                    30,
                    Some([i << 20, 0]),
                ),
            ];
            // PID 10 is reused with a new creation time from tick 4 onward.
            if i >= 4 {
                rows.retain(|r| r.pid != 10);
                rows.push(raw(
                    10,
                    99,
                    "runner.exe",
                    t,
                    i * 30 * 400_000,
                    40,
                    Some([i << 20, 0]),
                ));
            }
            h.push(
                Frame {
                    seq: i,
                    start: t,
                    end: t + 100,
                    utc: 10 + i * 10,
                    cores: 4,
                    system: Some([i * 1_000_000, 0, (i * 1_000_000) / 2]),
                    ram: Some([4 << 30, 8 << 30, 10, 100]),
                    rows,
                    ..Default::default()
                },
                false,
            );
        }
        let snap = h.freeze(0, 5, None).unwrap();
        let hidden1 = card_projection(snap.view(), None, None, false).unwrap();
        let hidden2 = card_projection(snap.view(), None, None, false).unwrap();
        assert_eq!(hidden1, hidden2);
        let processes = hidden1["processes"].as_array().unwrap();
        assert_eq!(processes.len(), 3);
        assert_eq!(processes[0]["alias"], "Process 1");
        assert_eq!(processes[1]["alias"], "Process 2");
        assert_eq!(processes[2]["alias"], "Process 3");
        assert!(!hidden1.to_string().contains("runner.exe"));
        let visible = card_projection(snap.view(), None, None, true).unwrap();
        assert!(visible.to_string().contains("runner.exe"));
        // All three instances (two equal-name runs plus the reused PID) stay distinct.
        let procs = analyze_window(snap.view(), full_window(&snap).unwrap());
        assert_eq!(procs.procs.len(), 3);
    }
    #[test]
    fn poor_enumeration_marks_processes_unranked_and_reduction_preserves_peak_and_gap() {
        let mut h = History::new().unwrap();
        for i in 0..=5u64 {
            let t = i * S;
            let mut f = Frame {
                seq: i,
                start: t,
                end: t + 100,
                utc: 10 + i * 10,
                cores: 4,
                system: Some([i * 1_000_000, 0, (i * 1_000_000) / 2]),
                ram: Some([4 << 30, 8 << 30, 10, 100]),
                rows: vec![raw(
                    7,
                    1,
                    "hidden.exe",
                    t,
                    i * 10 * 400_000,
                    10,
                    Some([0, 0]),
                )],
                ..Default::default()
            };
            if i >= 2 {
                f.incomplete = true;
            }
            h.push(f, false);
        }
        let snap = h.freeze(0, 5, None).unwrap();
        let card = card_projection(snap.view(), None, None, false).unwrap();
        assert_eq!(card["ranked"], false);
        assert_eq!(card["processLabel"], "observed");
        assert_eq!(card["rankReason"], "incomplete_enumeration");
        assert_eq!(card["warnings"]["lowCoverage"], true);
        let spans: Vec<(u64, u64, Option<f64>, bool)> = (0..3000)
            .map(|i| {
                (
                    i * 1000,
                    (i + 1) * 1000,
                    Some((i % 60) as f64),
                    i == 2000 || i == 2001,
                )
            })
            .collect();
        let mut spans2 = spans.clone();
        spans2[1234].2 = Some(99.0);
        let reduced = reduce_spans(&spans2, 1200);
        assert!(reduced.len() <= 1200);
        assert_eq!(reduced.first().unwrap().0, spans2.first().unwrap().0);
        assert_eq!(reduced.last().unwrap().0, spans2.last().unwrap().0);
        assert!(reduced.iter().any(|s| s.2 == Some(99.0)));
        assert!(reduced.iter().any(|s| s.3));
    }
}
