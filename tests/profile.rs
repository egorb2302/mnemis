use mnemis::{
    history::History,
    library::Library,
    view,
    win::{Counters, Frame, Raw},
};
use mnemis::{
    recorder::Recorder,
    win::{handles, own, uuid},
};
use std::{
    thread::sleep,
    time::{Duration, Instant},
};

fn generate(h: &mut History, i: u64, count: u32) {
    let start = i * 1_000_000;
    let rows = (1..=count)
        .map(|pid| Raw {
            pid,
            parent: 0,
            name: format!("fixture-{pid}"),
            sample: Some((
                pid as u64,
                Counters {
                    at: start + 50,
                    cpu: i * 100_000,
                    mem: Some([10 << 20, 2 << 20]),
                    io: Some([i * 1024, i * 32]),
                },
            )),
        })
        .collect();
    h.push(
        Frame {
            seq: i,
            start,
            end: start + 100,
            utc: 133800000000000000 + 10 * start,
            cores: 8,
            system: Some([i * 10, i * 10, i * 5]),
            ram: Some([1 << 30, 16 << 30, 2 << 30, 20 << 30]),
            rows,
            ..Default::default()
        },
        false,
    )
}
#[test]
#[ignore = "Accelerated synthetic load and storage timings"]
fn profile_synthetic() {
    let mut h = History::new().unwrap();
    for i in 0..28_800 {
        generate(&mut h, i, 150)
    }
    assert_eq!(h.cards.len(), 150);
    assert_eq!(h.ticks.len(), 1200);
    let s = h.overview().unwrap();
    let (a, b) = s.bounds();
    let mut render = vec![];
    let mut sizes = vec![];
    for i in 0..50 {
        let start = Instant::now();
        let v = view::render(&s, Some((a + i * 10, b - i * 7)), "", 0).unwrap();
        let buf = serde_json::to_vec(&v).unwrap();
        render.push(start.elapsed().as_micros() as u64);
        sizes.push(buf.len() as u64);
        assert!(buf.len() < mnemis::wire::RESPONSE);
    }
    let dir = std::env::temp_dir().join(format!("mnemis-profile-{:032x}", uuid().unwrap()));
    let mut writes = vec![];
    let mut freeze = vec![];
    for i in 0..20 {
        let start = Instant::now();
        let frozen = h.freeze(b - i - 120, b - i, None).unwrap();
        freeze.push(start.elapsed().as_micros() as u64);
        let start = Instant::now();
        let receipt = Library::open(&dir)
            .unwrap()
            .save(&frozen, "Fixture")
            .unwrap();
        writes.push(start.elapsed().as_micros() as u64);
        assert_eq!(
            Library::open(&dir)
                .unwrap()
                .load(&receipt.id)
                .unwrap()
                .bounds(),
            frozen.bounds()
        );
    }
    assert_eq!(Library::open(&dir).unwrap().list().unwrap().len(), 20);
    std::fs::remove_file(dir.join("history.sqlite3")).unwrap();
    std::fs::remove_dir(dir).unwrap();
    for i in 28800..30300 {
        generate(&mut h, i, 500)
    }
    assert!(h.ticks.len() < 1200);
    assert_eq!(s.bounds(), (a, b));
    let heavy = h.overview().unwrap();
    let output = serde_json::to_vec(&view::render(&heavy, None, "", 0).unwrap()).unwrap();
    assert!(output.len() < mnemis::wire::RESPONSE);
    println!(
        "render_us={:?} payload_bytes={:?} freeze_us={:?} write_us={:?} heavy_frames={} heavy_payload={}",
        percentiles(render),
        percentiles(sizes),
        percentiles(freeze),
        percentiles(writes),
        h.ticks.len(),
        output.len()
    )
}

fn percentiles(mut data: Vec<u64>) -> [u64; 3] {
    data.sort_unstable();
    [50, 95, 100].map(|p| data[(data.len() * p).div_ceil(100) - 1])
}
#[test]
#[ignore = "Synthetic Process Watch engine overhead comparison"]
fn profile_watch_overhead() {
    use mnemis::watch::{Config, Engine, Rule};
    fn make_rules(count: u32) -> Vec<Rule> {
        (1..=count)
            .map(|n| Rule {
                id: format!("{:032x}", n),
                revision: 1,
                version: 1,
                title: format!("Rule {n}"),
                enabled: true,
                target_kind: "basename".into(),
                target_name: format!("fixture-{n}"),
                target_session: String::new(),
                scope: "instance".into(),
                condition: "memory".into(),
                threshold: Some(1000),
                duration_s: 5,
                before_s: 30,
                after_s: 10,
                cooldown_min: 5,
                notify: false,
            })
            .collect()
    }
    for processes in [150u32, 500] {
        for rules in [0u32, 5, 20] {
            let mut h = History::new().unwrap();
            for i in 0..=90u64 {
                generate(&mut h, i, processes);
            }
            let mut engine = Engine::new("a".repeat(32));
            engine.configure(
                Config {
                    enabled: rules > 0,
                    rules: make_rules(rules),
                    degraded: false,
                },
                0,
            );
            let mut samples = vec![];
            let mut captures = 0usize;
            let mut partial = History::new().unwrap();
            partial.id = h.id;
            for i in 0..h.ticks.len() {
                partial.ticks.push_back(h.ticks[i].clone());
                partial.cards = h.cards.clone();
                let start = Instant::now();
                captures += engine.step(&partial).len();
                samples.push(start.elapsed().as_nanos() as u64);
            }
            let units: usize = engine.statuses(90_000_000).as_object().map_or(0, |_| {
                (1..=rules)
                    .filter_map(|n| {
                        engine.statuses(90_000_000)["statuses"]
                            .get(format!("{:032x}", n).as_str())
                            .map(|_| 1usize)
                    })
                    .sum()
            });
            println!(
                "processes={processes} rules={rules} step_ns={:?} captures={captures} status_entries={units} bounded_state_limit={}",
                percentiles(samples),
                mnemis::watch::MAX_INSTANCES
            );
            assert_eq!(captures, 0);
        }
    }
}
#[test]
#[ignore = "Live recorder profiling without writing process data"]
fn profile_recorder() {
    let seconds = std::env::var("MNEMIS_PROFILE_SECONDS")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(1800);
    assert!((60..=28800).contains(&seconds));
    let r = Recorder::start(
        std::env::temp_dir().join(format!("unused-{}", uuid().unwrap())),
        false,
    )
    .unwrap();
    let start = Instant::now();
    let mut previous = (start, own().1);
    let mut samples = vec![];
    let mut cpu = vec![];
    let mut memory = vec![];
    let mut scans = vec![];
    let mut descriptors = vec![];
    let mut errors = [0usize; 4];
    let mut last = None;
    for i in 1..=seconds {
        sleep(Duration::from_secs(i as u64).saturating_sub(start.elapsed()));
        let now = Instant::now();
        let value = own().1;
        let s = r.overview().unwrap();
        let t = s.view().ticks.back().unwrap();
        let f = &t.frame;
        if f.cores > 0 && now > previous.0 {
            cpu.push(
                ((value - previous.1) as f64
                    / now.duration_since(previous.0).as_secs_f64()
                    / f.cores as f64) as u64,
            );
        }
        previous = (now, value);
        descriptors.push(handles().unwrap());
        for tick in s
            .view()
            .ticks
            .iter()
            .rev()
            .take_while(|t| last.is_none_or(|n| t.frame.seq > n))
        {
            samples.push((tick.rows.len() + tick.unknown.len()) as u64);
            scans.push(tick.frame.end - tick.frame.start);
            errors[0] += tick.unknown.len();
            errors[1] += tick.rows.iter().filter(|(_, r)| r.mem.is_none()).count();
            errors[2] += tick.rows.iter().filter(|(_, r)| r.io.is_none()).count();
            errors[3] += tick.frame.incomplete as usize;
            if let Some(bytes) = tick
                .rows
                .iter()
                .find(|(k, _)| k.0 == std::process::id())
                .and_then(|(_, r)| r.mem)
            {
                memory.push(bytes[0] >> 10)
            }
        }
        last = Some(f.seq);
    }
    let avg = (!cpu.is_empty())
        .then(|| cpu.iter().map(|n| *n as f64).sum::<f64>() / cpu.len() as f64 / 100000.);
    println!(
        "unavailable_cpu={} unavailable_private={}",
        seconds - cpu.len(),
        samples.len() - memory.len()
    );
    println!(
        "seconds={seconds} frames={} mean_rows={} errors={errors:?} cpu_pct={avg:?} cpu_units_1e-5pct={:?} scan_us={:?} private_kib={:?} handles={:?}..{:?}",
        samples.len(),
        samples.iter().sum::<u64>() / samples.len() as u64,
        (!cpu.is_empty()).then(|| percentiles(cpu)),
        percentiles(scans),
        (!memory.is_empty()).then(|| percentiles(memory)),
        descriptors.iter().min(),
        descriptors.iter().max()
    );
}
