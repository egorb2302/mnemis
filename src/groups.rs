use crate::{
    history::{History, Key, Stats},
    tree,
};
use serde_json::{Value, json};
use std::collections::HashMap;

#[derive(Default)]
struct Group {
    frames: usize,
    members: usize,
    integral: f64,
    measured: bool,
    min_coverage: Option<f64>,
    peak: Option<u64>,
    partial: bool,
    changed: bool,
}

pub fn summarize(h: &History, stats: &HashMap<Key, Stats>, lo: u64, hi: u64) -> Vec<Value> {
    let mut groups = HashMap::<Option<Key>, Group>::new();
    let mut roots = HashMap::new();
    let duration = hi - lo;
    for (&key, r) in stats {
        let root = h.label_root(key, hi);
        roots.insert(key, root);
        let g = groups.entry(root).or_default();
        g.members += 1;
        g.integral += r.cpu.integral;
        g.measured |= r.cpu.us > 0;
        let coverage = r.cpu.coverage(duration).unwrap_or_default();
        g.min_coverage = Some(g.min_coverage.unwrap_or(100.).min(coverage));
    }
    let mut frame = HashMap::<Option<Key>, (usize, Option<u64>)>::new();
    let mut incomplete = false;
    let mut frames = 0;
    for tick in h
        .ticks
        .iter()
        .filter(|t| t.frame.start >= lo && t.frame.end <= hi)
    {
        frames += 1;
        incomplete |= tick.frame.incomplete || !tick.unknown.is_empty();
        for (key, counters) in &tick.rows {
            let Some(&root) = roots.get(key) else {
                continue;
            };
            let (n, sum) = frame.entry(root).or_default();
            *n += 1;
            if let Some([bytes, _]) = counters.mem {
                *sum = Some(sum.unwrap_or_default().saturating_add(bytes));
            } else {
                groups.get_mut(&root).unwrap().partial = true;
            }
        }
        for (root, (size, sum)) in frame.drain() {
            let g = groups.get_mut(&root).unwrap();
            g.frames += 1;
            g.peak = g.peak.max(sum);
            g.changed |= size != g.members;
        }
    }
    let mut rows: Vec<_> = groups.into_iter().collect();
    rows.sort_by(|a, b| b.1.integral.total_cmp(&a.1.integral).then(a.0.cmp(&b.0)));
    rows.into_iter()
        .map(|(root, g)| {
            json!({
                "root":root.map(tree::id),"pid":root.map(|k|k.0),
                "label":root.and_then(|k|h.cards[&k].label.as_ref()),
                "members":g.members,"peak":g.peak,"changed":g.changed||g.frames!=frames,
                "contribution":(g.measured && duration>0).then(||g.integral/duration as f64),
                "coverage":g.min_coverage,"partial":g.partial||incomplete
            })
        })
        .collect()
}
