use mnemis::{history::*, win::*};
use std::collections::HashMap;
const S: u64 = 1_000_000;
#[test]
fn past_state() {
    let mut h = fixture();
    h.push(frame(0, vec![raw(1, 0, 0, 0), raw(2, 2, 1, 0)]), false);
    h.push(frame(1, vec![raw(1, 1, 0, S), raw(2, 2, 1, S)]), false);
    h.push(frame(2, vec![]), false);
    assert_eq!(h.ticks[0].unknown, [1]);
    let c = &h.cards[&(2, 2)];
    assert_eq!(c.parent_at(1), None);
    assert_eq!(c.parent_at(S + 1), Some((1, 1)));
    assert_eq!(c.state(Some(S), S, S + 1), "visible");
    assert_eq!(c.state(Some(S), 2 * S, 2 * S + 1), "disappeared");
}
#[test]
fn memory_after_gap() {
    let mut h = fixture();
    for i in [0, 1, 4] {
        h.push(frame(i, vec![raw(1, 1, 0, i * S)]), false)
    }
    assert_eq!(h.range(0, 4 * S).1[&(1, 1)].continuous_mem, 1);
}
fn sample(at: u64, cpu: u64) -> Counters {
    Counters {
        at,
        cpu,
        mem: Some([10, 8]),
        io: Some([at, 0]),
    }
}
fn raw(pid: u32, born: u64, parent: u32, t: u64) -> Raw {
    Raw {
        pid,
        parent,
        name: "same.exe".into(),
        sample: (born != 0).then_some((born, sample(t, t))),
    }
}
fn frame(i: u64, rows: Vec<Raw>) -> Frame {
    Frame {
        seq: i,
        start: i * S,
        end: i * S + 1,
        cores: 8,
        utc: i * S * 10,
        rows,
        ..Default::default()
    }
}
fn fixture() -> History {
    History::new().unwrap()
}
#[test]
fn c01() {
    assert_eq!(machine([0; 3], [50, 30, 20]), Some(75.));
    assert_eq!(machine([1, 1, 1], [0, 2, 2]), None)
}
#[test]
fn c02() {
    assert_eq!(cpu(sample(0, 0), sample(S, 10 * S), 8), Some(12.5))
}
#[test]
fn c03() {
    let mut h = fixture();
    h.push(frame(1, vec![raw(1, 1, 0, S)]), false);
    let r = &h.range(0, S).1[&(1, 1)];
    assert_eq!(r.cpu.avg(), None);
    assert_eq!(r.first, Some(10));
    for (t, c) in [(0, 2), (S, 0), (3 * S, 10), (S, 81 * S)] {
        assert_eq!(cpu(sample(0, 1), sample(t, c), 8), None)
    }
}
#[test]
fn c04() {
    let mut m = Mean::default();
    m.add(80., S);
    m.add(20., 2 * S);
    assert_eq!(m.avg(), Some(40.))
}
#[test]
fn c05() {
    assert_eq!(
        group_peak([vec![Some(100), Some(10)], vec![Some(10), Some(100)]].into_iter()),
        Some(110)
    )
}
#[test]
fn c06() {
    let mut m = Mean::default();
    m.add(50., 6 * S);
    assert_eq!(m.avg(), Some(50.));
    assert_eq!(m.coverage(10 * S), Some(60.));
    assert!(!m.comparable(10 * S))
}
#[test]
fn c07() {
    assert_eq!(pages(262144, 4096), Some(1 << 30));
    assert_eq!(pct(300, 400), Some(75.));
    assert_eq!(pages(u64::MAX, 4096), None)
}
#[test]
fn c08() {
    assert_eq!(rate(2097152., 2 * S), Some(1.));
    assert_eq!(rate(1., 0), None)
}
#[test]
fn c09() {
    let mut h = fixture();
    h.push(frame(0, vec![raw(42, 1, 0, 0), raw(7, 2, 42, 0)]), false);
    h.push(frame(1, vec![raw(42, 3, 0, S), raw(7, 2, 42, S)]), false);
    let labels = HashMap::from([((42, 1), "A".into())]);
    assert_eq!(h.root((7, 2), &labels), Some((42, 1)));
    assert_eq!(h.root((42, 3), &labels), None);
    assert_eq!(h.range(0, S).1[&(42, 3)].cpu.avg(), None);
    assert_eq!(h.cards[&(42, 1)].absent, Some(S))
}
#[test]
fn c10() {
    let mut h = fixture();
    for i in 0..3 {
        h.push(
            frame(i, vec![raw(1, 1, 0, i * S), raw(2, 2, 0, i * S)]),
            false,
        )
    }
    let r = h.range(0, 2 * S).1;
    assert_eq!(r[&(1, 1)].cpu.integral, r[&(2, 2)].cpu.integral);
    assert!(r[&(1, 1)].cpu.integral > 0.)
}
#[test]
fn c11() {
    let mut h = fixture();
    for (i, (sys, cpu, mem, read)) in [(0, 0, 0, 0), (75, 10, 512, 1), (100, 50, 610, 3)]
        .into_iter()
        .enumerate()
    {
        let t = i as u64 * S;
        let mut r = raw(1, 1, 0, t);
        r.sample = Some((
            1,
            Counters {
                at: t,
                cpu: cpu * S,
                mem: (i > 0).then_some([mem << 20, 0]),
                io: Some([read << 20, 0]),
            },
        ));
        let mut f = frame(i as u64, vec![r]);
        f.system = Some([100 * i as u64, 0, sys]);
        h.push(f, false)
    }
    let (m, rows) = h.range(0, 2 * S);
    let r = &rows[&(1, 1)];
    assert_eq!(m.avg(), Some(50.));
    assert_eq!(r.cpu.avg(), Some(31.25));
    assert_eq!(r.bytes[0], 3145728.);
    assert_eq!(r.last.unwrap() - r.first.unwrap(), 98 << 20);
    assert_eq!(h.ticks.back().unwrap().frame.start, 2 * S)
}
#[test]
fn c12() {
    assert_eq!(86 * S - capture_start(86 * S, 0), 86 * S);
    assert_eq!(capture_start(200 * S, 10 * S), 80 * S)
}
#[test]
fn unknown_parents() {
    let mut h = fixture();
    h.push(
        frame(
            0,
            vec![
                raw(1, 1, 99, 0),
                raw(2, 0, 0, 0),
                raw(3, 3, 2, 0),
                raw(4, 4, 4, 0),
                raw(5, 5, 6, 0),
                raw(6, 5, 0, 0),
                raw(7, 1, 5, 0),
            ],
        ),
        false,
    );
    assert_eq!(h.cards.len(), 6);
    assert!(h.cards.values().all(|c| c.parent.is_none()))
}
#[test]
fn shared_server_and_detached() {
    let mut h = fixture();
    h.push(
        frame(
            0,
            vec![
                raw(1, 1, 0, 0),
                raw(2, 2, 0, 0),
                raw(3, 3, 2, 0),
                raw(4, 4, 99, 0),
            ],
        ),
        false,
    );
    let labels = HashMap::from([((1, 1), "client".into())]);
    for k in [(3, 3), (4, 4)] {
        assert_eq!(h.root(k, &labels), None)
    }
}
#[test]
fn gap_and_clock() {
    let mut h = fixture();
    for i in [0, 1, 3, 4] {
        let mut f = frame(i, vec![raw(1, 1, 0, i * S)]);
        if i >= 1 {
            f.utc += 60 * S * 10
        }
        h.push(f, i == 4)
    }
    assert_eq!((h.jumps, h.gaps), (1, 2));
    let r = h.range(S / 2, 4 * S).1;
    assert_eq!(r[&(1, 1)].cpu.us, S / 2);
    assert_eq!(r[&(1, 1)].bytes[0], 500000.)
}
#[test]
fn partial_and_eviction() {
    let mut h = fixture();
    h.push(frame(0, vec![raw(1, 1, 0, 0), raw(2, 2, 1, 0)]), false);
    let mut f = frame(1, vec![]);
    f.incomplete = true;
    h.push(f, false);
    assert_eq!(h.cards[&(1, 1)].absent, None);
    h.push(frame(1201, vec![raw(2, 2, 1, 1201 * S)]), false);
    assert_eq!(h.ticks.len(), 1);
    assert!(h.cards.contains_key(&(1, 1)));
    h.push(frame(2500, vec![]), false);
    assert!(h.cards.is_empty())
}
