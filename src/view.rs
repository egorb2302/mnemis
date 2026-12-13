use crate::{
    history::{Tick, machine, pct, rate, span},
    snapshot::Snapshot,
};
use serde_json::{Value, json};
use std::io;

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
    let mut prev = None;
    let mut points = vec![];
    for t in &h.ticks {
        if (from..=to).contains(&t.frame.seq) {
            points.push(point(prev, t))
        }
        prev = Some(t.as_ref())
    }
    let q = search.to_lowercase();
    let mut matches: Vec<_> = stats
        .iter()
        .filter(|(k, _)| {
            q.is_empty() || h.cards[k].name.to_lowercase().contains(&q) || k.0.to_string() == q
        })
        .collect();
    matches.sort_by(|x, y| {
        y.1.cpu
            .integral
            .total_cmp(&x.1.cpu.integral)
            .then(x.0.cmp(y.0))
    });
    let rows:Vec<_>=matches.iter().skip(200*page).take(200).map(|(key,r)|{
 let c=&h.cards[key];let parent=c.parent_at(hi).and_then(|k|h.cards.get(&k).map(|p|format!("{} · {}",p.name,k.0)));
 json!({"pid":key.0,"key":format!("{}-{}",key.0,key.1),"name":c.name,"parent":parent,"cpu":r.cpu.avg(),"seen":r.cpu.us as f64/1e6,"peak":r.peak,"read":rate(r.bytes[0],r.io_us[0]),"write":rate(r.bytes[1],r.io_us[1]),"state":c.state(r.last_seen,right.frame.start,hi)})
 }).collect();
    Ok(
        json!({"timeline":all,"points":points,"rows":rows,"count":matches.len(),"from":a,"to":b,"duration":(hi-lo) as f64/1e6,"average":sys.avg(),"coverage":sys.coverage(hi-lo),"gaps":right.segment-left.segment,"revision":format!("{:032x}",s.id())}),
    )
}
