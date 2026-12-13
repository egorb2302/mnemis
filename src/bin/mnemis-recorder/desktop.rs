use super::*;
mod demo;
#[cfg(test)]
mod tests;
use mnemis::{view, wire};
use serde_json::{Value, json};
use std::{
    process::{Child, Command, Stdio},
    sync::mpsc::{self, Receiver, SyncSender},
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};

pub const POLL: u32 = WM_APP + 14;
type Result<T> = std::result::Result<T, String>;
enum Operation {
    Label(u128, mnemis::history::Key, Option<String>),
    Status,
    Preview,
    Pause(bool),
    Duration(usize),
    Key(usize),
}
struct Reply {
    state: Value,
    snapshot: Option<Snapshot>,
}
struct Call {
    op: Operation,
    session: String,
    result: SyncSender<Result<Reply>>,
    at: Instant,
}
pub struct Desktop {
    child: Child,
    rx: Receiver<Call>,
    active: Arc<Mutex<bool>>,
}
impl Desktop {
    pub fn start(app: &App) -> io::Result<Self> {
        let path = std::env::current_exe()?.with_file_name("mnemis-ui.exe");
        Self::spawn(app, path)
    }
    fn spawn(app: &App, path: PathBuf) -> io::Result<Self> {
        let mut child = Command::new(path)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let (tx, rx) = mpsc::sync_channel(1);
        let input = child.stdout.take().unwrap();
        let output = child.stdin.take().unwrap();
        let session = app.recorder.session();
        let active = Arc::new(Mutex::new(true));
        let channel = Channel {
            tx,
            session,
            hwnd: app.tray.hwnd as usize,
            dir: app.dir.clone(),
            cache: None,
            previous: None,
            last_save: None,
            active: active.clone(),
            source: String::new(),
        };
        let desktop = Self { child, rx, active };
        thread::Builder::new()
            .name("mnemis-ui-channel".into())
            .spawn(move || {
                let _ = channel.serve(input, output);
            })?;
        Ok(desktop)
    }
    pub fn running(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }
    pub fn activate(&self) {
        unsafe extern "system" fn focus(hwnd: HWND, pid: LPARAM) -> i32 {
            let mut owner = 0;
            unsafe {
                GetWindowThreadProcessId(hwnd, &mut owner);
                if owner == pid as u32
                    && IsWindowVisible(hwnd) != 0
                    && GetWindow(hwnd, GW_OWNER).is_null()
                {
                    if IsIconic(hwnd) != 0 {
                        ShowWindowAsync(hwnd, SW_RESTORE);
                    }
                    SetForegroundWindow(hwnd);
                    return 0;
                }
            }
            1
        }
        unsafe {
            EnumWindows(Some(focus), self.child.id() as isize);
        }
    }
}
impl Drop for Desktop {
    fn drop(&mut self) {
        if let Ok(mut active) = self.active.lock() {
            *active = false
        }
        if self.running() {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}
pub fn dispatch(app: &mut App) {
    let Some(call) = app.desktop.as_ref().and_then(|d| d.rx.try_recv().ok()) else {
        return;
    };
    if call.at.elapsed() > Duration::from_secs(3) || call.session != app.recorder.session() {
        let _ = call
            .result
            .send(Err("Сеанс изменился. Открой окно заново.".into()));
        return;
    }
    let _ = call
        .result
        .send(app.reply(call.op).map_err(|e| e.to_string()));
}
impl App {
    pub fn open_window(&mut self) -> bool {
        if let Some(win) = &mut self.desktop
            && win.running()
        {
            win.activate();
            return true;
        }
        match Desktop::start(self) {
            Ok(win) => {
                self.desktop = Some(win);
                true
            }
            Err(_) => false,
        }
    }
    fn reply(&mut self, op: Operation) -> mnemis::library::Result<Reply> {
        let mut snapshot = None;
        match op {
            Operation::Status => (),
            Operation::Label(session, key, value) => self.recorder.label(session, key, value)?,
            Operation::Preview => {
                if self.recorder.frames() > 0 {
                    snapshot = Some(self.recorder.overview()?)
                }
            }
            Operation::Pause(v) => {
                if self.recorder.paused() != v {
                    self.act(PAUSE)?;
                }
            }
            Operation::Duration(d) => {
                self.act(d)?;
            }
            Operation::Key(k) => {
                self.act(DISABLE + k)?;
            }
        }
        Ok(Reply {
            snapshot,
            state: json!({"paused":self.recorder.paused(),"frames":self.recorder.frames(),"duration":self.settings.duration,"key":self.tray.shortcut,"failed":self.recorder.pending()}),
        })
    }
}
struct Channel {
    tx: SyncSender<Call>,
    session: String,
    hwnd: usize,
    dir: PathBuf,
    cache: Option<Snapshot>,
    previous: Option<Snapshot>,
    last_save: Option<(u128, Snapshot)>,
    active: Arc<Mutex<bool>>,
    source: String,
}
impl Channel {
    fn control(&self, op: Operation) -> Result<Reply> {
        let (result, receiver) = mpsc::sync_channel(1);
        self.tx
            .try_send(Call {
                op,
                result,
                session: self.session.clone(),
                at: Instant::now(),
            })
            .map_err(|_| "Регистратор занят")?;
        if unsafe { PostMessageW(self.hwnd as HWND, POLL, 0, 0) } == 0 {
            return Err("Окно регистратора закрыто".into());
        }
        receiver
            .recv_timeout(Duration::from_secs(4))
            .map_err(|_| "Регистратор не отвечает")?
    }
    fn serve(mut self, mut input: impl io::Read, mut output: impl io::Write) -> io::Result<()> {
        wire::send(
            &mut output,
            &wire::packet(0, &self.session, json!({})),
            wire::RESPONSE,
        )?;
        let mut next = 1;
        loop {
            let req = wire::receive(&mut input, wire::REQUEST)?;
            wire::verify(&req, next, &self.session)?;
            let payload = self
                .query(&req["payload"])
                .unwrap_or_else(|e| json!({"error":e.to_string()}));
            wire::send(
                &mut output,
                &wire::packet(next, &self.session, payload),
                wire::RESPONSE,
            )?;
            next += 1;
        }
    }
    fn query(&mut self, q: &Value) -> mnemis::library::Result<Value> {
        let op = q["op"].as_str().ok_or("Нет операции")?;
        let source = q["source"].as_str().unwrap_or("");
        let revision = q["revision"].as_str().unwrap_or("");
        let bounds = if q["from"].is_null() && q["to"].is_null() {
            None
        } else {
            Some((
                q["from"].as_u64().ok_or("Нет начала")?,
                q["to"].as_u64().ok_or("Нет конца")?,
            ))
        };
        let action = match op {
            "live" => Operation::Preview,
            "status" | "list" | "annotate" | "delete" | "open" | "inspect" | "save" | "label" => {
                Operation::Status
            }
            "pause" => Operation::Pause(q["paused"].as_bool().ok_or("Не указано состояние")?),
            "duration" => match q["value"].as_u64() {
                Some(v @ (30 | 60 | 120)) => Operation::Duration(v as usize),
                _ => return Err("Недопустимый интервал".into()),
            },
            "shortcut" => match q["value"].as_u64() {
                Some(v @ (0 | 8 | 9 | 10)) => Operation::Key(v as usize),
                _ => return Err("Недопустимая клавиша".into()),
            },
            _ => return Err("Неизвестная команда".into()),
        };
        let reply = self.control(action)?;
        self.respond(q, reply, op, source, revision, bounds)
    }
    fn respond(
        &mut self,
        q: &Value,
        reply: Reply,
        op: &str,
        source: &str,
        revision: &str,
        bounds: Option<(u64, u64)>,
    ) -> mnemis::library::Result<Value> {
        let mut out = json!({"status":reply.state});
        match op {
            "list" | "annotate" | "delete" => {
                self.previous = None;
                self.cache = None;
                self.last_save = None;
                let mut db = Library::open(&self.dir)?;
                let search = q["search"].as_str().unwrap_or("");
                if search.len() > 512 {
                    return Err("Слишком длинный запрос".into());
                }
                if op != "list" {
                    let active = self.active.lock().map_err(|_| "Сеанс прерван")?;
                    if !*active {
                        return Err("Сеанс завершён".into());
                    }
                    let old = q["original"].as_str().ok_or("Нет исходного названия")?;
                    let original_note = q["originalNote"].as_str().ok_or("Нет исходной заметки")?;
                    if op == "delete" {
                        if q["confirm"].as_str() != Some(old) {
                            return Err("Введи название снимка".into());
                        }
                        db.delete_checked(source, old, original_note)?;
                    } else {
                        db.annotate(
                            source,
                            old,
                            original_note,
                            q["title"].as_str().ok_or("Нет названия")?,
                            q["note"].as_str().ok_or("Нет заметки")?,
                        )?;
                    }
                }
                let (entries, used) = db.search(search)?;
                let page = (q["page"].as_u64().unwrap_or(0) as usize)
                    .min(entries.len().saturating_sub(1) / 200);
                let mut items = Vec::new();
                for e in entries.iter().skip(200 * page).take(200) {
                    items.push(json!({"id":e.id,"title":e.title,"note":db.note(&e.id)?,"time":e.local_time,"from":e.from,"to":e.to,"bytes":e.bytes,"gaps":e.gaps}));
                }
                out["used"] = json!(used);
                out["page"] = json!(page);
                out["items"] = json!(items);
                out["count"] = json!(entries.len());
                return Ok(out);
            }
            "live" => {
                self.previous = if self.source.is_empty() {
                    self.cache.take()
                } else {
                    None
                };
                self.last_save = None;
                self.source.clear();
                self.cache = reply.snapshot;
            }
            "open" => {
                let s = if source == "demo" {
                    demo::example()?
                } else {
                    Library::open(&self.dir)?.load(source)?
                };
                self.previous = None;
                self.last_save = None;
                self.cache = Some(s);
                self.source = source.into();
            }
            "inspect" | "save" | "label" => {
                if self.source == "demo" && op != "inspect" {
                    return Err("Демо доступно только для просмотра".into());
                }
                if source.is_empty()
                    && self
                        .previous
                        .as_ref()
                        .is_some_and(|s| format!("{:032x}", s.id()) == revision)
                {
                    self.cache = self.previous.take();
                }
                let s = self.cache.as_ref().ok_or("Обнови историю")?;
                if format!("{:032x}", s.id()) != revision || source != self.source {
                    return Err("Интервал изменился. Обнови историю.".into());
                }
                if op == "label" {
                    let raw = q["key"].as_str().ok_or("Не указан запуск")?;
                    let (pid, born) = raw.split_once('-').ok_or("Неверный запуск")?;
                    let key = (pid.parse::<u32>()?, born.parse::<u64>()?);
                    let value: Option<String> =
                        serde_json::from_value(q.get("value").ok_or("Нет метки")?.clone())?;
                    s.view().check_label(key, value.as_deref())?;
                    let active = self.active.lock().map_err(|_| "Сеанс прерван")?;
                    if !*active {
                        return Err("Сеанс завершён".into());
                    }
                    if source.is_empty() {
                        drop(active);
                        self.control(Operation::Label(s.view().id, key, value.clone()))?;
                        self.cache.as_mut().unwrap().set_label(key, value)?;
                        self.last_save = None;
                    } else {
                        Library::open(&self.dir)?.edit_label(
                            self.cache.as_mut().unwrap(),
                            key,
                            value,
                        )?;
                    }
                    return Ok(out);
                }
                if op == "save" {
                    if !self.source.is_empty() {
                        return Err("Этот снимок уже сохранён".into());
                    }
                    let (a, b) = bounds.unwrap_or(s.bounds());
                    if a < s.bounds().0 || b > s.bounds().1 || a > b {
                        return Err("Недопустимые границы".into());
                    }
                    if !self
                        .last_save
                        .as_ref()
                        .is_some_and(|(id, snap)| *id == s.id() && snap.bounds() == (a, b))
                    {
                        self.last_save = Some((s.id(), s.view().freeze(a, b, None)?));
                    }
                    let frozen = &self.last_save.as_ref().unwrap().1;
                    let title = format!("История · {a}–{b} с");
                    let active = self.active.lock().map_err(|_| "Сеанс прерван")?;
                    if !*active {
                        return Err("Сеанс завершён".into());
                    }
                    let receipt = Library::open(&self.dir)?.save(frozen, &title)?;
                    out["saved"] = json!(receipt.id);
                    out["warning"] = json!(receipt.warning);
                    return Ok(out);
                }
            }
            _ => return Ok(out),
        }
        if let Some(s) = &self.cache {
            let window = q
                .get("window")
                .map(|v| serde_json::from_value::<(u64, u64)>(v.clone()))
                .transpose()?;
            let seconds = if op == "live" {
                Some(q["seconds"].as_u64().unwrap_or(60))
            } else {
                None
            };
            let collapsed = q
                .get("collapsed")
                .map(|v| serde_json::from_value::<Vec<String>>(v.clone()))
                .transpose()?;
            out["view"] = view::render_table(
                s,
                window,
                seconds,
                bounds,
                q["search"].as_str().unwrap_or(""),
                q["page"].as_u64().unwrap_or(0) as usize,
                collapsed.as_deref(),
            )?;
        }
        Ok(out)
    }
}
