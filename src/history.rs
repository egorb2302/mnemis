use crate::win::*;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;
pub type Key = (u32, u64);
#[derive(Default, Clone)]
pub struct Card {
    pub label: Option<String>,
    pub name: String,
    pub parent: Option<Key>,
    pub linked_at: Option<u64>,
    pub last: u64,
    pub absent: Option<u64>,
    pub truncated: bool,
}
#[derive(Clone)]
pub struct Tick {
    pub frame: Frame,
    pub segment: u64,
    pub rows: Vec<(Key, Counters)>,
    pub unknown: Vec<u32>,
}
pub struct History {
    pub id: u128,
    pub ticks: VecDeque<Arc<Tick>>,
    pub cards: HashMap<Key, Card>,
    pub jumps: u64,
    pub gaps: u64,
    pub evicted: u64,
    pub pressure: bool,
    pub(crate) size: usize,
}
pub fn span(a: u64, b: u64) -> Option<u64> {
    b.checked_sub(a).filter(|v| (1..=2500000).contains(v))
}
impl History {
    pub fn check_label_value(name: &str) -> std::io::Result<()> {
        if name.trim() != name
            || name.is_empty()
            || name.chars().count() > 64
            || name.chars().any(char::is_control)
        {
            return Err(std::io::Error::other(
                "Label must contain 1 to 64 characters without control characters",
            ));
        }
        Ok(())
    }
    pub fn check_label(&self, key: Key, value: Option<&str>) -> std::io::Result<()> {
        let c = self
            .cards
            .get(&key)
            .ok_or_else(|| std::io::Error::other("Run is no longer in the history"))?;
        if let Some(name) = value {
            Self::check_label_value(name)?;
            if c.label.is_none() && self.cards.values().filter(|c| c.label.is_some()).count() >= 500
            {
                return Err(std::io::Error::other("Limit of 500 labels reached"));
            }
        }
        Ok(())
    }
    pub fn label_root(&self, mut key: Key, end: u64) -> Option<Key> {
        for _ in 0..64 {
            let card = self.cards.get(&key)?;
            if card.label.is_some() {
                return Some(key);
            }
            key = card.parent_at(end)?;
        }
        None
    }
    pub fn new() -> std::io::Result<Self> {
        Ok(Self {
            id: uuid()?,
            ticks: VecDeque::new(),
            cards: HashMap::new(),
            jumps: 0,
            gaps: 0,
            evicted: 0,
            pressure: false,
            size: 0,
        })
    }
    pub fn push(&mut self, mut f: Frame, boundary: bool) {
        if let Some(prev) = self.ticks.back() {
            let p = &prev.frame;
            if boundary || p.seq.checked_add(1) != Some(f.seq) || span(p.start, f.start).is_none() {
                self.gaps += 1
            }
            if (f.utc as i128 - p.utc as i128 - 10 * (f.start as i128 - p.start as i128)).abs()
                > 10_000_000
            {
                self.jumps += 1
            }
        }
        let mut present = HashMap::new();
        let mut rows = Vec::with_capacity(f.rows.len());
        let mut unknown = Vec::new();
        for r in &f.rows {
            present.insert(r.pid, r.sample.map(|(b, _)| b));
        }
        if !f.incomplete {
            for (&(pid, b), c) in &mut self.cards {
                if c.absent.is_none()
                    && match present.get(&pid) {
                        None => true,
                        Some(Some(x)) => *x != b,
                        _ => false,
                    }
                {
                    c.absent = Some(f.start)
                }
            }
        }
        for r in std::mem::take(&mut f.rows) {
            let Some((born, v)) = r.sample else {
                unknown.push(r.pid);
                continue;
            };
            let k = (r.pid, born);
            let parent = present
                .get(&r.parent)
                .copied()
                .flatten()
                .filter(|&b| b < born && r.pid != r.parent)
                .map(|b| (r.parent, b));
            let card = self.cards.entry(k).or_insert_with(|| Card {
                name: r.name,
                ..Default::default()
            });
            card.last = v.at;
            if card.parent.is_none() && !card.truncated {
                card.parent = parent;
                card.linked_at = parent.map(|_| f.end);
            }
            rows.push((k, v));
        }
        self.size += rows.capacity() * size_of::<(Key, Counters)>()
            + size_of::<Tick>()
            + unknown.capacity() * size_of::<u32>();
        let time = f.start;
        self.ticks.push_back(Arc::new(Tick {
            frame: f,
            segment: self.gaps,
            rows,
            unknown,
        }));
        while self.ticks.len() > 1
            && (self.size + self.cards.len() * 320 > 32 * 1024 * 1024
                || time.saturating_sub(self.ticks.front().unwrap().frame.start) >= 1_200_000_000)
        {
            self.pressure =
                time.saturating_sub(self.ticks.front().unwrap().frame.start) < 1_200_000_000;
            let old = self.ticks.pop_front().unwrap();
            self.size -= old.rows.capacity() * size_of::<(Key, Counters)>()
                + size_of::<Tick>()
                + old.unknown.capacity() * size_of::<u32>();
            self.evicted += 1;
            let cutoff = self.ticks.front().unwrap().frame.start;
            let mut keep = HashSet::new();
            for (&k, c) in &self.cards {
                if c.last >= cutoff {
                    let mut p = Some(k);
                    for _ in 0..64 {
                        let Some(key) = p else { break };
                        if !keep.insert(key) {
                            break;
                        }
                        p = self.cards.get(&key).and_then(|c| c.parent)
                    }
                }
            }
            self.cards.retain(|k, _| keep.contains(k));
            for c in self.cards.values_mut() {
                if c.parent.is_some_and(|p| !keep.contains(&p)) {
                    c.parent = None;
                    c.linked_at = None;
                    c.truncated = true
                }
            }
        }
    }
    pub fn root(&self, mut k: Key, labels: &HashMap<Key, String>) -> Option<Key> {
        for _ in 0..64 {
            if labels.contains_key(&k) {
                return Some(k);
            }
            k = self.cards.get(&k)?.parent?
        }
        None
    }
}
impl Card {
    pub fn parent_at(&self, end: u64) -> Option<Key> {
        self.parent
            .filter(|_| self.linked_at.is_some_and(|t| t <= end))
    }
    pub fn state(&self, at: Option<u64>, start: u64, end: u64) -> &'static str {
        if self.absent.is_some_and(|t| t <= end) {
            "disappeared"
        } else if at.is_none_or(|t| t < start) {
            "unknown"
        } else {
            "visible"
        }
    }
}
pub fn pct(n: u64, d: u64) -> Option<f64> {
    (d > 0 && n <= d).then(|| 100. * n as f64 / d as f64)
}
pub fn capture_start(marker: u64, available: u64) -> u64 {
    marker
        .saturating_sub(120_000_000)
        .max(available)
        .min(marker)
}
pub fn rate(bytes: f64, us: u64) -> Option<f64> {
    (us > 0).then(|| bytes * 1e6 / us as f64 / 1048576.)
}
pub fn group_peak(ticks: impl Iterator<Item = Vec<Option<u64>>>) -> Option<u64> {
    ticks
        .filter(|v| !v.is_empty())
        .filter_map(|v| v.into_iter().try_fold(0u64, |sum, x| sum.checked_add(x?)))
        .max()
}
pub fn machine(a: [u64; 3], b: [u64; 3]) -> Option<f64> {
    let d = b[0]
        .checked_sub(a[0])?
        .checked_add(b[1].checked_sub(a[1])?)?;
    pct(d.checked_sub(b[2].checked_sub(a[2])?)?, d)
}
pub fn cpu(a: Counters, b: Counters, n: u32) -> Option<f64> {
    pct(
        b.cpu.checked_sub(a.cpu)?,
        span(a.at, b.at)?.checked_mul(10 * n as u64)?,
    )
}
#[derive(Default, Debug)]
pub struct Mean {
    pub integral: f64,
    pub us: u64,
}
impl Mean {
    pub fn add(&mut self, v: f64, dt: u64) {
        self.integral += v * dt as f64;
        self.us += dt
    }
    pub fn avg(&self) -> Option<f64> {
        (self.us > 0).then(|| self.integral / self.us as f64)
    }
    pub fn coverage(&self, total: u64) -> Option<f64> {
        pct(self.us, total)
    }
}
impl Mean {
    pub fn comparable(&self, total: u64) -> bool {
        self.coverage(total).is_some_and(|v| v >= 80.)
    }
}
#[derive(Default, Debug)]
pub struct Stats {
    pub cpu: Mean,
    pub first: Option<u64>,
    pub last: Option<u64>,
    pub bytes: [f64; 2],
    pub io_us: [u64; 2],
    pub samples: u32,
    pub continuous_mem: u32,
    pub memory_samples: u32,
    pub working_peak: Option<u64>,
    pub peak: Option<u64>,
    pub first_seen: Option<u64>,
    pub last_seen: Option<u64>,
}
impl History {
    pub fn range(&self, lo: u64, hi: u64) -> (Mean, HashMap<Key, Stats>) {
        let mut sys = Mean::default();
        let mut out = HashMap::<Key, Stats>::new();
        let mut prev: Option<&Tick> = None;
        let mut before: HashMap<Key, Counters> = HashMap::new();
        let start = self
            .ticks
            .partition_point(|t| t.frame.start < lo)
            .saturating_sub(2);
        for tick in self.ticks.iter().skip(start) {
            if prev.is_some_and(|p| p.frame.start > hi) {
                break;
            }
            let f = &tick.frame;
            let adjacent = prev.filter(|p| p.segment == tick.segment);
            let same = adjacent.is_some_and(|p| p.frame.cores == f.cores && f.cores > 0);
            if same {
                let p = &adjacent.unwrap().frame;
                if let Some(v) = p.system.zip(f.system).and_then(|(a, b)| machine(a, b)) {
                    sys.add(v, hi.min(f.start).saturating_sub(lo.max(p.start)))
                }
            }
            for &(k, b) in &tick.rows {
                if (lo..=hi).contains(&b.at) {
                    let r = out.entry(k).or_default();
                    r.samples += 1;
                    r.first_seen.get_or_insert(b.at);
                    r.last_seen = Some(b.at);
                    if adjacent.is_none()
                        || before.get(&k).and_then(|a| span(a.at, b.at)).is_none()
                        || b.mem.is_none()
                    {
                        r.continuous_mem = 0;
                        r.first = None;
                        r.last = None
                    }
                    if let Some([m, working]) = b.mem {
                        r.memory_samples += 1;
                        r.working_peak = Some(r.working_peak.unwrap_or_default().max(working));
                        r.peak = Some(r.peak.unwrap_or_default().max(m));
                        r.continuous_mem += 1;
                        r.first.get_or_insert(m);
                        r.last = Some(m)
                    }
                }
                if adjacent.is_none() {
                    continue;
                }
                let Some(&a): Option<&Counters> = before.get(&k) else {
                    continue;
                };
                let Some(full) = span(a.at, b.at) else {
                    continue;
                };
                let dt = hi.min(b.at).saturating_sub(lo.max(a.at));
                if dt == 0 {
                    continue;
                }
                let r = out.entry(k).or_default();
                if same && let Some(v) = cpu(a, b, f.cores) {
                    r.cpu.add(v, dt)
                }
                if let Some((x, y)) = a.io.zip(b.io) {
                    for i in 0..2 {
                        if let Some(d) = y[i].checked_sub(x[i]) {
                            r.bytes[i] += d as f64 * dt as f64 / full as f64;
                            r.io_us[i] += dt
                        }
                    }
                }
            }
            before.clear();
            before.extend(tick.rows.iter().copied());
            prev = Some(tick)
        }
        (sys, out)
    }
}
