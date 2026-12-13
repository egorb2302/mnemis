use crate::{
    history::{Tick, machine, pct, rate, span},
    snapshot::Snapshot,
};
use serde_json::{Value, json};
use std::io;

pub fn process_series(
    s: &Snapshot,
    key: crate::history::Key,
    from: u64,
    to: u64,
) -> io::Result<Value> {
    let h = s.view();
    let bounds = s.bounds();
    if from < bounds.0 || to > bounds.1 || !h.cards.contains_key(&key) {
        return Err(io::Error::other("Запуск вне записи"));
    }
    let (left, right) = h.interval(from, to)?;
    let mut previous: Option<&Tick> = None;
    let mut samples = vec![];
    let mut children = std::collections::BTreeMap::new();
    for t in h.ticks.iter().filter(|t| t.frame.seq <= to) {
        if t.frame.seq >= from {
            for (child, _) in &t.rows {
                if h.cards[child].parent_at(right.frame.end) == Some(key) {
                    children
                        .entry(*child)
                        .or_insert_with(|| format!("{} · {}", h.cards[child].name, child.0));
                }
            }
            let at = |tick: &Tick| tick.rows.iter().find(|r| r.0 == key).map(|r| r.1);
            let current = at(t);
            let prev = previous.filter(|p| p.segment == t.segment);
            let pair = prev.and_then(at).zip(current);
            let cpu = pair
                .filter(|_| prev.is_some_and(|p| p.frame.cores == t.frame.cores))
                .and_then(|(a, b)| crate::history::cpu(a, b, t.frame.cores));
            let speed = |i: usize| {
                pair.and_then(|(a, b)| {
                    rate(b.io?[i].checked_sub(a.io?[i])? as f64, span(a.at, b.at)?)
                })
            };
            let mem = current.and_then(|v| v.mem);
            samples.push(json!({"seq":t.frame.seq,"seconds":(t.frame.start-left.frame.start) as f64/1e6,
                "present":current.is_some(),"gap":previous.is_some()&&prev.is_none(),"cpu":cpu,
                "private":mem.map(|v|v[0]),"working":mem.map(|v|v[1]),"read":speed(0),"write":speed(1)}));
        }
        previous = Some(t)
    }
    Ok(
        json!({"samples":samples,"count":children.len(),"children":children.into_values().take(50).collect::<Vec<_>>()}),
    )
}

#[derive(Default)]
struct Diagnostics {
    frames: usize,
    ram: usize,
    commit: usize,
    io: usize,
    partial_io: usize,
    incomplete: usize,
    unidentified: usize,
    session_errors: u64,
}
impl Diagnostics {
    fn observe(&mut self, t: &Tick, sample: &Value) {
        if self.frames > 0 && !sample["io"].is_null() {
            self.io += 1;
            self.partial_io += usize::from(sample["partial"] == true);
        }
        self.frames += 1;
        self.ram += usize::from(t.frame.ram.is_some());
        self.commit += usize::from(!sample["commit"].is_null());
        self.incomplete += usize::from(t.frame.incomplete);
        self.unidentified += t.unknown.len();
        self.session_errors += u64::from(t.frame.session_errors);
    }
    fn report(&self, cpu_us: u64) -> Value {
        json!({"frames":self.frames,"ram":self.ram,"commit":self.commit,
            "io":self.io,"partialIo":self.partial_io,"incomplete":self.incomplete,
            "unidentified":self.unidentified,"sessionErrors":self.session_errors,
            "cpuSeconds":cpu_us as f64/1e6})
    }
}

fn point(previous: Option<&Tick>, t: &Tick) -> Value {
    let f = &t.frame;
    let prev = previous.filter(|p| p.segment == t.segment);
    let cpu = prev
        .filter(|p| p.frame.cores == f.cores && f.cores > 0)
        .and_then(|p| machine(p.frame.system?, f.system?));
    let mut contributors = 0;
    let io = prev.and_then(|p| {
        let old: std::collections::HashMap<_, _> = p.rows.iter().map(|(k, r)| (*k, r)).collect();
        t.rows
            .iter()
            .filter_map(|(k, r)| {
                let a = old.get(k)?;
                let first = a.io?;
                let last = r.io?;
                let delta = last[0]
                    .checked_sub(first[0])?
                    .checked_add(last[1].checked_sub(first[1])?)?;
                rate(delta as f64, span(a.at, r.at)?)
            })
            .inspect(|_| contributors += 1)
            .reduce(|x, y| x + y)
    });
    let ram = f.ram;
    let clock = (f.utc / 10_000_000) as i64 - 11644473600;
    let partial = f.incomplete
        || !t.unknown.is_empty()
        || contributors < t.rows.len()
        || prev.is_some_and(|p| {
            p.frame.incomplete || !p.unknown.is_empty() || p.rows.len() > contributors
        });
    json!({"seq":f.seq,"time":clock,"offset":f.offset,"cpu":cpu,"free":ram.map(|r|r[0]),"total":ram.map(|r|r[1]),"commit":ram.and_then(|r|pct(r[2],r[3])),"io":io,"gap":previous.is_some()&&prev.is_none(),"partial":partial,"contributors":contributors})
}

pub fn comparison(s: &Snapshot, key: &str) -> std::io::Result<Value> {
    use crate::history::cpu;
    let (a, b) = s.bounds();
    let h = s.view();
    let (first, _) = h.interval(a, b)?;
    let start = first.frame.start;
    let mut prev: Option<&Tick> = None;
    let mut points = vec![];
    let mut choices = std::collections::BTreeMap::new();
    let selected = if key.is_empty() {
        None
    } else {
        let (pid, born) = key
            .split_once('-')
            .ok_or_else(|| io::Error::other("Некорректный экземпляр"))?;
        Some((
            pid.parse::<u32>().map_err(io::Error::other)?,
            born.parse::<u64>().map_err(io::Error::other)?,
        ))
    };
    for t in h.ticks.iter().filter(|t| (a..=b).contains(&t.frame.seq)) {
        let f = &t.frame;
        let mut bytes = None;
        let mut process = None;
        let old: std::collections::HashMap<_, _> = prev
            .filter(|p| p.segment == t.segment)
            .into_iter()
            .flat_map(|p| p.rows.iter().copied())
            .collect();
        for &(k, v) in &t.rows {
            choices.entry(k).or_insert_with(|| {
                format!(
                    "{} · {} · +{:.1} с",
                    h.cards[&k].name,
                    k.0,
                    (f.start - start) as f64 / 1e6
                )
            });
            let Some(&u) = old.get(&k) else { continue };
            if Some(k) == selected && prev.is_some_and(|p| p.frame.cores == f.cores) {
                process = cpu(u, v, f.cores);
            }
            if let Some((x, y)) = u.io.zip(v.io)
                && span(u.at, v.at).is_some()
            {
                for i in 0..2 {
                    if let Some(d) = y[i].checked_sub(x[i]) {
                        *bytes.get_or_insert(0.) += d as f64 / 1048576.;
                    }
                }
            }
        }
        let p = point(prev, t);
        points.push(json!({"t":(f.start-start)as f64/1e6,"cpu":p["cpu"],"ram":f.ram.map(|r|r[0]as f64/1048576.),"commit":p["commit"],"io":bytes,"partial":p["partial"],"gap":p["gap"],"cores":f.cores,"total":p["total"],"process":process}));
        prev = Some(t);
    }
    if choices.len() > 3000 {
        return Err(io::Error::other(
            "Слишком много процессов для сравнения. Выбери более короткий снимок",
        ));
    }
    let choices: Vec<_> = choices
        .into_iter()
        .map(|((pid, born), name)| (format!("{pid}-{born}"), name))
        .collect();
    Ok(
        json!({"points":points,"choices":choices,"marker":s.marker().map(|m|m.saturating_sub(start)as f64/1e6),"key":key}),
    )
}
pub fn render(
    s: &Snapshot,
    selection: Option<(u64, u64)>,
    search: &str,
    page: usize,
) -> io::Result<Value> {
    render_window(s, None, None, selection, search, page)
}
pub fn render_window(
    s: &Snapshot,
    window: Option<(u64, u64)>,
    seconds: Option<u64>,
    selection: Option<(u64, u64)>,
    search: &str,
    page: usize,
) -> io::Result<Value> {
    render_table(s, window, seconds, selection, search, page, None)
}

pub fn render_table(
    s: &Snapshot,
    window: Option<(u64, u64)>,
    seconds: Option<u64>,
    selection: Option<(u64, u64)>,
    search: &str,
    page: usize,
    collapsed: Option<&[String]>,
) -> io::Result<Value> {
    render_sorted(
        s,
        window,
        seconds,
        selection,
        search,
        page,
        Table {
            instant: false,
            collapsed,
            sort: "contribution",
        },
    )
}
pub struct Table<'a> {
    pub instant: bool,
    pub collapsed: Option<&'a [String]>,
    pub sort: &'a str,
}
pub fn render_sorted(
    s: &Snapshot,
    window: Option<(u64, u64)>,
    seconds: Option<u64>,
    selection: Option<(u64, u64)>,
    search: &str,
    page: usize,
    table: Table<'_>,
) -> io::Result<Value> {
    use crate::tree;
    let Table {
        collapsed,
        sort,
        instant,
    } = table;
    let collapsed = if instant { None } else { collapsed };
    let score: fn(&crate::history::Stats) -> Option<f64> = match sort {
        "contribution" => |r| (r.cpu.us > 0).then_some(r.cpu.integral),
        "average" => |r| r.cpu.avg(),
        "private" => |r| r.peak.map(|v| v as f64),
        "working" => |r| r.working_peak.map(|v| v as f64),
        "read" => |r| rate(r.bytes[0], r.io_us[0]),
        "write" => |r| rate(r.bytes[1], r.io_us[1]),
        _ => return Err(io::Error::other("Неизвестный порядок сортировки")),
    };
    if collapsed.is_some_and(|ids| ids.len() > 1024 || ids.iter().any(|k| k.len() > 32)) {
        return Err(io::Error::other("Слишком много свёрнутых ветвей"));
    }
    let (first, last) = s.bounds();
    let all: Vec<_> = s
        .view()
        .ticks
        .iter()
        .map(|t| t.frame.seq)
        .filter(|v| (first..=last).contains(v))
        .collect();
    let (from, to) = if let Some(sec) = seconds {
        if !(1..=1200).contains(&sec) {
            return Err(io::Error::other("Недопустимый масштаб"));
        }
        (
            all[all.partition_point(|v| *v < last.saturating_sub(sec))],
            last,
        )
    } else {
        window.unwrap_or((first, last))
    };
    if from < first || to > last || from > to {
        return Err(io::Error::other("Окно вне записи"));
    }
    s.view().interval(from, to)?;
    let (a, b) = selection.unwrap_or((from, to));
    if a < from || b > to || a > b || search.len() > 512 || page > 4096 {
        return Err(io::Error::other(
            "Интервал или фильтр вне допустимых границ",
        ));
    }
    let h = s.view();
    let (left, right) = h.interval(a, b)?;
    let lo = left.frame.start;
    let hi = right.frame.end;
    let (sys, stats) = h.range(lo, hi);
    let groups = crate::groups::summarize(h, &stats, lo, hi);
    let mut prev = None;
    let mut points = vec![];
    let mut diagnostics = Diagnostics::default();
    for t in &h.ticks {
        if (from..=to).contains(&t.frame.seq) {
            let mut sample = point(prev, t);
            if (a..=b).contains(&t.frame.seq) {
                diagnostics.observe(t, &sample)
            }
            sample["elapsed"] =
                json!((t.frame.start - h.ticks.front().unwrap().frame.start) as f64 / 1e6);
            points.push(sample)
        }
        prev = Some(t.as_ref())
    }
    let q = search.to_lowercase();
    let mut current = std::collections::HashMap::new();
    if instant {
        let pos = h.ticks.partition_point(|t| t.frame.seq < b);
        let previous = pos
            .checked_sub(1)
            .map(|i| &h.ticks[i])
            .filter(|t| t.segment == right.segment);
        let before: std::collections::HashMap<_, _> = previous
            .into_iter()
            .flat_map(|t| t.rows.iter().copied())
            .collect();
        for &(key, r) in &right.rows {
            let mut sample = crate::history::Stats::default();
            if let Some([m, w]) = r.mem {
                sample.peak = Some(m);
                sample.working_peak = Some(w)
            }
            if let Some(&old) = before.get(&key)
                && let Some(dt) = span(old.at, r.at)
            {
                if previous.is_some_and(|t| t.frame.cores == right.frame.cores)
                    && let Some(value) = crate::history::cpu(old, r, right.frame.cores)
                {
                    sample.cpu.add(value, dt)
                }
                if let Some((x, y)) = old.io.zip(r.io) {
                    for j in 0..2 {
                        if let Some(delta) = y[j].checked_sub(x[j]) {
                            sample.bytes[j] = delta as f64;
                            sample.io_us[j] = dt;
                        }
                    }
                }
            }
            current.insert(key, sample);
        }
    }
    let mut descendants = std::collections::HashMap::<_, usize>::new();
    for &key in stats.keys() {
        let mut current = key;
        for _ in 1..64 {
            let Some(parent) = h.cards.get(&current).and_then(|c| c.parent_at(hi)) else {
                break;
            };
            *descendants.entry(parent).or_default() += 1;
            current = parent;
        }
    }
    let table_stats = if instant { &current } else { &stats };
    let mut matches: Vec<_> = table_stats
        .iter()
        .filter(|(k, _)| {
            q.is_empty()
                || h.cards[k].name.to_lowercase().contains(&q)
                || k.0.to_string() == q
                || h.label_root(**k, hi)
                    .and_then(|root| h.cards[&root].label.as_ref())
                    .is_some_and(|name| name.to_lowercase().contains(&q))
        })
        .collect();
    matches.sort_by(|x, y| {
        score(y.1)
            .partial_cmp(&score(x.1))
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(x.0.cmp(y.0))
    });
    let ranked: Vec<_> = matches.iter().map(|(key, _)| **key).collect();
    let nodes = match collapsed {
        Some(ids) => tree::ordered(h, hi, &ranked, if q.is_empty() { ids } else { &[] }),
        None => ranked.into_iter().map(tree::Node::leaf).collect(),
    };
    let empty = crate::history::Stats::default();
    let rows:Vec<_>=nodes.iter().skip(200*page).take(200).map(|node|{
        let key=node.key;
        let c=&h.cards[&key];
        let root=h.label_root(key,hi);
        let label=root.and_then(|k|h.cards[&k].label.as_ref());
        let mut chain=Vec::new();
        if let Some(target)=root {
            let mut cursor=key;
            while cursor!=target {
                chain.push(cursor.0);
                cursor=h.cards[&cursor].parent_at(hi).unwrap();
            }
            chain.push(target.0);
            chain.reverse();
        }
        let r=stats.get(&key).unwrap_or(&empty);
        let now=current.get(&key).map(|v|json!({"cpu":v.cpu.avg(),"peak":v.peak,"workingPeak":v.working_peak,"read":rate(v.bytes[0],v.io_us[0]),"write":rate(v.bytes[1],v.io_us[1])}));
        let parent=c.parent_at(hi).and_then(|k|h.cards.get(&k).map(|p|format!("{} · {}",p.name,k.0)));
        let offset=|t:u64|t.saturating_sub(lo) as f64/1e6;
        json!({
            "pid":key.0,"key":tree::id(key),"name":c.name,"parent":parent,"now":now,
            "samples":r.samples,"memorySamples":r.memory_samples,"workingPeak":r.working_peak,
            "readSeconds":r.io_us[0] as f64/1e6,"writeSeconds":r.io_us[1] as f64/1e6,
            "label":label,"manual":c.label.is_some(),"chain":chain,"descendants":descendants.get(&key).copied().unwrap_or_default(),
            "depth":node.depth,"children":node.children,"folded":node.folded,"ancestor":node.ancestor,
            "started":(key.1/10000) as i64-11644473600000,
            "first":r.first_seen.map(offset),"last":r.last_seen.map(offset),
            "cpu":r.cpu.avg(),"seen":r.last_seen.map(|_|r.cpu.us as f64/1e6),
            "peak":r.peak,"read":rate(r.bytes[0],r.io_us[0]),"write":rate(r.bytes[1],r.io_us[1]),
            "state":if r.samples==0 {"вне периода"}else{c.state(r.last_seen,right.frame.start,hi)}
        })
    }).collect();
    Ok(
        json!({"instant":instant,"sort":sort,"diagnostics":diagnostics.report(sys.us),"groups":groups,"timeline":all,"points":points,"rows":rows,"count":nodes.len(),"hits":matches.len(),"tree":collapsed.is_some(),"from":a,"to":b,"duration":(hi-lo) as f64/1e6,"average":sys.avg(),"coverage":sys.coverage(hi-lo),"gaps":right.segment-left.segment,"revision":format!("{:032x}",s.id())}),
    )
}
