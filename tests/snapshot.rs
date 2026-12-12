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
    assert!(p["io"].as_f64().unwrap() > 0.);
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
