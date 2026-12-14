use mnemis::{history::*, win::*};
fn tick(i: u64) -> Frame {
    let start = i * 1_000_000;
    Frame {
        seq: i,
        start,
        end: start + 100,
        utc: 10 * start,
        cores: 4,
        system: Some([10 * i, 0, 5 * i]),
        rows: vec![Raw {
            pid: 1,
            parent: 0,
            name: "task".into(),
            sample: Some((
                7,
                Counters {
                    at: start + 50,
                    cpu: start * 10,
                    mem: Some([start, 0]),
                    io: Some([start, 0]),
                },
            )),
        }],
        ..Default::default()
    }
}
#[test]
fn overview_shares_frames_and_keeps_exact_bounds_after_eviction() {
    let mut h = History::new().unwrap();
    for i in 0..=1200 {
        let mut f = tick(i);
        for pid in 2..=190 {
            let mut r = f.rows[0].clone();
            r.pid = pid;
            f.rows.push(r);
        }
        h.push(f, false)
    }
    let snap = h.overview().unwrap();
    assert_eq!(snap.bounds(), (1, 1200));
    assert!(std::sync::Arc::ptr_eq(&snap.view().ticks[0], &h.ticks[0]));
    let live = mnemis::view::render_window(&snap, None, Some(60), None, "", 0).unwrap();
    assert_eq!(live["timeline"].as_array().unwrap().len(), 1200);
    assert_eq!(live["from"], 1140);
    assert_eq!(live["points"].as_array().unwrap().len(), 61);
    let overview = mnemis::view::render_window(&snap, None, Some(1200), None, "", 0).unwrap();
    assert_eq!(overview["points"].as_array().unwrap().len(), 1200);
    assert!(serde_json::to_vec(&overview).unwrap().len() < mnemis::wire::RESPONSE);
    h.push(tick(2500), false);
    assert_eq!(h.ticks.len(), 1);
    let early =
        mnemis::view::render_window(&snap, Some((1, 61)), None, Some((4, 16)), "", 0).unwrap();
    assert_eq!(early["from"], 4);
    assert_eq!(early["to"], 16);
    assert_eq!(early["points"][0]["seq"], 1);
    assert!(mnemis::view::render_window(&snap, Some((1, 61)), None, Some((4, 62)), "", 0).is_err());
    assert!(snap.view().freeze(1, 1200, None).is_err());
    assert_eq!(snap.view().freeze(4, 16, None).unwrap().bounds(), (4, 16));
}
#[test]
fn tree_keeps_instance_identity_and_ignores_future_links() {
    let mut h = History::new().unwrap();
    for i in 0..=2 {
        let mut f = tick(i);
        let mut child = f.rows[0].clone();
        child.pid = 2;
        child.parent = 1;
        child.name = "child".into();
        child.sample.as_mut().unwrap().0 = 8;
        if i == 0 {
            f.rows.clear()
        }
        if i == 2 {
            f.rows[0].sample.as_mut().unwrap().0 = 9;
            f.rows[0].name = "replacement".into();
        }
        f.rows.push(child);
        h.push(f, false)
    }
    let mut s = h.overview().unwrap();
    s.set_label((1, 7), Some("Project".into())).unwrap();
    let show = |i, q: &str, ids: &[String]| {
        mnemis::view::render_table(&s, None, None, Some((i, i)), q, 0, Some(ids)).unwrap()
    };
    let early = show(0, "", &[]);
    assert_eq!(early["count"], 1);
    assert!(early["rows"][0]["parent"].is_null());
    assert!(early["rows"][0]["label"].is_null());
    let late = show(2, "", &[]);
    assert_eq!(late["count"], 3);
    assert_eq!(late["rows"][2]["key"], "1-9");
    assert!(late["rows"][2]["label"].is_null());
    assert_eq!(late["rows"][1]["label"], "Project");
    assert_eq!(late["rows"][0]["descendants"], 1);
    assert_eq!(show(2, "project", &[])["hits"], 1);
    assert_eq!(late["rows"][0]["key"], "1-7");
    assert!(late["rows"][0]["seen"].is_null());
    assert_eq!(late["rows"][1]["depth"], 1);
    let ids = ["1-7".to_string()];
    assert_eq!(show(2, "", &ids)["count"], 2);
    let search = show(2, "child", &ids);
    assert_eq!(search["hits"], 1);
    assert_eq!(search["rows"][0]["ancestor"], true);
    assert_eq!(search["rows"][1]["key"], "2-8");
    assert_eq!(search["rows"][1]["parent"], "task · 1");
    let old = mnemis::view::process_series(&s, (1, 7), 0, 2).unwrap();
    assert_eq!(old["count"], 1);
    assert_eq!(old["samples"][2]["present"], false);
    let new = mnemis::view::process_series(&s, (1, 9), 0, 2).unwrap();
    assert_eq!(new["count"], 0);
    assert!(new["samples"][2]["cpu"].is_null());
}
#[test]
fn transient_group_marks_composition_change() {
    let mut h = History::new().unwrap();
    for i in 1..=3 {
        let mut f = tick(i);
        if i != 2 {
            f.rows.clear()
        }
        h.push(f, false)
    }
    let mut s = h.overview().unwrap();
    s.set_label((1, 7), Some("Transient".into())).unwrap();
    let v = mnemis::view::render(&s, None, "", 0).unwrap();
    assert_eq!(v["groups"][0]["changed"], true);
    assert!(v["groups"][0]["contribution"].is_null());
}
#[test]
fn groups_use_simultaneous_memory_and_unique_cpu() {
    let mut h = History::new().unwrap();
    for i in 1..=3 {
        let mut f = tick(i);
        for pid in 2..=3 {
            let mut r = f.rows[0].clone();
            r.pid = pid;
            r.parent = pid - 1;
            let counter = r.sample.as_mut().unwrap();
            counter.0 = pid as u64 + 6;
            counter.1.mem = Some([4_000_000 - i * 1_000_000, 0]);
            f.rows.push(r);
        }
        h.push(f, false)
    }
    let mut s = h.overview().unwrap();
    s.set_label((1, 7), Some("Run".into())).unwrap();
    s.set_label((3, 9), Some("Run".into())).unwrap();
    let v = mnemis::view::render(&s, None, "missing", 0).unwrap();
    let g = v["groups"].as_array().unwrap();
    assert_eq!(g.len(), 2);
    assert_eq!(g[0]["members"], 2);
    assert_eq!(g[0]["peak"], 4_000_000);
    assert_eq!(g[1]["members"], 1);
    assert!((g[0]["contribution"].as_f64().unwrap() - 50.).abs() < 0.01);
    assert!((g[1]["contribution"].as_f64().unwrap() - 25.).abs() < 0.01);
}
#[test]
fn io_partial() {
    let mut h = History::new().unwrap();
    for i in [0, 1] {
        let mut f = tick(i);
        let mut r = f.rows[0].clone();
        r.pid = 2;
        if i == 1 {
            r.sample.as_mut().unwrap().1.io = None
        }
        f.rows.push(r);
        h.push(f, false)
    }
    let s = h.freeze(0, 1, None).unwrap();
    let data = mnemis::view::render(&s, None, "", 0).unwrap();
    let p = &data["points"][1];
    assert_eq!(p["partial"], true);
    assert_eq!(p["contributors"], 1);
    assert_eq!(data["diagnostics"]["partialIo"], 1);
    assert_eq!(data["rows"][1]["readSeconds"], 0.0);
    assert!(data["rows"][1]["read"].is_null());
    assert!(p["io"].as_f64().unwrap() > 0.);
}
#[test]
fn sorting_precedes_pagination_and_keeps_unknown_rates_last() {
    use mnemis::view::{Table, render_sorted};
    let mut h = History::new().unwrap();
    for i in 0..=4 {
        let mut f = tick(i);
        for pid in 2..=205u32 {
            if pid == 205 && i < 3 {
                continue;
            }
            let mut r = f.rows[0].clone();
            r.pid = pid;
            let c = &mut r.sample.as_mut().unwrap().1;
            c.cpu = if pid == 205 { i * 30_000_000 } else { 0 };
            c.mem = Some([pid as u64, 300 - pid as u64]);
            c.io = (pid != 2).then_some([i * pid as u64, i * (300 - pid as u64)]);
            f.rows.push(r);
        }
        h.push(f, false)
    }
    let s = h.overview().unwrap();
    let sorted = |sort, page| {
        render_sorted(
            &s,
            None,
            None,
            None,
            "",
            page,
            Table {
                instant: false,
                sort,
                collapsed: None,
            },
        )
    };
    for (sort, pid) in [
        ("contribution", 1),
        ("average", 205),
        ("private", 1),
        ("working", 2),
        ("read", 1),
        ("write", 3),
    ] {
        assert_eq!(sorted(sort, 0).unwrap()["rows"][0]["pid"], pid, "{sort}");
    }
    assert_eq!(sorted("private", 0).unwrap()["rows"][1]["pid"], 205);
    assert_eq!(sorted("read", 1).unwrap()["rows"][4]["pid"], 2);
    assert!(sorted("other", 0).is_err());
}
#[test]
fn point_table_uses_only_end_sample_and_adjacent_deltas() {
    use mnemis::view::{Table, render_sorted};
    let mut h = History::new().unwrap();
    for i in [1, 2, 4] {
        let mut f = tick(i);
        if i == 1 {
            let mut other = f.rows[0].clone();
            other.pid = 99;
            f.rows.push(other);
        } else {
            f.rows[0].sample.as_mut().unwrap().1.mem = None
        }
        h.push(f, false)
    }
    let s = h.overview().unwrap();
    let point = |b| {
        render_sorted(
            &s,
            None,
            None,
            Some((1, b)),
            "",
            0,
            Table {
                instant: true,
                collapsed: None,
                sort: "average",
            },
        )
        .unwrap()
    };
    let v = point(2);
    assert_eq!(v["count"], 1);
    assert_eq!(v["rows"][0]["now"]["cpu"], 25.0);
    assert!(v["rows"][0]["now"]["peak"].is_null());
    assert_eq!(v["rows"][0]["peak"], 1_000_000);
    assert!(point(4)["rows"][0]["now"]["cpu"].is_null());
}
#[test]
fn coverage_excludes_guards_and_separates_missing_counters() {
    let mut h = History::new().unwrap();
    for i in [0, 1, 2, 4, 5] {
        let mut f = tick(i);
        f.ram = Some([100, 300, 10, 20]);
        if i == 1 {
            f.ram = None;
            f.rows[0].sample.as_mut().unwrap().1.mem = None;
        }
        if i == 2 {
            f.rows.push(Raw {
                pid: 8,
                ..Default::default()
            });
            f.incomplete = true;
            f.session_errors = 2;
            f.rows[0].sample.as_mut().unwrap().1.mem = Some([200, 90]);
        }
        h.push(f, false)
    }
    let s = h.overview().unwrap();
    let v = mnemis::view::render(&s, Some((1, 4)), "", 0).unwrap();
    let d = &v["diagnostics"];
    assert_eq!(d["frames"], 3);
    assert_eq!(d["ram"], 2);
    assert_eq!(d["commit"], 2);
    assert_eq!(d["incomplete"], 1);
    assert_eq!(d["unidentified"], 1);
    assert_eq!(d["sessionErrors"], 2);
    assert_eq!(d["io"], 1);
    assert_eq!(v["rows"][0]["memorySamples"], 2);
    assert_eq!(v["rows"][0]["workingPeak"], 90);
    let one = mnemis::view::render(&s, Some((2, 2)), "", 0).unwrap();
    assert_eq!(one["diagnostics"]["io"], 0);
    assert_eq!(one["diagnostics"]["frames"], 1);
    let series = mnemis::view::process_series(&s, (1, 7), 1, 4).unwrap();
    assert_eq!(series["samples"][2]["gap"], true);
    assert!(series["samples"][2]["read"].is_null());
    assert!(series["samples"][0]["private"].is_null());
    assert_eq!(series["samples"][1]["working"], 90);
    assert!(mnemis::view::process_series(&s, (1, 7), 1, 6).is_err());
}
#[test]
fn view_limits_and_gaps() {
    let mut h = History::new().unwrap();
    for i in [0, 1, 2, 4, 5] {
        let mut f = tick(i);
        for p in 2..=205 {
            let mut r = f.rows[0].clone();
            r.pid = p;
            f.rows.push(r)
        }
        h.push(f, false)
    }
    let snap = h.freeze(1, 4, None).unwrap();
    let data = mnemis::view::render(&snap, None, "", 0).unwrap();
    assert_eq!(data["rows"].as_array().unwrap().len(), 200);
    assert_eq!(data["count"], 205);
    assert_eq!(data["points"].as_array().unwrap().len(), 3);
    assert_eq!(data["points"][0]["cpu"], 50.0);
    assert_eq!(data["points"][2]["gap"], true);
    assert!(data["points"][2]["cpu"].is_null());
    assert_eq!(data["rows"][0]["peak"], 4000000);
    let subset = mnemis::view::render(&snap, Some((1, 2)), "205", 0).unwrap();
    assert_eq!(subset["count"], 1);
    assert_eq!(subset["rows"][0]["peak"], 2000000);
    assert!(mnemis::view::render(&snap, Some((0, 2)), "", 0).is_err());
    assert!(mnemis::view::render(&snap, Some((1, 3)), "", 0).is_err());
}
#[test]
fn exact_edges_and_frozen_identity() {
    let mut h = History::new().unwrap();
    for i in 0..5 {
        h.push(tick(i), false)
    }
    let snap = h.freeze(1, 3, None).unwrap();
    let live = h.range(1_000_000, 3_000_100);
    h.push(
        Frame {
            seq: 2000,
            start: 2_000_000_000,
            ..Default::default()
        },
        false,
    );
    assert!(h.cards.is_empty());
    let (sys, rows) = snap.measure();
    let row = &rows[&(1, 7)];
    assert_eq!(row.samples, 3);
    assert_eq!(row.first, Some(1_000_000));
    assert_eq!(row.last, Some(3_000_000));
    assert_eq!(row.cpu.us, 2_000_100);
    assert_eq!(row.bytes, live.1[&(1, 7)].bytes);
    assert_eq!(sys.us, live.0.us);
    assert_eq!(snap.view().cards[&(1, 7)].last, 3_000_050);
}
#[test]
fn marker_rejects_stale_or_future_frames() {
    let mut h = History::new().unwrap();
    for i in 0..=125 {
        h.push(tick(i), false)
    }
    let snap = h.recent(124_000_001).unwrap();
    assert_eq!(snap.bounds(), (5, 123));
    assert_eq!(snap.marker(), Some(124_000_001));
    assert_eq!(snap.view().ticks.back().unwrap().frame.seq, 123);
    assert!(h.recent(300_000_000).is_err());
    assert!(h.freeze(0, 125, Some(125_000_000)).is_err());
}
#[test]
fn missing_bounds_and_gaps() {
    let mut h = History::new().unwrap();
    for i in [1, 2, 4, 5] {
        h.push(tick(i), false)
    }
    assert!(h.freeze(1, 3, None).is_err());
    assert!(h.freeze(4, 2, None).is_err());
    let s = h.freeze(1, 5, None).unwrap();
    assert_eq!(s.view().gaps, 1);
    assert_eq!(s.measure().0.us, 2_000_000);
}
#[test]
fn preserves_earlier_parent_without_later_disappearance() {
    let mut h = History::new().unwrap();
    for i in 0..4 {
        let mut f = tick(i);
        f.rows[0].parent = 2;
        if i == 0 {
            f.rows.push(Raw {
                pid: 2,
                name: "ancestor".into(),
                sample: Some((
                    1,
                    Counters {
                        at: 50,
                        ..Default::default()
                    },
                )),
                ..Default::default()
            })
        }
        if i == 3 {
            f.rows.clear()
        }
        h.push(f, false)
    }
    let s = h.freeze(1, 2, None).unwrap();
    assert_eq!(s.view().cards[&(1, 7)].absent, None);
    assert_eq!(s.view().cards[&(2, 1)].name, "ancestor");
    assert_eq!(s.measure().1.len(), 1)
}
