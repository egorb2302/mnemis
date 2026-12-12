use mnemis::{history::*, win::*};
use std::{collections::HashMap, fs::read_to_string, io};
fn main() -> io::Result<()> {
    let dir = std::env::args().nth(1).expect("score <run folder>");
    let blind = std::env::args().nth(2).as_deref() == Some("--unlabelled");
    println!(
        "mode={}",
        if blind {
            "observed parents only"
        } else {
            "explicit roots"
        }
    );
    let mut frames = std::collections::BTreeMap::new();
    let mut measurements = vec![];
    for line in read_to_string(format!("{dir}/bench.txt"))?.lines() {
        let Ok(v) = line
            .split_whitespace()
            .map(str::parse::<u64>)
            .collect::<Result<Vec<_>, _>>()
        else {
            continue;
        };
        if v.len() == 15 {
            frames.insert(
                v[0],
                Frame {
                    seq: v[0],
                    start: v[1],
                    end: v[1] + v[2],
                    utc: v[14],
                    cores: v[13] as u32,
                    incomplete: v[9] != 0,
                    ..Default::default()
                },
            );
            measurements.push(v);
        }
    }
    if measurements.len() < 2 {
        return Err(io::Error::other("insufficient measurements"));
    }
    let first = &measurements[0];
    let last = measurements.last().unwrap();
    println!(
        "seconds={:.2} ticks={}/{} unknown={} incomplete={}",
        (last[1] - first[1]) as f64 / 1e6,
        measurements.len(),
        last[0] + 1,
        measurements.iter().map(|v| v[5]).sum::<u64>(),
        measurements.iter().map(|v| v[9]).sum::<u64>()
    );
    let summary = |name: &str, mut x: Vec<f64>| {
        x.sort_by(f64::total_cmp);
        let n = x.len();
        if n > 0 {
            println!(
                "{name} min={:.3} mean={:.3} p50={:.3} p95={:.3} max={:.3}",
                x[0],
                x.iter().sum::<f64>() / n as f64,
                x[(n - 1) / 2],
                x[(95 * n).div_ceil(100) - 1],
                x[n - 1]
            )
        }
    };
    for (i, unit, name) in [
        (2, 1000., "scan_ms"),
        (3, 1000., "open_ms"),
        (4, 1., "rows"),
        (10, 1., "handles"),
        (11, 1048576., "private_MiB"),
    ] {
        summary(
            name,
            measurements.iter().map(|v| v[i] as f64 / unit).collect(),
        )
    }
    summary(
        "cpu_pct",
        measurements
            .windows(2)
            .filter_map(|p| {
                pct(
                    p[1][12].checked_sub(p[0][12])?,
                    (p[1][1] - p[0][1]) * 10 * p[1][13],
                )
            })
            .collect(),
    );
    for line in read_to_string(format!("{dir}/observed.txt"))?.lines() {
        let v: Vec<u64> = line
            .split_whitespace()
            .map(|n| n.parse().unwrap())
            .collect();
        frames.get_mut(&v[0]).unwrap().rows.push(Raw {
            pid: v[3] as u32,
            parent: v[5] as u32,
            name: "load.exe".into(),
            sample: Some((
                v[4],
                Counters {
                    at: v[6],
                    cpu: v[7],
                    mem: (v[8] != u64::MAX).then_some([v[8], 0]),
                    io: (!v[9..].contains(&u64::MAX)).then_some([v[9], v[10]]),
                },
            )),
        });
    }
    let mut h = History::new()?;
    for f in frames.into_values() {
        h.push(f, false)
    }
    let truth = read_to_string(format!("{dir}/truth.txt"))?;
    let mut labels = HashMap::new();
    let mut leaves = Vec::new();
    let mut end = HashMap::new();
    let mut suite = None;
    for l in truth.lines() {
        let v: Vec<_> = l.split_whitespace().collect();
        let k: Key = (v[1].parse().unwrap(), v[2].parse().unwrap());
        match v[3] {
            "suite" => suite = Some(k),
            "root" => {
                labels.insert(k, format!("{}{}", v[4], v[5]));
            }
            "leaf" => leaves.push((k, v[4], v[5], v[6], v[7], v[0].parse::<u64>().unwrap())),
            "end" => {
                end.insert(k, v[0].parse::<u64>().unwrap());
            }
            _ => panic!(),
        }
    }
    let mut short = std::collections::BTreeMap::new();
    let mut correct = 0;
    let mut wrong = 0;
    let mut detected = 0;
    let mut observed = 0;
    let mut passed = [true; 10];
    let mut counts = [0; 10];
    let mut both = Vec::new();
    let to_us = |time: u64| {
        let f = h
            .ticks
            .iter()
            .min_by_key(|t| t.frame.utc.abs_diff(time))
            .unwrap();
        (f.frame.start as i128 + (time as i128 - f.frame.utc as i128) / 10).max(0) as u64
    };
    for (key, case, project, task, duration, start) in leaves {
        let card = h.cards.get(&key);
        if case == "short" {
            let v = short
                .entry(duration.parse::<u32>().unwrap())
                .or_insert([0; 4]);
            v[0] += 1;
            if let Some(c) = card {
                v[1] += 1;
                if c.parent == suite {
                    v[2] += 1
                } else if c.parent.is_some() {
                    v[3] += 1
                }
            }
            continue;
        }
        let expected = format!("{case}{project}");
        let direct = card.and_then(|c| c.parent);
        let predicted = if blind { direct } else { h.root(key, &labels) };
        let label = predicted.and_then(|p| labels.get(&p)).map(String::as_str);
        detected += card.is_some() as usize;
        observed += direct.is_some() as usize;
        correct += (label == Some(&expected)) as usize;
        wrong += (predicted.is_some() && label != Some(&expected)) as usize;
        let together = h
            .ticks
            .iter()
            .filter(|t| {
                t.rows.iter().any(|r| r.0 == key) && t.rows.iter().any(|r| Some(r.0) == direct)
            })
            .count();
        let idx = case.trim_end_matches('b').parse::<usize>().unwrap() - 1;
        counts[idx] += 1;
        let lo = to_us(start);
        let hi = to_us(end[&key]);
        if case == "6" {
            both.push((project, key, lo, hi));
        }
        let ranges = if case == "5" {
            vec![(lo, lo + 6_000_000), (lo + 6_000_000, hi)]
        } else {
            vec![(lo, hi)]
        };
        for (part, (a, b)) in ranges.into_iter().enumerate() {
            let (_, rows) = h.range(a, b);
            let r = rows.get(&key);
            let avg = r.and_then(|s| s.cpu.avg());
            let growth = r.and_then(|s| Some((s.last? as i64 - s.first? as i64) as f64 / 1048576.));
            let write = r.filter(|s| s.io_us[1] > 0).map(|s| s.bytes[1] / 1048576.);
            let active = match task {
                "first" if case == "5" => part == 0,
                "second" => part == 1,
                "cpu" | "orphan" | "first" => true,
                _ => false,
            };
            let cores = h.ticks.front().unwrap().frame.cores;
            let ok = label == Some(&expected)
                && (case != "4"
                    || project != "A"
                    || direct
                        .and_then(|k| h.cards[&k].absent)
                        .is_some_and(|t| t < card.unwrap().last))
                && (case != "2" || project != "B" || card.is_some_and(|c| c.absent.is_some()))
                && together >= 3
                && avg.is_some_and(|v| {
                    if active {
                        v * cores as f64
                            > if case == "6" && task == "first" {
                                25.
                            } else {
                                55.
                            }
                    } else {
                        v * (cores as f64) < 25.
                    }
                })
                && (task != "memory" || growth.is_some_and(|v| v > 16.))
                && (task != "write" || write.is_some_and(|v| v > 2.));
            passed[idx] &= ok;
            println!(
                "{expected} {task} part={} root={} joint={together} cpu={avg:.2?} cpu_pct_s={:.2?} private_delta_MiB={growth:.2?} write_MiB={write:.2?} ok={ok}",
                part + 1,
                if blind {
                    if direct.is_some() { "observed" } else { "?" }
                } else {
                    label.unwrap_or("?")
                },
                r.map(|s| s.cpu.integral / 1e6)
            );
        }
    }
    both.sort_by_key(|r| r.0);
    if let [a, b] = both.as_slice() {
        let (_, stats) = h.range(a.2.max(b.2), a.3.min(b.3));
        passed[5] &= stats
            .get(&a.1)
            .zip(stats.get(&b.1))
            .is_some_and(|(x, y)| x.cpu.integral > y.cpu.integral && y.cpu.integral > 0.);
    } else {
        passed[5] = false
    }
    println!(
        "matrix checks {}/10 detected={detected} observed_edges={observed} correct_assignments={correct} wrong_assignments={wrong}",
        (0..10)
            .filter(|&i| passed[i] && counts[i] == if i == 9 { 4 } else { 2 })
            .count()
    );
    for (ms, [total, seen, good, bad]) in short {
        println!(
            "{ms} ms seen={seen}/{total} linked={good}/{total} wrong={bad}/{}",
            good + bad
        )
    }
    Ok(())
}
