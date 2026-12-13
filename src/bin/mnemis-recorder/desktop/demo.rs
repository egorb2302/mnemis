use mnemis::{
    history::History,
    snapshot::Snapshot,
    win::{Counters, Frame, Raw},
};
use std::io;

pub fn example() -> io::Result<Snapshot> {
    let mut h = History::new()?;
    let epoch = 133800000000000000;
    let mut idle = 0;
    let mut work = [0; 3];
    for seq in 0..=60u64 {
        let start = seq * 1_000_000;
        let busy = (16..=32).contains(&seq);
        let load = if busy { 96 + seq % 4 } else { 14 + seq % 7 };
        idle += (100 - load) * 400_000;
        let mut f = Frame {
            seq,
            start,
            end: start + 1000,
            utc: epoch + 10 * start,
            offset: Some(0),
            cores: 4,
            system: Some([seq * 40_000_000, 0, idle]),
            ram: Some([
                (if busy { 3 } else { 7 }) << 30,
                16 << 30,
                10 << 30,
                24 << 30,
            ]),
            ..Default::default()
        };
        for (i, (pid, parent, name)) in [
            (4100, 0, "runner.exe"),
            (4101, 4100, "worker.exe"),
            (5200, 0, "runner.exe"),
        ]
        .into_iter()
        .enumerate()
        {
            if i < 2 && seq > 32 {
                continue;
            }
            work[i] += match i {
                0 => 3,
                1 if busy => 81,
                1 => 2,
                _ => 5,
            } * 400_000;
            let bytes = if i == 1 && busy {
                1800
            } else {
                100 + i as u64 * 40
            };
            f.rows.push(Raw {
                pid,
                parent,
                name: name.into(),
                sample: Some((
                    epoch - 100000000 + i as u64 * 10000000,
                    Counters {
                        at: start + 500,
                        cpu: work[i],
                        mem: Some([bytes << 20, bytes << 19]),
                        io: Some([seq * 1048576, seq * 262144]),
                    },
                )),
            });
        }
        h.push(f, false)
    }
    let mut s = h.overview()?;
    s.set_label((4100, epoch - 100000000), Some("Сборка".into()))?;
    s.set_label((5200, epoch - 80000000), Some("Предпросмотр".into()))?;
    Ok(s)
}
