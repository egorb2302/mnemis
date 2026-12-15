use crate::{
    history::History,
    library::{Library, Receipt},
    snapshot::Snapshot,
    win::Source,
};
use std::{
    io,
    path::PathBuf,
    sync::{Arc, Condvar, Mutex},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

struct State {
    history: History,
    auto: crate::automatic::Auto,
    watch: crate::watch::Runner,
    paused: bool,
    sleeping: bool,
    generation: u64,
    last_progress: Instant,
    stop: bool,
    pending: Vec<(u32, u64, String, Instant)>,
}
impl State {
    fn active(&self) -> bool {
        !self.paused && !self.sleeping && !self.stop
    }
}
type Shared = Arc<(Mutex<State>, Condvar)>;

fn sample(source: Source, shared: Shared) {
    let (lock, wake) = &*shared;
    let mut next = 0;
    let mut generation = 0;
    loop {
        let mut state = lock.lock().unwrap();
        while !state.stop && !state.active() {
            state = wake.wait(state).unwrap()
        }
        if state.stop {
            return;
        }
        let now = source.clock.elapsed();
        let delay = Duration::from_secs(next).saturating_sub(now);
        if !delay.is_zero() {
            drop(wake.wait_timeout(state, delay).unwrap());
            continue;
        }
        let epoch = state.generation;
        drop(state);
        let seq = next.max(now.as_secs());
        let frame = source.read(seq);
        next = seq + 1;
        let mut state = lock.lock().unwrap();
        if state.active() && state.generation == epoch {
            state.history.push(frame, generation != epoch);
            let State {
                auto,
                watch,
                history,
                pending,
                ..
            } = &mut *state;
            let machine_priority = auto.observe(history);
            watch.observe(history, machine_priority);
            let now = Instant::now();
            pending.retain_mut(|(pid, born, label, at)| {
                if now.duration_since(*at) > Duration::from_secs(15) {
                    return false;
                }
                if let Some(card) = history.cards.get_mut(&(*pid, *born)) {
                    card.label = Some(std::mem::take(label));
                    false
                } else {
                    true
                }
            });
            state.last_progress = Instant::now();
            generation = epoch;
        }
    }
}

pub struct Recorder {
    shared: Shared,
    clock: Instant,
    sampler: Option<JoinHandle<()>>,
    writer: Option<JoinHandle<Outcome>>,
    queue: std::collections::VecDeque<Arc<Snapshot>>,
    failure: Option<String>,
    completed: u64,
    last: Option<Instant>,
    dir: PathBuf,
}
struct Outcome {
    snapshot: Arc<Snapshot>,
    result: Result<Receipt, String>,
}
pub struct Saved {
    pub receipt: Receipt,
    pub duration_ms: u64,
    pub lag_ms: u64,
}
#[derive(Debug, PartialEq)]
pub enum Capture {
    Started,
    Duplicate,
    Queued,
    Paused,
    RetryPending,
}
impl Recorder {
    pub fn start(dir: PathBuf, paused: bool) -> io::Result<Self> {
        let history = History::new()?;
        let session = format!("{:032x}", history.id);
        let source = Source::new()?;
        let clock = source.clock;
        let watch =
            crate::watch::Runner::new(dir.clone(), session, crate::watch::Config::default(), 0)?;
        let shared = Arc::new((
            Mutex::new(State {
                history,
                auto: crate::automatic::Auto::new(dir.clone())?,
                watch,
                paused,
                sleeping: false,
                generation: 0,
                last_progress: clock,
                stop: false,
                pending: Vec::new(),
            }),
            Condvar::new(),
        ));
        let handle = shared.clone();
        let sampler = thread::Builder::new()
            .name("mnemis-sampler".into())
            .spawn(move || sample(source, handle))?;
        Ok(Self {
            shared,
            clock,
            sampler: Some(sampler),
            writer: None,
            queue: Default::default(),
            failure: None,
            completed: 0,
            last: None,
            dir,
        })
    }
    pub fn paused(&self) -> bool {
        self.shared.0.lock().unwrap().paused
    }
    pub fn session(&self) -> String {
        format!("{:032x}", self.shared.0.lock().unwrap().history.id)
    }
    pub fn label_launch(&self, pid: u32, born: u64, label: String) -> io::Result<()> {
        crate::history::History::check_label_value(&label)?;
        let mut state = self.shared.0.lock().unwrap();
        if let Some(card) = state.history.cards.get_mut(&(pid, born)) {
            card.label = Some(label);
            return Ok(());
        }
        if !state.active() {
            return Err(io::Error::other("Recording is paused"));
        }
        if state.pending.len() >= 16 {
            state.pending.remove(0);
        }
        state.pending.push((pid, born, label, Instant::now()));
        Ok(())
    }
    pub fn label(
        &self,
        session: u128,
        key: crate::history::Key,
        value: Option<String>,
    ) -> io::Result<()> {
        let mut state = self.shared.0.lock().unwrap();
        let h = &mut state.history;
        if h.id != session {
            return Err(io::Error::other("History cleared. Return to the recording"));
        }
        h.check_label(key, value.as_deref())?;
        h.cards.get_mut(&key).unwrap().label = value;
        Ok(())
    }
    fn update(&self, cancel_watch: bool, change: impl FnOnce(&mut State)) {
        let mut s = self.shared.0.lock().unwrap();
        let now = self.clock.elapsed().as_micros() as u64;
        {
            let State { watch, history, .. } = &mut *s;
            watch.interrupt(history, now, cancel_watch);
        }
        s.auto.reset();
        change(&mut s);
        s.generation += 1;
        s.last_progress = Instant::now();
        self.shared.1.notify_one();
    }
    pub fn pause(&self, paused: bool) {
        self.update(false, |s| s.paused = paused)
    }
    pub fn sleep(&self, sleeping: bool) {
        self.update(false, |s| s.sleeping = sleeping)
    }
    pub fn clear(&mut self) -> io::Result<()> {
        let h = History::new()?;
        self.update(true, |s| s.history = h);
        self.last = None;
        Ok(())
    }
    pub fn watch_configure(&self, config: crate::watch::Config) {
        self.watch_configure_loaded(config, &[]);
    }
    pub fn watch_configure_loaded(
        &self,
        config: crate::watch::Config,
        cooldowns: &[(String, u64)],
    ) {
        let mut s = self.shared.0.lock().unwrap();
        let now = self.clock.elapsed().as_micros() as u64;
        s.watch.configure_loaded(config, now, cooldowns);
    }
    pub fn watch_poll(&self) -> Vec<crate::watch::Outcome> {
        let mut s = self.shared.0.lock().unwrap();
        let now = self.clock.elapsed().as_micros() as u64;
        s.watch.poll_outcomes(now)
    }
    pub fn watch_pending(&self) -> bool {
        self.shared.0.lock().unwrap().watch.pending()
    }
    pub fn watch_session(&self) -> String {
        self.session()
    }
    pub fn frames(&self) -> usize {
        self.shared.0.lock().unwrap().history.ticks.len()
    }
    pub fn diagnostics(&self) -> serde_json::Value {
        let state = self.shared.0.lock().unwrap();
        let h = &state.history;
        let first = h.ticks.front();
        let latest = h.ticks.back();
        let duration = first
            .zip(latest)
            .map_or(0, |(a, b)| b.frame.end.saturating_sub(a.frame.start));
        let missing = h
            .ticks
            .iter()
            .rev()
            .take(3)
            .filter(|t| t.frame.ram.is_none())
            .count();
        let missing_cpu = h
            .ticks
            .iter()
            .rev()
            .take(3)
            .filter(|t| t.frame.system.is_none())
            .count();
        let private = latest
            .and_then(|t| t.rows.iter().find(|row| row.0.0 == std::process::id()))
            .and_then(|row| row.1.mem)
            .map(|m| m[0]);
        let now_us = self.clock.elapsed().as_micros() as u64;
        let queue_bytes = self.queue.iter().map(|s| s.view().size).sum::<usize>();
        serde_json::json!({
            "automatic":state.auto.status(),"watch":state.watch.diagnostics(now_us),"version":env!("CARGO_PKG_VERSION"),"seconds":duration as f64/1e6,
            "buffer":h.size+h.cards.len()*320,"queueBytes":queue_bytes,"private":private,
            "evicted":h.evicted,"gaps":h.gaps,"jumps":h.jumps,
            "unidentified":h.ticks.iter().map(|t|t.unknown.len()).sum::<usize>(),
            "incomplete":h.ticks.iter().filter(|t|t.frame.incomplete).count(),
            "stale":state.active()&&state.last_progress.elapsed()>Duration::from_secs(3),
            "missingRam":missing==3,"missingCpu":missing_cpu==3,
            "shortened":state.history.pressure
        })
    }
    pub fn preview(&self) -> io::Result<Snapshot> {
        let s = self.shared.0.lock().unwrap();
        let end = s
            .history
            .ticks
            .back()
            .ok_or_else(|| io::Error::other("No completed samples yet"))?
            .frame
            .end;
        s.history.recent(end)
    }
    pub fn overview(&self) -> io::Result<Snapshot> {
        self.shared.0.lock().unwrap().history.overview()
    }
    pub fn saving(&self) -> bool {
        self.writer.is_some()
    }
    pub fn pending(&self) -> bool {
        self.failure.is_some()
    }
    pub fn failure(&self) -> Option<&str> {
        self.failure.as_deref()
    }
    pub fn queued(&self) -> usize {
        self.queue.len()
    }
    pub fn automatic(&self, enabled: bool) {
        let mut s = self.shared.0.lock().unwrap();
        s.auto.reset();
        s.auto.since = self.clock.elapsed().as_micros() as u64;
        s.auto.enabled = enabled;
    }
    pub fn completed(&self) -> u64 {
        let state = self.shared.0.lock().unwrap();
        self.completed + state.auto.saved() + state.watch.engine.saved_count
    }
    pub fn failed_id(&self) -> Option<u128> {
        self.queue
            .front()
            .filter(|_| self.pending())
            .map(|s| s.id())
    }
    pub fn discard(&mut self) -> io::Result<()> {
        if self.pending() {
            self.queue.pop_front();
            self.last = None;
            self.failure = None;
            if !self.queue.is_empty() {
                self.retry_save()?
            }
        }
        Ok(())
    }
    pub fn enqueue(&mut self, snapshot: Arc<Snapshot>) -> io::Result<Capture> {
        if self.pending() {
            return Ok(Capture::RetryPending);
        }
        if self.queue.iter().any(|x| x.id() == snapshot.id()) {
            return Ok(Capture::Duplicate);
        }
        let bytes = self.queue.iter().map(|x| x.view().size).sum::<usize>();
        if self.queued() >= 3 || snapshot.view().size + bytes > crate::snapshot::BUDGET {
            return Err(io::Error::other(
                "Queue is full. Wait for the save or choose a shorter interval",
            ));
        }
        self.queue.push_back(snapshot);
        if self.saving() {
            return Ok(Capture::Queued);
        }
        self.retry_save()?;
        Ok(Capture::Started)
    }
    pub fn capture(&mut self, seconds: u64) -> io::Result<Capture> {
        let now = Instant::now();
        let at = now.duration_since(self.clock).as_micros() as u64;
        if self.pending() {
            return Ok(Capture::RetryPending);
        }
        let snapshot = {
            let state = self.shared.0.lock().unwrap();
            if !state.active() {
                return Ok(Capture::Paused);
            }
            if self
                .last
                .is_some_and(|t| now.duration_since(t) < Duration::from_secs(2))
            {
                return Ok(Capture::Duplicate);
            }
            state.history.recent_for(at, seconds)?
        };
        let accepted = self.enqueue(Arc::new(snapshot))?;
        self.last = Some(now);
        Ok(accepted)
    }
    pub fn retry_save(&mut self) -> io::Result<()> {
        if self.saving() {
            return Err(io::Error::other("A save is already in progress"));
        }
        let snapshot = self
            .queue
            .front()
            .cloned()
            .ok_or_else(|| io::Error::other("No snapshot to retry"))?;
        let dir = self.dir.clone();
        self.writer = Some(
            thread::Builder::new()
                .name("mnemis-writer".into())
                .spawn(move || {
                    let (a, b) = snapshot.bounds();
                    let title = if snapshot.marker().is_some() {
                        format!("Quick capture · {:08x}", snapshot.id() as u32)
                    } else {
                        format!("History · {a}–{b} s")
                    };
                    let result = Library::open(dir)
                        .and_then(|mut db| db.save(&snapshot, &title))
                        .map_err(|e| e.to_string());
                    Outcome { snapshot, result }
                })
                .inspect_err(|e| self.failure = Some(e.to_string()))?,
        );
        self.failure = None;
        Ok(())
    }
    pub fn poll(&mut self) -> Option<Result<Saved, String>> {
        if !self.writer.as_ref()?.is_finished() {
            return None;
        }
        Some(self.finish())
    }
    fn finish(&mut self) -> Result<Saved, String> {
        let Outcome { snapshot, result } = self.writer.take().unwrap().join().map_err(|_| {
            let error = "Save thread stopped".to_string();
            self.failure = Some(error.clone());
            error
        })?;
        match result {
            Err(e) => {
                self.failure = Some(e.clone());
                Err(e)
            }
            Ok(receipt) => {
                self.completed += 1;
                self.queue.pop_front();
                if !self.queue.is_empty() {
                    self.retry_save().map_err(|e| {
                        format!("Previous snapshot saved, the next one is waiting for a retry. {e}")
                    })?;
                }
                let (from, to) = snapshot.bounds();
                let (a, b) = snapshot
                    .view()
                    .interval(from, to)
                    .map_err(|e| e.to_string())?;
                Ok(Saved {
                    receipt,
                    duration_ms: (b.frame.end - a.frame.start) / 1000,
                    lag_ms: snapshot
                        .marker()
                        .unwrap_or(b.frame.end)
                        .saturating_sub(b.frame.end)
                        / 1000,
                })
            }
        }
    }
}
impl Drop for Recorder {
    fn drop(&mut self) {
        self.update(false, |s| s.stop = true);
        if let Some(t) = self.sampler.take() {
            let _ = t.join();
        }
        {
            let mut state = self.shared.0.lock().unwrap();
            let now = self.clock.elapsed().as_micros() as u64;
            let State { watch, history, .. } = &mut *state;
            watch.interrupt(history, now, false);
        }
        while self.saving() {
            let _ = self.finish();
        }
    }
}
