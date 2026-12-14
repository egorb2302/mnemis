use mnemis::{
    library::Library,
    recorder::{Capture, Recorder},
    win::uuid,
};
use std::{
    fs,
    path::PathBuf,
    thread::sleep,
    time::{Duration, Instant},
};

struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        Self(std::env::temp_dir().join(format!("mnemis-worker-{:032x}", uuid().unwrap())))
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_file(self.0.join("history.sqlite3"));
        let _ = fs::remove_dir(&self.0);
    }
}
fn until(mut ready: impl FnMut() -> bool) {
    let start = Instant::now();
    while !ready() {
        assert!(start.elapsed() < Duration::from_secs(8));
        sleep(Duration::from_millis(15))
    }
}
#[test]
fn pause_breaks_deltas_and_reset_replaces_session() {
    let dir = Temp::new();
    let mut r = Recorder::start(dir.0.clone(), true).unwrap();
    assert_eq!(r.capture(120).unwrap(), Capture::Paused);
    assert_eq!(r.frames(), 0);
    r.pause(false);
    until(|| r.frames() > 0);
    let id = r.preview().unwrap().view().id;
    r.pause(true);
    let n = r.frames();
    r.sleep(true);
    r.pause(false);
    sleep(Duration::from_millis(1100));
    assert_eq!(r.frames(), n);
    r.sleep(false);
    until(|| r.frames() > n);
    let view = r.preview().unwrap();
    assert_eq!(view.view().gaps, 1);
    r.pause(true);
    r.clear().unwrap();
    assert!(r.preview().is_err());
    r.pause(false);
    until(|| r.frames() > 0);
    assert_ne!(r.preview().unwrap().view().id, id);
    assert!(!dir.0.exists())
}
#[test]
fn quick_capture_keeps_label_at_capture_time() {
    let dir = Temp::new();
    let mut r = Recorder::start(dir.0.clone(), false).unwrap();
    until(|| r.frames() > 0);
    let snap = r.overview().unwrap();
    let session = snap.view().id;
    let key = *snap
        .view()
        .cards
        .keys()
        .find(|k| k.0 == std::process::id())
        .unwrap();
    r.label(session, key, Some("Build".into())).unwrap();
    assert_eq!(r.capture(60).unwrap(), Capture::Started);
    r.label(session, key, None).unwrap();
    assert!(r.overview().unwrap().view().cards[&key].label.is_none());
    until(|| r.poll().is_some_and(|s| s.is_ok()));
    r.clear().unwrap();
    until(|| r.frames() > 0);
    assert!(r.label(session, key, Some("Stale".into())).is_err());
    let library = Library::open(&dir.0).unwrap();
    let id = &library.list().unwrap()[0].id;
    assert_eq!(
        library.load(id).unwrap().view().cards[&key]
            .label
            .as_deref(),
        Some("Build")
    );
}
#[test]
fn busy_duplicate_and_exit_flush() {
    let dir = Temp::new();
    let mut r = Recorder::start(dir.0.clone(), false).unwrap();
    until(|| r.frames() > 0);
    assert_eq!(r.capture(60).unwrap(), Capture::Started);
    assert_eq!(r.capture(60).unwrap(), Capture::Duplicate);
    until(|| r.poll().is_some_and(|s| s.is_ok()));
    assert_eq!(r.capture(60).unwrap(), Capture::Duplicate);
    r.clear().unwrap();
    until(|| r.frames() > 0);
    assert_eq!(r.capture(30).unwrap(), Capture::Started);
    drop(r);
    assert_eq!(Library::open(&dir.0).unwrap().list().unwrap().len(), 2)
}
#[test]
fn queue_preserves_order_through_failure_and_drop() {
    let dir = Temp::new();
    fs::write(&dir.0, b"busy").unwrap();
    let mut r = Recorder::start(dir.0.clone(), false).unwrap();
    until(|| r.frames() > 0);
    let snapshots: Vec<_> = (0..4)
        .map(|_| std::sync::Arc::new(r.preview().unwrap()))
        .collect();
    for (i, s) in snapshots.iter().take(3).enumerate() {
        assert_eq!(
            r.enqueue(s.clone()).unwrap(),
            if i == 0 {
                Capture::Started
            } else {
                Capture::Queued
            }
        );
    }
    assert!(r.enqueue(snapshots[3].clone()).is_err());
    until(|| r.poll().is_some_and(|s| s.is_err()));
    assert_eq!(r.queued(), 3);
    assert!(r.pending());
    fs::remove_file(&dir.0).unwrap();
    r.retry_save().unwrap();
    until(|| {
        r.poll()
            .is_some_and(|s| s.unwrap().receipt.id == format!("{:032x}", snapshots[0].id()))
    });
    assert_eq!(r.queued(), 2);
    drop(r);
    assert_eq!(Library::open(&dir.0).unwrap().list().unwrap().len(), 3);
}
#[test]
fn launcher_label_applies_to_live_history_and_pause_rejects_unknown_runs() {
    let dir = Temp::new();
    let r = Recorder::start(dir.0.clone(), true).unwrap();
    assert!(r.label_launch(1, 2, "Paused".into()).is_err());
    r.pause(false);
    until(|| r.frames() > 0);
    let snap = r.overview().unwrap();
    let key = *snap
        .view()
        .cards
        .keys()
        .find(|k| k.0 == std::process::id())
        .unwrap();
    r.label_launch(key.0, key.1, "Project build".into())
        .unwrap();
    let snap = r.overview().unwrap();
    assert_eq!(
        snap.view().cards[&key].label.as_deref(),
        Some("Project build")
    );
    r.label_launch(999_999, 123_456, "Soon".into()).unwrap();
    until(|| r.frames() > 1);
    assert!(r.label_launch(key.0, key.1, "Changed".into()).is_ok());
    assert_eq!(
        r.overview().unwrap().view().cards[&key].label.as_deref(),
        Some("Changed")
    );
}
#[test]
fn failed_write_retries_original_session() {
    let dir = Temp::new();
    fs::write(&dir.0, b"not a directory").unwrap();
    let mut r = Recorder::start(dir.0.clone(), false).unwrap();
    until(|| r.frames() > 0);
    let id = r.preview().unwrap().view().id;
    r.capture(120).unwrap();
    until(|| r.poll().is_some_and(|s| s.is_err()));
    assert_eq!(r.capture(120).unwrap(), Capture::RetryPending);
    r.clear().unwrap();
    fs::remove_file(&dir.0).unwrap();
    r.retry_save().unwrap();
    drop(r);
    let db = Library::open(&dir.0).unwrap();
    let item = db.list().unwrap().pop().unwrap();
    assert_eq!(db.load(&item.id).unwrap().view().id, id)
}
