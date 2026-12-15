use crate::{
    history::{Key, Tick, cpu, machine, pct, span},
    snapshot::Snapshot,
};
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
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
    let mut all_pairs_present = p.rows.len() == cur.rows.len();
    for (k, b) in &cur.rows {
        let Some(a) = prev_map.get(k) else {
            all_pairs_present = false;
            all_io = [false, false];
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
                }
            }
        } else {
            all_io = [false, false];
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
        }
    }
    // Structural completeness is shared, while counter-delta validity stays per
    // direction: a read reset must not hide a valid write pair (or vice versa).
    let base_complete = !p.frame.incomplete
        && !cur.frame.incomplete
        && p.unknown.is_empty()
        && cur.unknown.is_empty()
        && all_pairs_present;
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

// ---------- What Changed (0.4.0) ----------

fn metric_coverage_ok(c: f64) -> bool {
    c + 1e-9 >= MIN_COVERAGE
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct MetricRow {
    pub id: &'static str,
    pub unit: &'static str,
    pub delta_unit: &'static str,
    pub value_a: Option<f64>,
    pub value_b: Option<f64>,
    pub delta: Option<f64>,
    pub coverage_a: f64,
    pub coverage_b: f64,
    pub suppressed: bool,
    pub reason: Option<&'static str>,
    pub known_zero: bool,
}

#[allow(clippy::too_many_arguments)]
fn metric_row(
    id: &'static str,
    unit: &'static str,
    delta_unit: &'static str,
    a: Option<f64>,
    b: Option<f64>,
    ca: f64,
    cb: f64,
    known_zero: bool,
) -> MetricRow {
    let ok = metric_coverage_ok(ca) && metric_coverage_ok(cb);
    let delta = if ok {
        a.zip(b).map(|(x, y)| y - x)
    } else {
        None
    };
    let reason = if !ok {
        Some("coverage")
    } else if a.is_none() || b.is_none() {
        Some("missing")
    } else {
        None
    };
    MetricRow {
        id,
        unit,
        delta_unit,
        value_a: a,
        value_b: b,
        delta,
        coverage_a: ca,
        coverage_b: cb,
        suppressed: delta.is_none() && (a.is_some() || b.is_some() || ca > 0.0 || cb > 0.0),
        reason,
        known_zero,
    }
}

fn presence_transitions(
    h: &crate::history::History,
    _s: Window,
    e: Window,
) -> (BTreeSet<Key>, BTreeSet<Key>) {
    let mut appeared = BTreeSet::new();
    let mut disappeared = BTreeSet::new();
    let ticks = &h.ticks;
    if ticks.len() < 2 {
        return (appeared, disappeared);
    }
    for idx in 1..ticks.len() {
        let cur = &ticks[idx];
        let prev = &ticks[idx - 1];
        // Right-endpoint readings belong to B: (B.start, B.end]. The previous tick
        // may sit exactly on B.start, but a pair straddling the boundary from A does not.
        if cur.frame.start <= e.start
            || cur.frame.start > e.end
            || prev.frame.start < e.start
            || prev.frame.start > cur.frame.start
        {
            continue;
        }
        let complete = !prev.frame.incomplete
            && !cur.frame.incomplete
            && prev.unknown.is_empty()
            && cur.unknown.is_empty();
        if !complete
            || prev.segment != cur.segment
            || span(prev.frame.start, cur.frame.start).is_none()
        {
            continue;
        }
        let prev_keys: HashSet<Key> = prev.rows.iter().map(|(k, _)| *k).collect();
        let cur_keys: HashSet<Key> = cur.rows.iter().map(|(k, _)| *k).collect();
        for k in cur_keys.difference(&prev_keys) {
            appeared.insert(*k);
        }
        for k in prev_keys.difference(&cur_keys) {
            disappeared.insert(*k);
        }
    }
    (appeared, disappeared)
}

#[derive(Clone, Debug)]
struct Finding {
    key: Option<Key>,
    score: f64,
    order: u8,
    primary: Value,
    detail: Value,
}

fn fmt_window(w: Window, origin: u64) -> Value {
    let rel = |t: u64| rounded_ms(t.saturating_sub(origin));
    json!({
        "startMs": rel(w.start),
        "endMs": rel(w.end),
        "durationMs": rounded_ms(w.len()),
    })
}

fn seq_range(h: &crate::history::History, w: Window) -> (Option<u64>, Option<u64>) {
    let mut first = None;
    let mut last = None;
    for t in &h.ticks {
        if t.frame.start >= w.start && t.frame.start <= w.end {
            if first.is_none() {
                first = Some(t.frame.seq);
            }
            last = Some(t.frame.seq);
        }
    }
    (first, last)
}

fn timeline_for(h: &crate::history::History, w: Window, origin: u64, budget: usize) -> Vec<Value> {
    let a = analyze_window(h, w);
    let reduced = reduce_spans(&a.spans, budget);
    reduced
        .iter()
        .map(|(s, e, cpu, gap)| {
            json!({
                "startMs": rounded_ms(s.saturating_sub(origin)),
                "endMs": rounded_ms(e.saturating_sub(origin)),
                "cpu": cpu,
                "gap": gap,
            })
        })
        .collect()
}

pub fn compare_windows(h: &crate::history::History, s: Window, e: Window) -> Value {
    let origin = h.ticks.front().map_or(0, |t| t.frame.start);
    let a = analyze_window(h, s);
    let b = analyze_window(h, e);
    let da = s.len();
    let db = e.len();
    let cpu_row = metric_row(
        "cpu",
        "%",
        "pp",
        a.cpu_mean(),
        b.cpu_mean(),
        a.cpu_coverage(da),
        b.cpu_coverage(db),
        false,
    );
    let ram_row = metric_row(
        "ram",
        "MiB",
        "MiB",
        a.ram_min_mib(),
        b.ram_min_mib(),
        a.ram_coverage(da),
        b.ram_coverage(db),
        false,
    );
    let commit_row = metric_row(
        "commit",
        "%",
        "pp",
        a.commit_peak,
        b.commit_peak,
        a.commit_coverage(da),
        b.commit_coverage(db),
        false,
    );
    let proc_count_row = metric_row(
        "processCount",
        "processes",
        "processes",
        a.proc_peak.map(|v| v as f64),
        b.proc_peak.map(|v| v as f64),
        a.process_coverage(da),
        b.process_coverage(db),
        false,
    );
    let read_a = a.io_rate(0);
    let read_b = b.io_rate(0);
    let write_a = a.io_rate(1);
    let write_b = b.io_rate(1);
    let read_row = metric_row(
        "read",
        "MiB/s",
        "MiB/s",
        read_a,
        read_b,
        a.io_coverage(0, da),
        b.io_coverage(0, db),
        read_a == Some(0.0) || read_b == Some(0.0),
    );
    let write_row = metric_row(
        "write",
        "MiB/s",
        "MiB/s",
        write_a,
        write_b,
        a.io_coverage(1, da),
        b.io_coverage(1, db),
        write_a == Some(0.0) || write_b == Some(0.0),
    );
    let metrics = vec![
        cpu_row.clone(),
        ram_row.clone(),
        commit_row,
        proc_count_row,
        read_row,
        write_row,
    ];
    // Build findings.
    let mut findings: Vec<Finding> = Vec::new();
    let mut keys: BTreeSet<Key> = BTreeSet::new();
    keys.extend(a.procs.keys().copied());
    keys.extend(b.procs.keys().copied());
    for key in keys {
        let pa = a.procs.get(&key);
        let pb = b.procs.get(&key);
        let name_key = format!("{}-{}", key.0, key.1);
        if let (Some(pa), Some(pb)) = (pa, pb) {
            let ca = pa.cpu_coverage(da);
            let cb = pb.cpu_coverage(db);
            if metric_coverage_ok(ca)
                && metric_coverage_ok(cb)
                && let (Some(va), Some(vb)) = (pa.contribution(da), pb.contribution(db))
            {
                let delta = vb - va;
                if delta.abs() >= 5.0 {
                    findings.push(Finding {
                        key: Some(key),
                        score: delta.abs() / 5.0,
                        order: 0,
                        primary: json!({
                            "kind": "cpu",
                            "key": name_key,
                            "score": delta.abs() / 5.0,
                            "a": va,
                            "b": vb,
                            "delta": delta,
                            "coverageA": ca,
                            "coverageB": cb,
                            "threshold": 5.0,
                            "unit": "pp",
                        }),
                        detail: json!({
                            "kind": "cpu",
                            "a": va,
                            "b": vb,
                            "delta": delta,
                            "coverageA": ca,
                            "coverageB": cb,
                        }),
                    });
                }
            }
            let ma = pa.memory_coverage(da);
            let mb = pb.memory_coverage(db);
            if metric_coverage_ok(ma)
                && metric_coverage_ok(mb)
                && let (Some(va), Some(vb)) = (pa.mem_peak, pb.mem_peak)
            {
                let a_mib = va as f64 / MIB;
                let b_mib = vb as f64 / MIB;
                let delta = b_mib - a_mib;
                if delta.abs() >= 256.0 {
                    findings.push(Finding {
                        key: Some(key),
                        score: delta.abs() / 256.0,
                        order: 1,
                        primary: json!({
                            "kind": "memory",
                            "key": name_key,
                            "score": delta.abs() / 256.0,
                            "a": a_mib,
                            "b": b_mib,
                            "delta": delta,
                            "coverageA": ma,
                            "coverageB": mb,
                            "threshold": 256.0,
                            "unit": "MiB",
                        }),
                        detail: json!({
                            "kind": "memory",
                            "a": a_mib,
                            "b": b_mib,
                            "delta": delta,
                            "coverageA": ma,
                            "coverageB": mb,
                        }),
                    });
                }
            }
            for (dir, kind, order) in [(0usize, "read", 2u8), (1usize, "write", 3u8)] {
                let ca = pa.io_coverage(dir, da);
                let cb = pb.io_coverage(dir, db);
                if metric_coverage_ok(ca)
                    && metric_coverage_ok(cb)
                    && let (Some(va), Some(vb)) = (pa.io_rate(dir), pb.io_rate(dir))
                {
                    let delta = vb - va;
                    if delta.abs() >= 10.0 {
                        findings.push(Finding {
                            key: Some(key),
                            score: delta.abs() / 10.0,
                            order,
                            primary: json!({
                                "kind": kind,
                                "key": name_key,
                                "score": delta.abs() / 10.0,
                                "a": va,
                                "b": vb,
                                "delta": delta,
                                "coverageA": ca,
                                "coverageB": cb,
                                "threshold": 10.0,
                                "unit": "MiB/s",
                            }),
                            detail: json!({
                                "kind": kind,
                                "a": va,
                                "b": vb,
                                "delta": delta,
                                "coverageA": ca,
                                "coverageB": cb,
                            }),
                        });
                    }
                }
            }
        } else if pa.is_none()
            && let Some(pb) = pb
            && pb.cpu_us > 0
        {
            // handled in onlyInB below, never as a zero-baseline growth
            let _ = pb;
        }
    }
    let (appeared, disappeared) = presence_transitions(h, s, e);
    if !appeared.is_empty() {
        let count = appeared.len();
        let list: Vec<Value> = appeared
            .iter()
            .take(16)
            .map(|k| {
                json!({
                    "key": format!("{}-{}", k.0, k.1),
                    "contributionB": b.procs.get(k).and_then(|p| p.contribution(db)),
                    "coverageB": b.procs.get(k).map(|p| p.cpu_coverage(db)).unwrap_or(0.0),
                })
            })
            .collect();
        findings.push(Finding {
            key: None,
            score: (count as f64).min(3.0),
            order: 4,
            primary: json!({
                "kind": "appeared",
                "score": (count as f64).min(3.0),
                "count": count,
                "instances": list,
                "evidence": "transition",
            }),
            detail: json!({"kind":"appeared","count":count}),
        });
    }
    if !disappeared.is_empty() {
        let count = disappeared.len();
        let list: Vec<Value> = disappeared
            .iter()
            .take(16)
            .map(|k| {
                json!({
                    "key": format!("{}-{}", k.0, k.1),
                    "contributionA": a.procs.get(k).and_then(|p| p.contribution(da)),
                    "coverageA": a.procs.get(k).map(|p| p.cpu_coverage(da)).unwrap_or(0.0),
                })
            })
            .collect();
        findings.push(Finding {
            key: None,
            score: (count as f64).min(3.0),
            order: 5,
            primary: json!({
                "kind": "disappeared",
                "score": (count as f64).min(3.0),
                "count": count,
                "instances": list,
                "evidence": "transition",
            }),
            detail: json!({"kind":"disappeared","count":count}),
        });
    }
    // Only observed in one window (details, not launch/exit evidence).
    let only_b: Vec<Value> = b
        .procs
        .iter()
        .filter(|(k, p)| !a.procs.contains_key(k) && p.samples > 0)
        .take(16)
        .map(|(k, p)| {
            json!({
                "key": format!("{}-{}", k.0, k.1),
                "contributionB": p.contribution(db),
                "coverageB": p.cpu_coverage(db),
                "newInstance": true,
            })
        })
        .collect();
    let only_a: Vec<Value> = a
        .procs
        .iter()
        .filter(|(k, p)| !b.procs.contains_key(k) && p.samples > 0)
        .take(16)
        .map(|(k, p)| {
            json!({
                "key": format!("{}-{}", k.0, k.1),
                "contributionA": p.contribution(da),
                "coverageA": p.cpu_coverage(da),
            })
        })
        .collect();
    findings.sort_by(|x, y| {
        y.score
            .partial_cmp(&x.score)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| x.order.cmp(&y.order))
            .then_with(|| x.key.cmp(&y.key))
    });
    // Limit one primary finding per instance; keep the rest in details.
    let mut chosen: Vec<Finding> = Vec::new();
    let mut used: HashSet<Key> = HashSet::new();
    for f in findings {
        if let Some(k) = f.key {
            if used.contains(&k) {
                if let Some(host) = chosen.iter_mut().find(|c| c.key == Some(k)) {
                    if let Some(details) = host
                        .primary
                        .get_mut("details")
                        .and_then(|v| v.as_array_mut())
                    {
                        details.push(f.detail);
                    } else {
                        host.primary["details"] = json!([f.detail]);
                    }
                }
                continue;
            }
            used.insert(k);
        }
        chosen.push(f);
        if chosen.len() >= 3 {
            break;
        }
    }
    let mut observations: Vec<Value> = chosen.into_iter().map(|f| f.primary).collect();
    for (i, obs) in observations.iter_mut().enumerate() {
        obs["rank"] = json!(i + 1);
    }
    // Machine fallback context.
    let machine_cpu_ok =
        metric_coverage_ok(cpu_row.coverage_a) && metric_coverage_ok(cpu_row.coverage_b);
    let machine_ram_ok =
        metric_coverage_ok(ram_row.coverage_a) && metric_coverage_ok(ram_row.coverage_b);
    let cpu_change = if machine_cpu_ok { cpu_row.delta } else { None };
    let ram_change = if machine_ram_ok { ram_row.delta } else { None };
    let machine_cpu = cpu_change.filter(|d| d.abs() >= 10.0);
    let machine_ram = ram_change.filter(|d| *d <= -512.0);
    let machine_finding = if machine_cpu.is_some() {
        Some("cpu")
    } else if machine_ram.is_some() {
        Some("ram")
    } else if machine_cpu_ok || machine_ram_ok {
        Some("none")
    } else {
        Some("insufficient")
    };
    // Optional recovery context C = [E, E + D) only if fully recorded.
    let d = db;
    let c_window = if d >= MIN_COMPARE_US {
        let last = h.ticks.back().map_or(0, |t| t.frame.start);
        let c = Window {
            start: e.end,
            end: e.end.saturating_add(d),
        };
        // Recovery is only available when the whole C range exists in this frozen source.
        if last >= c.end {
            let ca = analyze_window(h, c);
            let segment_at_end = h
                .ticks
                .iter()
                .rev()
                .find(|t| t.frame.start <= e.end)
                .map(|t| t.segment);
            let segment_at_c = h
                .ticks
                .iter()
                .rev()
                .find(|t| t.frame.start <= c.end)
                .map(|t| t.segment);
            let gap = segment_at_end.is_none() || segment_at_end != segment_at_c;
            let covered = segment_at_end.is_some()
                && segment_at_c.is_some()
                && h.ticks
                    .iter()
                    .filter(|t| t.frame.start > e.end && t.frame.start <= c.end)
                    .count()
                    >= 2;
            if covered && !gap && metric_coverage_ok(ca.cpu_coverage(d)) {
                Some((c, ca))
            } else {
                None
            }
        } else {
            None
        }
    } else {
        None
    };
    let recovery = if let Some((c, ca)) = &c_window {
        let c_mean = ca.cpu_mean();
        let rose = b
            .cpu_mean()
            .zip(a.cpu_mean())
            .is_some_and(|(mb, ma)| mb - ma >= 10.0)
            && metric_coverage_ok(a.cpu_coverage(da))
            && metric_coverage_ok(b.cpu_coverage(db));
        let returned = rose
            && c_mean
                .zip(a.cpu_mean())
                .is_some_and(|(mc, ma)| (mc - ma).abs() <= 5.0);
        json!({
            "available": true,
            "window": fmt_window(*c, origin),
            "cpuMean": c_mean,
            "baselineCpu": a.cpu_mean(),
            "coverage": ca.cpu_coverage(d),
            "rose": rose,
            "returnedWithin5": returned,
            "elapsedStartMs": rounded_ms(c.start.saturating_sub(origin)),
            "elapsedEndMs": rounded_ms(c.end.saturating_sub(origin)),
        })
    } else {
        json!({
            "available": false,
            "window": Value::Null,
            "returnedWithin5": false,
        })
    };
    let (a_from, a_to) = seq_range(h, s);
    let (b_from, b_to) = seq_range(h, e);
    json!({
        "timeline": {
            "a": timeline_for(h, s, origin, 600),
            "b": timeline_for(h, e, origin, 600),
            "c": c_window.as_ref().map(|(c, _)| timeline_for(h, *c, origin, 300)),
        },
        "windows": {
            "a": {
                "startMs": rounded_ms(s.start.saturating_sub(origin)),
                "endMs": rounded_ms(s.end.saturating_sub(origin)),
                "durationMs": rounded_ms(da),
                "fromSeq": a_from,
                "toSeq": a_to,
                "cpuMean": a.cpu_mean(),
                "ramMinMiB": a.ram_min_mib(),
                "commitPeak": a.commit_peak,
                "processPeak": a.proc_peak,
                "read": a.io_rate(0),
                "write": a.io_rate(1),
            },
            "b": {
                "startMs": rounded_ms(e.start.saturating_sub(origin)),
                "endMs": rounded_ms(e.end.saturating_sub(origin)),
                "durationMs": rounded_ms(db),
                "fromSeq": b_from,
                "toSeq": b_to,
                "cpuMean": b.cpu_mean(),
                "ramMinMiB": b.ram_min_mib(),
                "commitPeak": b.commit_peak,
                "processPeak": b.proc_peak,
                "read": b.io_rate(0),
                "write": b.io_rate(1),
            },
            "c": c_window.as_ref().map(|(c, ca)| {
                let (from_seq, to_seq) = seq_range(h, *c);
                json!({
                    "startMs": rounded_ms(c.start.saturating_sub(origin)),
                    "endMs": rounded_ms(c.end.saturating_sub(origin)),
                    "durationMs": rounded_ms(c.len()),
                    "fromSeq": from_seq,
                    "toSeq": to_seq,
                    "cpuMean": ca.cpu_mean(),
                })
            }),
        },
        "metrics": metrics,
        "observations": observations,
        "onlyInB": only_b,
        "onlyInA": only_a,
        "machine": {
            "cpuChange": cpu_change,
            "ramChange": ram_change,
            "finding": machine_finding,
        },
        "recovery": recovery,
    })
}

pub fn what_changed(s: &Snapshot, from: u64, to: u64) -> io::Result<Value> {
    let h = s.view();
    let (sa, sb) = h.interval(from, to)?;
    if sa.frame.seq > sb.frame.seq {
        return Err(Error::new(
            ErrorKind::InvalidInput,
            "WHATS_CHANGED_UNSUPPORTED · Range bounds are reversed",
        ));
    }
    let s_t = sa.frame.start;
    let e_t = sb.frame.start;
    let d = e_t.saturating_sub(s_t);
    let first = h
        .ticks
        .front()
        .ok_or_else(|| Error::other("WHATS_CHANGED_EMPTY · Snapshot has no samples"))?;
    let origin = first.frame.start;
    let min_start = first.frame.start;
    let available = s_t.saturating_sub(min_start);
    let selection = json!({
        "from": from,
        "to": to,
        "startMs": rounded_ms(s_t.saturating_sub(origin)),
        "endMs": rounded_ms(e_t.saturating_sub(origin)),
        "durationMs": rounded_ms(d),
        "singlePoint": d == 0,
    });
    if d < MIN_COMPARE_US {
        return Ok(json!({
            "ok": false,
            "reason": if d == 0 { "single_point" } else { "too_short" },
            "minimumMs": rounded_ms(MIN_COMPARE_US),
            "selection": selection,
            "baseline": {
                "status": if available >= MIN_COMPARE_US && d > 0 { "ok" } else { "unusable" },
                "availableMs": rounded_ms(available),
                "requiredMs": rounded_ms(d),
            },
            "observations": [],
            "metrics": [],
        }));
    }
    let insufficient = available < d;
    let mut alternative = Value::Null;
    if insufficient {
        // Last tick whose timestamp fits into the available pre-history.
        let target_end = s_t.saturating_add(available);
        let mut best = None;
        for t in &h.ticks {
            if t.frame.start >= s_t && t.frame.start <= target_end && t.frame.seq != from {
                best = Some(t);
            }
        }
        if let Some(t) = best {
            let alt_d = t.frame.start.saturating_sub(s_t);
            if alt_d >= MIN_COMPARE_US {
                alternative = json!({
                    "from": from,
                    "to": t.frame.seq,
                    "durationMs": rounded_ms(alt_d),
                    "baselineMs": rounded_ms(available.min(alt_d)),
                });
            }
        }
    }
    if insufficient {
        return Ok(json!({
            "ok": false,
            "reason": "insufficient_history",
            "selection": selection,
            "baseline": {
                "status": "short_history",
                "availableMs": rounded_ms(available),
                "requiredMs": rounded_ms(d),
                "alternative": alternative,
            },
            "windows": {
                "b": {
                    "startMs": rounded_ms(s_t.saturating_sub(origin)),
                    "endMs": rounded_ms(e_t.saturating_sub(origin)),
                    "durationMs": rounded_ms(d),
                }
            },
            "metrics": [],
            "observations": [],
            "note": "interval_observations_available",
        }));
    }
    let a = Window {
        start: s_t.saturating_sub(d),
        end: s_t,
    };
    let b = Window {
        start: s_t,
        end: e_t,
    };
    let mut out = compare_windows(h, a, b);
    out["ok"] = json!(true);
    out["reason"] = Value::Null;
    out["selection"] = selection;
    out["baseline"] = json!({
        "status": "ok",
        "availableMs": rounded_ms(available),
        "requiredMs": rounded_ms(d),
        "alternative": Value::Null,
    });
    Ok(out)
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

    fn metric<'a>(out: &'a Value, id: &str) -> &'a Value {
        out["metrics"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["id"] == id)
            .unwrap()
    }

    fn wc01_history() -> History {
        let mut h = History::new().unwrap();
        let (mut total, mut idle, mut proc_cpu) = (0u64, 0u64, 0u64);
        for i in 0..=45u64 {
            let t = i * S;
            if i > 0 {
                let (busy, rate) = if i <= 15 {
                    (140u64, 4u64)
                } else if i <= 30 {
                    (970, 68)
                } else {
                    (170, 6)
                };
                total += 1000;
                idle += 1000 - busy;
                proc_cpu += rate * 400_000;
            }
            let ram = if (16..=30).contains(&i) {
                1434u64 << 20
            } else {
                8192u64 << 20
            };
            h.push(
                Frame {
                    seq: i,
                    start: t,
                    end: t + 100,
                    utc: 10_000_000 + 10_000_000 * i,
                    cores: 4,
                    system: Some([total, 0, idle]),
                    ram: Some([ram, 16 << 30, 50, 100]),
                    rows: vec![raw(
                        100,
                        500,
                        "worker.exe",
                        t,
                        proc_cpu,
                        3500,
                        Some([(i * 20) << 20, (i * 2) << 20]),
                    )],
                    ..Default::default()
                },
                false,
            );
        }
        h
    }

    #[test]
    fn wc01_fixture_matches_expected_changes_and_recovery() {
        let h = wc01_history();
        let snap = h.overview().unwrap();
        let out = what_changed(&snap, 15, 30).unwrap();
        assert_eq!(out["ok"], true, "{}", out);
        let cpu = metric(&out, "cpu");
        assert!((cpu["valueA"].as_f64().unwrap() - 14.0).abs() < 0.01);
        assert!((cpu["valueB"].as_f64().unwrap() - 97.0).abs() < 0.01);
        assert!((cpu["delta"].as_f64().unwrap() - 83.0).abs() < 0.01);
        let ram = metric(&out, "ram");
        assert!((ram["valueA"].as_f64().unwrap() - 8192.0).abs() < 0.01);
        assert!((ram["valueB"].as_f64().unwrap() - 1434.0).abs() < 0.01);
        assert!((ram["delta"].as_f64().unwrap() - (-6758.0)).abs() < 0.01);
        let obs = out["observations"].as_array().unwrap();
        let proc = obs.iter().find(|o| o["kind"] == "cpu").unwrap();
        assert!((proc["a"].as_f64().unwrap() - 4.0).abs() < 0.01);
        assert!((proc["b"].as_f64().unwrap() - 68.0).abs() < 0.01);
        assert!((proc["delta"].as_f64().unwrap() - 64.0).abs() < 0.01);
        assert!((proc["score"].as_f64().unwrap() - 12.8).abs() < 0.01);
        let recovery = &out["recovery"];
        assert_eq!(recovery["available"], true);
        assert!((recovery["cpuMean"].as_f64().unwrap() - 17.0).abs() < 0.01);
        assert_eq!(recovery["returnedWithin5"], true);
        assert_eq!(out["selection"]["singlePoint"], false);
        assert_eq!(out["windows"]["a"]["startMs"], 0);
        assert_eq!(out["windows"]["a"]["endMs"], 15000);
        assert_eq!(out["windows"]["b"]["startMs"], 15000);
        assert_eq!(out["windows"]["b"]["endMs"], 30000);
    }

    #[test]
    fn wc02_coverage_boundary_and_zero_io() {
        let mut h = History::new().unwrap();
        let mut total = 0u64;
        let mut idle = 0u64;
        for i in 0..=30u64 {
            let t = i * S;
            if i > 0 {
                let busy = if (11..=20).contains(&i) { 600 } else { 200 };
                total += 1000;
                idle += 1000 - busy;
            }
            let system = if i == 12 {
                None
            } else {
                Some([total, 0, idle])
            };
            let ram = if i > 10 { 2048u64 << 20 } else { 4096u64 << 20 };
            h.push(
                Frame {
                    seq: i,
                    start: t,
                    end: t + 100,
                    utc: 10 + i * 10,
                    cores: 4,
                    system,
                    ram: Some([ram, 8 << 30, 50, 100]),
                    rows: vec![raw(1, 1, "app.exe", t, i * 40 * 400_000, 10, Some([0, 0]))],
                    ..Default::default()
                },
                false,
            );
        }
        let a = Window {
            start: 0,
            end: 10 * S,
        };
        let b = Window {
            start: 10 * S,
            end: 20 * S,
        };
        let out = compare_windows(&h, a, b);
        let cpu = metric(&out, "cpu");
        assert!((cpu["coverageB"].as_f64().unwrap() - 80.0).abs() < 1e-6);
        assert!(cpu["delta"].as_f64().is_some(), "exactly 80% passes");
        assert!(cpu["suppressed"] == false);
        let ram = metric(&out, "ram");
        assert!(ram["delta"].as_f64().is_some());
        let read = metric(&out, "read");
        assert_eq!(read["valueA"], 0.0);
        assert_eq!(read["valueB"], 0.0);
        assert_eq!(read["knownZero"], true);
        assert_eq!(read["delta"], 0.0);
        // Add one missing system sample to make 3 invalid seconds in B.
        let mut h3 = History::new().unwrap();
        let (mut total, mut idle) = (0u64, 0u64);
        for i in 0..=30u64 {
            let t = i * S;
            if i > 0 {
                let busy = if (11..=20).contains(&i) { 600 } else { 200 };
                total += 1000;
                idle += 1000 - busy;
            }
            let system = if i == 12 || i == 13 {
                None
            } else {
                Some([total, 0, idle])
            };
            let ram = if i > 10 { 2048u64 << 20 } else { 4096u64 << 20 };
            h3.push(
                Frame {
                    seq: i,
                    start: t,
                    end: t + 100,
                    utc: 10 + i * 10,
                    cores: 4,
                    system,
                    ram: Some([ram, 8 << 30, 50, 100]),
                    rows: vec![raw(1, 1, "app.exe", t, i * 40 * 400_000, 10, Some([0, 0]))],
                    ..Default::default()
                },
                false,
            );
        }
        let out3 = compare_windows(&h3, a, b);
        let cpu3 = metric(&out3, "cpu");
        assert!((cpu3["coverageB"].as_f64().unwrap() - 70.0).abs() < 1e-6);
        assert_eq!(cpu3["delta"], Value::Null);
        assert_eq!(cpu3["suppressed"], true);
        assert_eq!(cpu3["reason"], "coverage");
        assert!(metric(&out3, "ram")["delta"].as_f64().is_some());
        // Missing paired counters are not a known zero.
        let mut none = History::new().unwrap();
        for i in 0..=20u64 {
            let t = i * S;
            none.push(
                Frame {
                    seq: i,
                    start: t,
                    end: t + 100,
                    utc: 10 + i * 10,
                    cores: 4,
                    system: Some([i * 1000, 0, i * 800]),
                    ram: Some([4096 << 20, 8 << 30, 50, 100]),
                    rows: vec![raw(1, 1, "app.exe", t, i * 40 * 400_000, 10, None)],
                    ..Default::default()
                },
                false,
            );
        }
        let out_none = compare_windows(&none, a, b);
        let read_none = metric(&out_none, "read");
        assert_eq!(read_none["valueA"], Value::Null);
        assert_eq!(read_none["valueB"], Value::Null);
        assert_eq!(read_none["knownZero"], false);
        assert_eq!(read_none["delta"], Value::Null);
    }

    #[test]
    fn wc02_edge_fixtures_handle_resets_cores_segments_incomplete_and_boundaries() {
        // Counter reset, core count change, incomplete enumeration and a boundary inside a sample.
        let mut h = History::new().unwrap();
        for i in 0..=4u64 {
            let t = i * S;
            let cores = if i >= 3 { 8 } else { 4 };
            let io = match i {
                0 => Some([0u64, 0]),
                1 => Some([100 << 20, 0]),
                2 => Some([50 << 20, 0]), // counter reset
                _ => Some([150 << 20, 0]),
            };
            let mut f = Frame {
                seq: i,
                start: t,
                end: t + 100,
                utc: 10 + i * 10,
                cores,
                system: Some([i * 1_000_000, 0, 0]),
                ram: Some([4096 << 20, 8 << 30, 50, 100]),
                rows: vec![raw(1, 1, "app.exe", t, 0, 10, io)],
                ..Default::default()
            };
            if i == 2 {
                f.incomplete = true;
                // Extra rows on the incomplete scan must not inflate the complete process peak.
                for p in 100..140 {
                    f.rows.push(raw(p, 1, "extra.exe", t, 0, 10, Some([0, 0])));
                }
            }
            h.push(f, false);
        }
        let snap = h.overview().unwrap();
        let a = analyze_window(
            snap.view(),
            Window {
                start: 0,
                end: 4 * S,
            },
        );
        // Pair 2-3 is invalid because the core count changed; 1-2 is valid for CPU.
        assert!((a.cpu_coverage(4 * S) - 75.0).abs() < 0.01);
        let p = &a.procs[&(1, 1)];
        // IO: pair 0-1 valid, 1-2 reset ignored, 2-3 valid, 3-4 valid => 3 of 4 seconds.
        assert!((p.io_coverage(0, 4 * S) - 75.0).abs() < 0.01);
        let expected_mib = 100.0 + 100.0;
        assert!((p.io_bytes_mib[0] - expected_mib).abs() < 0.01);
        // Incomplete frame at tick 2 is ignored for the peak count.
        assert_eq!(a.proc_peak, Some(1));
        // Window boundary inside a sample clips pairs proportionally.
        let clipped = analyze_window(
            snap.view(),
            Window {
                start: 250_000,
                end: 1_500_000,
            },
        );
        assert_eq!(clipped.sys_us, 1_250_000);
        assert_eq!(clipped.cpu_mean(), Some(100.0));
        // Multiple segments and a 30 s gap break pairs and mark a gap span.
        let mut gap = History::new().unwrap();
        for i in 0..=3u64 {
            let t = i * S;
            gap.push(
                Frame {
                    seq: i,
                    start: t,
                    end: t + 100,
                    utc: 10 + i * 10,
                    cores: 4,
                    system: Some([i * 1_000_000, 0, i * 500_000]),
                    ram: Some([4096 << 20, 8 << 30, 50, 100]),
                    rows: vec![],
                    ..Default::default()
                },
                false,
            );
        }
        gap.push(
            Frame {
                seq: 33,
                start: 33 * S,
                end: 33 * S + 100,
                utc: 10 + 33 * 10,
                cores: 4,
                system: Some([33 * 1_000_000, 0, 33 * 500_000]),
                ram: Some([4096 << 20, 8 << 30, 50, 100]),
                ..Default::default()
            },
            false,
        );
        let ga = analyze_window(
            &gap,
            Window {
                start: 0,
                end: 33 * S,
            },
        );
        assert!(ga.sys_us <= 3 * S);
        assert!(ga.spans.iter().any(|s| s.3 && s.1 - s.0 >= 30 * S));
        assert!(ga.cpu_coverage(33 * S) < 10.0);
    }

    #[test]
    fn wc03_identity_transitions_and_stable_ordering() {
        fn make(reverse_rows: bool) -> History {
            let mut h = History::new().unwrap();
            let mut a_cpu = 0u64;
            let mut b_cpu = 0u64;
            for i in 0..=20u64 {
                let t = i * S;
                let mut rows = vec![];
                if i <= 10 {
                    a_cpu += 4 * 400_000;
                    rows.push(raw(100, 1, "same.exe", t, a_cpu, 100, Some([0, 0])));
                    rows.push(raw(200, 10, "turn.exe", t, 0, 100, Some([0, 0])));
                }
                if i > 10 {
                    b_cpu += 68 * 400_000;
                    // New process with equal executable name and a new creation time.
                    rows.push(raw(101, 2, "same.exe", t, b_cpu, 100, Some([0, 0])));
                    // Reused PID with a different creation time is a separate instance.
                    rows.push(raw(200, 99, "turn.exe", t, 0, 100, Some([0, 0])));
                }
                if reverse_rows {
                    rows.reverse();
                }
                h.push(
                    Frame {
                        seq: i,
                        start: t,
                        end: t + 100,
                        utc: 10 + i * 10,
                        cores: 4,
                        system: Some([i * 1000, 0, i * 800]),
                        ram: Some([4096 << 30, 8 << 30, 50, 100]),
                        rows,
                        ..Default::default()
                    },
                    false,
                );
            }
            h
        }
        let h1 = make(false);
        let s1 = h1.overview().unwrap();
        let out1 = what_changed(&s1, 10, 20).unwrap();
        let h2 = make(true);
        let s2 = h2.overview().unwrap();
        let out2 = what_changed(&s2, 10, 20).unwrap();
        assert_eq!(out1, out2, "row order must not change the analysis");
        let obs = out1["observations"].as_array().unwrap();
        // No CPU change is invented by matching equal names or reusing a PID.
        assert!(!obs.iter().any(|o| o["kind"] == "cpu"));
        // Different instance keys are present in their own windows only.
        let only_b = out1["onlyInB"].as_array().unwrap();
        assert!(only_b.iter().any(|o| o["key"] == "101-2"));
        assert!(only_b.iter().any(|o| o["key"] == "200-99"));
        assert!(only_b.iter().all(|o| o.get("a").is_none()));
        let only_a = out1["onlyInA"].as_array().unwrap();
        assert!(only_a.iter().any(|o| o["key"] == "100-1"));
        assert!(only_a.iter().any(|o| o["key"] == "200-10"));
        // The transition at the first pair of B (10 s -> 11 s) is positive evidence.
        let appeared = obs
            .iter()
            .find(|o| o["kind"] == "appeared")
            .expect("first B pair appearance must be reported");
        assert_eq!(appeared["evidence"], "transition");
        assert_eq!(appeared["count"], 2);
        let appeared_keys: Vec<&str> = appeared["instances"]
            .as_array()
            .unwrap()
            .iter()
            .map(|o| o["key"].as_str().unwrap())
            .collect();
        assert!(appeared_keys.contains(&"101-2"));
        assert!(appeared_keys.contains(&"200-99"));
        let disappeared = obs
            .iter()
            .find(|o| o["kind"] == "disappeared")
            .expect("first B pair disappearance must be reported");
        assert_eq!(disappeared["evidence"], "transition");
        assert_eq!(disappeared["count"], 2);
        let disappeared_keys: Vec<&str> = disappeared["instances"]
            .as_array()
            .unwrap()
            .iter()
            .map(|o| o["key"].as_str().unwrap())
            .collect();
        assert!(disappeared_keys.contains(&"100-1"));
        assert!(disappeared_keys.contains(&"200-10"));
        // Missing scans suppress transition claims.
        let mut unknown = History::new().unwrap();
        for i in 0..=20u64 {
            let t = i * S;
            let mut rows = vec![raw(100, 1, "same.exe", t, 0, 100, Some([0, 0]))];
            let mut unknown_pids = vec![];
            if i > 10 {
                rows = vec![raw(101, 2, "same.exe", t, 0, 100, Some([0, 0]))];
                if i == 11 {
                    unknown_pids.push(777);
                }
            }
            let f = Frame {
                seq: i,
                start: t,
                end: t + 100,
                utc: 10 + i * 10,
                cores: 4,
                system: Some([i * 1000, 0, i * 800]),
                ram: Some([4096 << 20, 8 << 30, 50, 100]),
                rows,
                ..Default::default()
            };
            let mut f = f;
            f.rows.retain(|r| !unknown_pids.contains(&r.pid));
            h_missing_push(&mut unknown, f, i == 11, unknown_pids);
        }
        // At least the unknown boundary scan cannot establish a transition.
        let u = what_changed(&unknown.overview().unwrap(), 10, 20).unwrap();
        let kinds: Vec<_> = u["observations"]
            .as_array()
            .unwrap()
            .iter()
            .map(|o| o["kind"].as_str().unwrap())
            .collect();
        assert!(!kinds.contains(&"appeared") && !kinds.contains(&"disappeared"));
    }

    fn h_missing_push(h: &mut History, frame: Frame, _incomplete: bool, unknown: Vec<u32>) {
        h.push(frame, false);
        if !unknown.is_empty() {
            // `History` stores unknown PIDs only during push; rebuild the boundary scan with unknown.
            let mut last = h.ticks.pop_back().unwrap();
            let tick = std::sync::Arc::make_mut(&mut last);
            tick.unknown = unknown;
            h.ticks.push_back(last);
        }
    }

    #[test]
    fn wc03_short_history_offers_explicit_alternative_and_single_point_explains() {
        let h = wc01_history();
        let snap = h.overview().unwrap();
        let single = what_changed(&snap, 10, 10).unwrap();
        assert_eq!(single["ok"], false);
        assert_eq!(single["reason"], "single_point");
        let short = what_changed(&snap, 2, 4).unwrap();
        assert_eq!(short["reason"], "too_short");
        let insufficient = what_changed(&snap, 7, 22).unwrap();
        assert_eq!(insufficient["ok"], false);
        assert_eq!(insufficient["reason"], "insufficient_history");
        assert_eq!(insufficient["baseline"]["availableMs"], 7000);
        assert_eq!(insufficient["baseline"]["requiredMs"], 15000);
        let alt = &insufficient["baseline"]["alternative"];
        assert_eq!(alt["from"], 7);
        assert_eq!(alt["durationMs"], 7000);
        assert_eq!(alt["to"], 14);
        // Explicit shorter window recomputes successfully with a matching baseline.
        let retry = what_changed(
            &snap,
            alt["from"].as_u64().unwrap(),
            alt["to"].as_u64().unwrap(),
        )
        .unwrap();
        assert_eq!(retry["ok"], true, "{}", retry);
        assert_eq!(retry["windows"]["b"]["durationMs"], 7000);
        assert_eq!(retry["windows"]["a"]["durationMs"], 7000);
    }

    fn transition_frame(seq: u64, rows: Vec<Raw>) -> Frame {
        let t = seq * S;
        Frame {
            seq,
            start: t,
            end: t + 100,
            utc: 10 + seq * 10,
            cores: 4,
            system: Some([seq * 1000, 0, seq * 800]),
            ram: Some([4096 << 20, 8 << 30, 50, 100]),
            rows,
            ..Default::default()
        }
    }

    #[test]
    fn wc03_transitions_use_incident_window_only() {
        let mut h = History::new().unwrap();
        for i in 0..=20u64 {
            let t = i * S;
            let mut rows = vec![raw(1, 1, "base.exe", t, i * 400_000, 10, Some([0, 0]))];
            if i >= 3 {
                rows.push(raw(2, 2, "early.exe", t, i * 400_000, 10, Some([0, 0])));
            }
            if i >= 13 {
                rows.push(raw(3, 3, "late.exe", t, i * 400_000, 10, Some([0, 0])));
            }
            if i <= 7 {
                rows.push(raw(4, 4, "gone-a.exe", t, i * 400_000, 10, Some([0, 0])));
            }
            if i <= 17 {
                rows.push(raw(5, 5, "gone-b.exe", t, i * 400_000, 10, Some([0, 0])));
            }
            h.push(transition_frame(i, rows), false);
        }
        let out = what_changed(&h.overview().unwrap(), 10, 20).unwrap();
        assert_eq!(out["ok"], true, "{out}");
        let obs = out["observations"].as_array().unwrap();
        // A process that appeared at 3 s (A only) is not an incident transition.
        let appeared: Vec<_> = obs.iter().filter(|o| o["kind"] == "appeared").collect();
        assert_eq!(appeared.len(), 1, "{out}");
        assert_eq!(appeared[0]["count"], 1, "{out}");
        let keys: Vec<&str> = appeared[0]["instances"]
            .as_array()
            .unwrap()
            .iter()
            .map(|o| o["key"].as_str().unwrap())
            .collect();
        assert_eq!(keys, vec!["3-3"], "only the 13 s appearance is in B");
        // A process that disappeared at 8 s (A only) is not an incident transition.
        let disappeared: Vec<_> = obs.iter().filter(|o| o["kind"] == "disappeared").collect();
        assert_eq!(disappeared.len(), 1, "{out}");
        assert_eq!(disappeared[0]["count"], 1, "{out}");
        let keys: Vec<&str> = disappeared[0]["instances"]
            .as_array()
            .unwrap()
            .iter()
            .map(|o| o["key"].as_str().unwrap())
            .collect();
        assert_eq!(keys, vec!["5-5"], "only the 18 s disappearance is in B");
    }

    #[test]
    fn wc03_transitions_handle_boundary_and_pid_reuse() {
        let mut h = History::new().unwrap();
        for i in 0..=20u64 {
            let t = i * S;
            let mut rows = vec![raw(1, 1, "base.exe", t, i * 400_000, 10, Some([0, 0]))];
            if i <= 10 {
                rows.push(raw(10, 10, "old.exe", t, i * 400_000, 10, Some([0, 0])));
            } else {
                rows.push(raw(11, 11, "new.exe", t, i * 400_000, 10, Some([0, 0])));
            }
            if i <= 10 {
                rows.push(raw(200, 10, "turn.exe", t, i * 400_000, 10, Some([0, 0])));
            } else {
                rows.push(raw(200, 99, "turn.exe", t, i * 400_000, 10, Some([0, 0])));
            }
            // Right endpoint at B.start (tick 10) belongs to A, so the tick 9 -> 10
            // transitions are not incident-window transitions.
            if i < 10 {
                rows.push(raw(
                    12,
                    12,
                    "at-boundary.exe",
                    t,
                    i * 400_000,
                    10,
                    Some([0, 0]),
                ));
            }
            if i >= 10 {
                rows.push(raw(
                    13,
                    13,
                    "from-boundary.exe",
                    t,
                    i * 400_000,
                    10,
                    Some([0, 0]),
                ));
            }
            h.push(transition_frame(i, rows), false);
        }
        let out = what_changed(&h.overview().unwrap(), 10, 20).unwrap();
        let obs = out["observations"].as_array().unwrap();
        let keys_for = |kind: &str| -> Vec<String> {
            obs.iter()
                .find(|o| o["kind"] == kind)
                .and_then(|o| o["instances"].as_array())
                .map(|list| {
                    list.iter()
                        .map(|o| o["key"].as_str().unwrap().to_string())
                        .collect()
                })
                .unwrap_or_default()
        };
        let appeared = keys_for("appeared");
        assert!(appeared.contains(&"11-11".into()), "{out}");
        assert!(appeared.contains(&"200-99".into()), "{out}");
        assert!(!appeared.contains(&"12-12".into()), "{out}");
        assert!(!appeared.contains(&"13-13".into()), "{out}");
        let disappeared = keys_for("disappeared");
        assert!(disappeared.contains(&"10-10".into()), "{out}");
        assert!(disappeared.contains(&"200-10".into()), "{out}");
        assert!(!disappeared.contains(&"12-12".into()), "{out}");
        assert!(!disappeared.contains(&"13-13".into()), "{out}");
    }

    #[test]
    fn wc03_incomplete_scan_does_not_establish_transition() {
        let mut h = History::new().unwrap();
        for i in 0..=20u64 {
            let t = i * S;
            let mut rows = vec![raw(1, 1, "base.exe", t, i * 400_000, 10, Some([0, 0]))];
            // Appears on an incomplete scan and stays: no transition evidence.
            if i >= 13 {
                rows.push(raw(3, 3, "late.exe", t, i * 400_000, 10, Some([0, 0])));
            }
            // Positive control: a clean appearance at 15 s must still be reported.
            if i >= 15 {
                rows.push(raw(6, 6, "clean.exe", t, i * 400_000, 10, Some([0, 0])));
            }
            // Disappears across incomplete scans around the transition.
            if i <= 16 {
                rows.push(raw(4, 4, "gone.exe", t, i * 400_000, 10, Some([0, 0])));
            }
            // Positive control: a clean disappearance at 15 s.
            if i <= 14 {
                rows.push(raw(
                    7,
                    7,
                    "clean-gone.exe",
                    t,
                    i * 400_000,
                    10,
                    Some([0, 0]),
                ));
            }
            let mut f = transition_frame(i, rows);
            if i == 13 || i == 17 || i == 18 {
                f.incomplete = true;
            }
            h.push(f, false);
        }
        let out = what_changed(&h.overview().unwrap(), 10, 20).unwrap();
        let obs = out["observations"].as_array().unwrap();
        let keys = |kind: &str| -> Vec<String> {
            obs.iter()
                .find(|o| o["kind"] == kind)
                .and_then(|o| o["instances"].as_array())
                .map(|list| {
                    list.iter()
                        .map(|o| o["key"].as_str().unwrap().to_string())
                        .collect()
                })
                .unwrap_or_default()
        };
        assert_eq!(keys("appeared"), vec!["6-6"], "{out}");
        assert_eq!(keys("disappeared"), vec!["7-7"], "{out}");
    }

    #[test]
    fn wc02_io_direction_coverage_and_delta_validity_are_independent() {
        // Ten 1 s intervals: read counter decreases (invalid), write increases by 1 MiB/s.
        let mut h = History::new().unwrap();
        for i in 0..=20u64 {
            let t = i * S;
            let read = (20 - i) << 20;
            let write = i << 20;
            h.push(
                transition_frame(
                    i,
                    vec![raw(1, 1, "io.exe", t, i * 400_000, 10, Some([read, write]))],
                ),
                false,
            );
        }
        let snap = h.overview().unwrap();
        let window = |a: u64, b: u64| Window {
            start: a * S,
            end: b * S,
        };
        let whole = analyze_window(snap.view(), window(0, 10));
        assert_eq!(whole.io_coverage(0, 10 * S), 0.0);
        assert!((whole.io_coverage(1, 10 * S) - 100.0).abs() < 1e-9);
        assert_eq!(whole.io_rate(0), None);
        assert!((whole.io_rate(1).unwrap() - 1.0).abs() < 1e-9);
        assert!((whole.procs[&(1, 1)].io_rate(1).unwrap() - 1.0).abs() < 1e-9);
        assert_eq!(whole.procs[&(1, 1)].io_coverage(1, 10 * S), 100.0);

        let out = compare_windows(&h, window(0, 10), window(10, 20));
        let read = metric(&out, "read");
        let write = metric(&out, "write");
        assert_eq!(read["delta"], Value::Null);
        assert_eq!(read["reason"], "coverage");
        assert_eq!(read["coverageA"], 0.0);
        assert_eq!(read["coverageB"], 0.0);
        assert_eq!(write["coverageA"], 100.0);
        assert_eq!(write["coverageB"], 100.0);
        assert_eq!(write["delta"], json!(0.0));
        assert_eq!(write["suppressed"], false);
        assert_eq!(write["reason"], Value::Null);

        // Reverse the directions: reads are valid 1 MiB/s, writes reset and are suppressed.
        let mut reverse = History::new().unwrap();
        for i in 0..=20u64 {
            let t = i * S;
            let read = i << 20;
            let write = (20 - i) << 20;
            reverse.push(
                transition_frame(
                    i,
                    vec![raw(1, 1, "io.exe", t, i * 400_000, 10, Some([read, write]))],
                ),
                false,
            );
        }
        let out = compare_windows(&reverse, window(0, 10), window(10, 20));
        let read = metric(&out, "read");
        let write = metric(&out, "write");
        assert_eq!(read["coverageA"], 100.0);
        assert_eq!(read["coverageB"], 100.0);
        assert_eq!(read["delta"], json!(0.0));
        assert_eq!(read["suppressed"], false);
        assert_eq!(write["delta"], Value::Null);
        assert_eq!(write["reason"], "coverage");
        assert_eq!(write["coverageA"], 0.0);
        assert_eq!(write["coverageB"], 0.0);
    }
}
