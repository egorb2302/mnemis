use crate::{
    history::{History, machine},
    library::Library,
    snapshot::Snapshot,
};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex, mpsc},
    thread,
};
pub fn names(bits: u8) -> String {
    ["CPU", "RAM", "Commit"]
        .iter()
        .enumerate()
        .filter(|(i, _)| bits & (1 << i) != 0)
        .map(|(_, n)| *n)
        .collect::<Vec<_>>()
        .join(", ")
}
#[derive(Default)]
struct Detector {
    high: [Option<u64>; 3],
    low: [Option<u64>; 3],
    active: u8,
    reasons: u8,
}
impl Detector {
    fn step(
        &mut self,
        prev: u64,
        now: u64,
        cpu: Option<f64>,
        ram: Option<[u64; 4]>,
    ) -> Option<u64> {
        let mem = ram.filter(|m| m[1] > 0);
        let commit = ram.and_then(|m| crate::history::pct(m[2], m[3]));
        let rules = [
            cpu.map(|c| (c >= 95., c < 85.)),
            mem.map(|[free, total, ..]| {
                (
                    free < 1 << 30 && (free as f64) < total as f64 * 0.05,
                    free > 1536 << 20 || free as f64 > total as f64 * 0.08,
                )
            }),
            commit.map(|c| (c >= 95., c < 90.)),
        ];
        let before = self.active;
        let mut start = now;
        for (i, rule) in rules.into_iter().enumerate() {
            let (high, low) = rule.unwrap_or_default();
            if !high {
                self.high[i] = None
            }
            if !low {
                self.low[i] = None
            }
            if high {
                let t = *self.high[i].get_or_insert(if i == 0 { prev } else { now });
                if now - t >= if i == 0 { 10_000_000 } else { 15_000_000 } {
                    self.active |= 1 << i;
                    self.reasons |= 1 << i;
                    start = start.min(t);
                }
            }
            if low
                && now - *self.low[i].get_or_insert(if i == 0 { prev } else { now }) >= 10_000_000
            {
                self.active &= !(1 << i)
            }
        }
        (before == 0 && self.active != 0).then_some(start)
    }
}
enum Job {
    Save(Box<Snapshot>, u8),
    Update(u128, u8, bool),
}
#[derive(Default)]
struct Status {
    saved: u64,
    suppressed: u64,
    last: String,
    last_code: String,
    pending: usize,
}
pub struct Auto {
    pub enabled: bool,
    pub since: u64,
    detector: Detector,
    current: Option<u128>,
    status: Arc<Mutex<Status>>,
    tx: Option<mpsc::SyncSender<Job>>,
    worker: Option<thread::JoinHandle<()>>,
}
impl Auto {
    pub fn new(dir: PathBuf) -> std::io::Result<Self> {
        let (tx, rx) = mpsc::sync_channel(6);
        let status = Arc::new(Mutex::new(Status::default()));
        let log = status.clone();
        let worker = thread::Builder::new()
            .name("mnemis-auto".into())
            .spawn(move || {
                for job in rx {
                    let save = matches!(job, Job::Save(..));
                    let result = Library::open(&dir).and_then(|mut db| match job {
                        Job::Save(s, b) => db.save_auto(&s, b).map(|_| names(b)),
                        Job::Update(id, b, gap) => db
                            .update_auto(&format!("{id:032x}"), b, gap)
                            .map(|_| names(b)),
                    });
                    let mut status = log.lock().unwrap();
                    status.pending -= 1;
                    match result {
                        Ok(reason) => {
                            if save {
                                status.saved += 1;
                                status.last = format!("Saved · {reason}");
                                status.last_code = "SAVED".into();
                            } else if status.last_code.is_empty() {
                                status.last_code = "UPDATED".into();
                            }
                        }
                        Err(e) => {
                            status.suppressed += 1;
                            if e.to_string() == "Automatic snapshot limit" {
                                status.last = "Suppressed by limit".into();
                                status.last_code = "LIMIT".into();
                            } else if e.to_string().contains("Queue is full")
                                || e.to_string().contains("Library limit")
                            {
                                status.last = format!("Suppressed · {e}");
                                status.last_code = "STORE_FULL".into();
                            } else {
                                status.last = "Automatic snapshot write error".into();
                                status.last_code = "WRITE_ERROR".into();
                            }
                        }
                    }
                }
            })?;
        Ok(Self {
            enabled: false,
            since: 0,
            detector: Detector::default(),
            current: None,
            status,
            tx: Some(tx),
            worker: Some(worker),
        })
    }
    fn submit(&self, job: Option<Job>) -> bool {
        let mut st = self.status.lock().unwrap();
        if job.is_some_and(|j| self.tx.as_ref().unwrap().try_send(j).is_ok()) {
            st.pending += 1;
            true
        } else {
            st.suppressed += 1;
            st.last = "Not enough room in the automatic snapshot buffer".into();
            st.last_code = "QUEUE_FULL".into();
            false
        }
    }
    pub fn reset(&mut self) {
        if let Some(id) = self.current.take() {
            self.submit(Some(Job::Update(id, self.detector.reasons, true)));
        }
        self.detector = Detector::default();
    }
    pub fn observe(&mut self, h: &History) -> bool {
        if !self.enabled {
            return false;
        }
        let mut ticks = h.ticks.iter().rev();
        let Some(b) = ticks.next() else {
            return false;
        };
        if b.frame.start < self.since {
            return false;
        }
        let prev = ticks
            .next()
            .filter(|a| a.segment == b.segment && a.frame.start >= self.since);
        if prev.is_none() {
            self.reset()
        }
        let f = &b.frame;
        let cpu = prev
            .filter(|a| a.frame.cores == f.cores && f.cores > 0)
            .and_then(|a| a.frame.system.zip(f.system))
            .and_then(|(a, b)| machine(a, b));
        let old = self.detector.reasons;
        let start =
            self.detector
                .step(prev.map_or(f.start, |p| p.frame.start), f.start, cpu, f.ram);
        if let Some(begin) = start {
            let first = h
                .ticks
                .iter()
                .find(|t| t.frame.start >= begin.saturating_sub(60_000_000).max(self.since))
                .unwrap();
            let shot = h
                .freeze(first.frame.seq, f.seq, Some(f.end))
                .ok()
                .map(|mut s| {
                    s.data.ticks.retain(|t| t.frame.start >= self.since);
                    s
                });
            let id = shot.as_ref().map(Snapshot::id);
            if self.submit(shot.map(|s| Job::Save(Box::new(s), self.detector.reasons))) {
                self.current = id;
                return true;
            }
        } else if self.detector.active == 0 {
            self.current = None;
            self.detector.reasons = 0;
        } else if old != self.detector.reasons
            && let Some(id) = self.current
        {
            self.submit(Some(Job::Update(id, self.detector.reasons, false)));
        }
        false
    }
    pub fn saved(&self) -> u64 {
        self.status.lock().unwrap().saved
    }
    pub fn status(&self) -> serde_json::Value {
        let s = self.status.lock().unwrap();
        serde_json::json!({"enabled":self.enabled,"saved":s.saved,"pending":s.pending,"suppressed":s.suppressed,"last":s.last,"lastCode":s.last_code,"active":names(self.detector.active)})
    }
}
impl Drop for Auto {
    fn drop(&mut self) {
        self.tx.take();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sustained_load_resets_across_gaps_and_keeps_reasons() {
        use crate::win::{Frame, uuid};
        let root = std::env::temp_dir().join(format!("mnemis-auto-{:x}", uuid().unwrap()));
        let mut h = History::new().unwrap();
        let mut auto = Auto::new(root.clone()).unwrap();
        auto.enabled = true;
        auto.since = 4_000_000;
        for i in 0..=37 {
            h.push(
                Frame {
                    seq: i,
                    start: i * 1_000_000,
                    end: i * 1_000_000 + 100,
                    utc: 10_000_000 * i,
                    cores: 4,
                    system: Some([i * 100, 0, 0]),
                    ram: Some([2 << 30, 16 << 30, 97, 100]),
                    ..Default::default()
                },
                i == 9 || i == 36,
            );
            auto.observe(&h);
            if i < 19 {
                assert!(auto.current.is_none());
            }
            if i == 19 {
                assert!(auto.current.is_some());
            }
        }
        drop(auto);
        let db = Library::open(&root).unwrap();
        let entries = db.list().unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].to, 19);
        assert_eq!(
            db.load(&entries[0].id)
                .unwrap()
                .view()
                .ticks
                .front()
                .unwrap()
                .frame
                .seq,
            4
        );
        assert_eq!(
            db.auto_info(&entries[0].id).unwrap(),
            Some((5, true, false))
        );
        drop(db);
        std::fs::remove_file(root.join("history.sqlite3")).unwrap();
        std::fs::remove_dir(root).unwrap();
    }
    #[test]
    fn automatic_capture_stays_off_until_opt_in_and_reports_suppression_codes() {
        use crate::win::{Frame, uuid};
        let root = std::env::temp_dir().join(format!("mnemis-off-{:x}", uuid().unwrap()));
        let mut h = History::new().unwrap();
        let mut auto = Auto::new(root.clone()).unwrap();
        for i in 0..=20u64 {
            h.push(
                Frame {
                    seq: i,
                    start: i * 1_000_000,
                    end: i * 1_000_000 + 100,
                    utc: 10_000_000 * i,
                    cores: 4,
                    system: Some([i * 100, 0, 0]),
                    ram: Some([2 << 30, 16 << 30, 90, 100]),
                    ..Default::default()
                },
                false,
            );
            auto.observe(&h);
        }
        assert!(auto.current.is_none());
        assert_eq!(auto.saved(), 0);
        assert_eq!(auto.status()["enabled"], false);
        drop(auto);
        assert!(!root.exists());
    }
    #[test]
    fn gap_resets_the_threshold_and_combined_reasons_are_kept() {
        use crate::win::{Frame, uuid};
        let gap_root = std::env::temp_dir().join(format!("mnemis-gap-{:x}", uuid().unwrap()));
        let mut gap_history = History::new().unwrap();
        let mut gap_auto = Auto::new(gap_root.clone()).unwrap();
        gap_auto.enabled = true;
        gap_auto.since = 0;
        for i in 0..=19u64 {
            let frame = Frame {
                seq: i,
                start: i * 1_000_000,
                end: i * 1_000_000 + 100,
                utc: 10_000_000 * i,
                cores: 4,
                system: Some([i * 100, 0, 0]),
                ..Default::default()
            };
            gap_history.push(frame, i == 9);
            gap_auto.observe(&gap_history);
            if i < 19 {
                assert!(gap_auto.current.is_none(), "{i}");
            } else {
                assert!(gap_auto.current.is_some());
            }
        }
        drop(gap_auto);
        let gap_db = Library::open(&gap_root).unwrap();
        assert_eq!(gap_db.list().unwrap().len(), 1);
        drop(gap_db);
        std::fs::remove_file(gap_root.join("history.sqlite3")).unwrap();
        std::fs::remove_dir(gap_root).unwrap();
        let root = std::env::temp_dir().join(format!("mnemis-combined-{:x}", uuid().unwrap()));
        let mut h = History::new().unwrap();
        let mut auto = Auto::new(root.clone()).unwrap();
        auto.enabled = true;
        auto.since = 0;
        for i in 0..=16u64 {
            h.push(
                Frame {
                    seq: i,
                    start: i * 1_000_000,
                    end: i * 1_000_000 + 100,
                    utc: 10_000_000 * i,
                    cores: 4,
                    system: Some([i * 100, 0, 0]),
                    ram: Some([2 << 30, 16 << 30, 97, 100]),
                    ..Default::default()
                },
                false,
            );
            auto.observe(&h);
            if i == 10 {
                assert!(auto.current.is_some());
            }
        }
        assert_eq!(auto.detector.reasons, 5);
        drop(auto);
        let db = Library::open(&root).unwrap();
        let entries = db.list().unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(
            db.auto_info(&entries[0].id).unwrap(),
            Some((5, false, false))
        );
        drop(db);
        std::fs::remove_file(root.join("history.sqlite3")).unwrap();
        std::fs::remove_dir(root).unwrap();
    }
    #[test]
    fn thresholds_recovery_and_gap() {
        let mut d = Detector::default();
        for i in 1..=9 {
            assert!(
                d.step((i - 1) * 1_000_000, i * 1_000_000, Some(98.), None)
                    .is_none()
            )
        }
        assert!(d.step(9_000_000, 10_000_000, Some(60.), None).is_none());
        for i in 11..=80 {
            assert_eq!(
                d.step((i - 1) * 1_000_000, i * 1_000_000, Some(95.), None)
                    .is_some(),
                i == 20
            )
        }
        for i in 81..=90 {
            d.step((i - 1) * 1_000_000, i * 1_000_000, Some(80.), None);
        }
        assert_eq!(d.active, 0);
        for (free, total, commit, expected) in
            [(2600, 64, 80, 0), (400, 16, 80, 2), (4096, 16, 97, 4)]
        {
            let mut d = Detector::default();
            for i in 0..=15 {
                d.step(
                    0,
                    i * 1_000_000,
                    None,
                    Some([free << 20, total << 30, commit, 100]),
                );
            }
            assert_eq!(d.active, expected);
            for i in 16..=26 {
                d.step(
                    0,
                    i * 1_000_000,
                    None,
                    Some([2 << 30, total << 30, 70, 100]),
                );
            }
            assert_eq!(d.active, 0);
        }
    }
}
