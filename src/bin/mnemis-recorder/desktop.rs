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
pub const WINDOW_FAILURE: &str = "Окно Mnemis недоступно. Проверь файлы сборки и WebView2 Runtime. Пауза, сохранение и выход доступны через трей.";
pub fn available(path: &std::path::Path) -> bool {
    path.is_file()
        && (!cfg!(target_env = "gnu") || path.with_file_name("WebView2Loader.dll").is_file())
}
pub fn welcome(path: PathBuf) -> io::Result<bool> {
    let channel = Channel::welcome()?;
    let mut child = Command::new(path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let input = child.stdout.take().unwrap();
    let output = child.stdin.take().unwrap();
    let result = channel.serve(input, output, true);
    let attempts = if result.is_ok() { 500 } else { 50 };
    for _ in 0..attempts {
        if child.try_wait()?.is_some() {
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }
    if child.try_wait()?.is_none() {
        let _ = child.kill();
    }
    welcome_result(result, child.wait()?.success())
}
fn welcome_result(result: io::Result<bool>, success: bool) -> io::Result<bool> {
    if !success {
        return Err(io::Error::other("Окно Mnemis завершилось с ошибкой"));
    }
    match result {
        Ok(true) => Ok(true),
        Err(e)
            if matches!(
                e.kind(),
                io::ErrorKind::BrokenPipe | io::ErrorKind::UnexpectedEof
            ) =>
        {
            Ok(false)
        }
        other => other.map(|_| false),
    }
}
type Result<T> = std::result::Result<T, String>;
enum Operation {
    ResetPrompt,
    Automatic(bool),
    Startup(bool),
    Enqueue(Arc<Snapshot>),
    Retry,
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
        if !available(&path) {
            return Err(io::Error::other(WINDOW_FAILURE));
        }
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
            report: None,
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
                let _ = channel.serve(input, output, false);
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
    pub fn check_window(&mut self) {
        if let Some(win) = &mut self.desktop
            && let Ok(Some(status)) = win.child.try_wait()
        {
            self.desktop = None;
            if !status.success() {
                self.tray.notify(WINDOW_FAILURE, true);
            }
        }
    }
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
            Err(_) => {
                self.tray.notify(WINDOW_FAILURE, true);
                false
            }
        }
    }
    fn reply(&mut self, op: Operation) -> mnemis::library::Result<Reply> {
        let mut snapshot = None;
        match op {
            Operation::Status => (),
            Operation::Startup(on) => startup::set(&self.dir, on)?,
            Operation::Automatic(automatic) => self.change(Settings {
                automatic,
                ..self.settings
            })?,
            Operation::ResetPrompt => {
                if self.recorder.queued() > 0 {
                    return Err("Сначала заверши очередь сохранений".into());
                }
                if unsafe { PostMessageW(self.tray.hwnd, RESET_PROMPT, 0, 0) } == 0 {
                    return Err(io::Error::last_os_error().into());
                }
            }
            Operation::Retry => self.recorder.retry_save()?,
            Operation::Enqueue(s) => {
                if self.exit_after_save {
                    return Err("Идёт завершение приложения".into());
                }
                if self.recorder.enqueue(s)? == Capture::RetryPending {
                    return Err("Сначала повтори сохранение снимка с ошибкой".into());
                }
            }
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
            state: json!({"startup":startup::enabled(&self.dir).ok(),"health":self.recorder.diagnostics(),"configuredKey":self.settings.shortcut,"paused":self.recorder.paused(),"frames":self.recorder.frames(),"duration":self.settings.duration,"key":self.tray.shortcut,"failed":self.recorder.pending(),"failure":self.recorder.failure(),"queued":self.recorder.queued(),"completed":self.recorder.completed()}),
        })
    }
}
struct Channel {
    report: Option<(mnemis::report::Report, bool, bool)>,
    tx: SyncSender<Call>,
    session: String,
    hwnd: usize,
    dir: PathBuf,
    cache: Option<Snapshot>,
    previous: Option<Snapshot>,
    last_save: Option<(u128, Arc<Snapshot>)>,
    active: Arc<Mutex<bool>>,
    source: String,
}
impl Channel {
    fn welcome() -> io::Result<Self> {
        Ok(Self {
            tx: mpsc::sync_channel(1).0,
            session: format!("{:032x}", mnemis::win::uuid()?),
            hwnd: 0,
            dir: PathBuf::new(),
            report: None,
            cache: None,
            previous: None,
            last_save: None,
            active: Arc::new(Mutex::new(true)),
            source: String::new(),
        })
    }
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
    fn serve(
        mut self,
        mut input: impl io::Read,
        mut output: impl io::Write,
        welcome: bool,
    ) -> io::Result<bool> {
        wire::send(
            &mut output,
            &wire::packet(0, &self.session, json!({})),
            wire::RESPONSE,
        )?;
        let mut next = 1;
        loop {
            let req = wire::receive(&mut input, wire::REQUEST)?;
            wire::verify(&req, next, &self.session)?;
            let q = &req["payload"];
            let consent = welcome && q["op"] == "consent" && q["record"] == true;
            let payload = if consent {
                json!({"accepted":true})
            } else {
                self.query(q, welcome)
                    .unwrap_or_else(|e| json!({"error":e.to_string()}))
            };
            wire::send(
                &mut output,
                &wire::packet(next, &self.session, payload),
                wire::RESPONSE,
            )?;
            if consent {
                return Ok(true);
            }
            next += 1;
        }
    }
    fn query(&mut self, q: &Value, welcome: bool) -> mnemis::library::Result<Value> {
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
        if welcome {
            if !(matches!(
                op,
                "live" | "status" | "reportOpen" | "reportPage" | "reportClose"
            ) || (matches!(op, "open" | "inspect" | "series") && source == "demo"))
            {
                return Err("Для этой операции сначала включи запись".into());
            }
            return self.respond(
                q,
                Reply {
                    state: json!({"welcome":true,"paused":true}),
                    snapshot: None,
                },
                op,
                source,
                revision,
                bounds,
            );
        }
        let action = match op {
            "automatic" => Operation::Automatic(q["enabled"].as_bool().ok_or("Нет режима")?),
            "startup" => Operation::Startup(q["enabled"].as_bool().ok_or("Нет режима")?),
            "keep" | "compare" | "reportExport" | "reportOpen" | "reportPage" | "reportClose"
            | "reportSave" => Operation::Status,
            "live" => Operation::Preview,
            "retry" => Operation::Retry,
            "resetPrompt" => Operation::ResetPrompt,
            "status" | "list" | "annotate" | "delete" | "open" | "inspect" | "save" | "label"
            | "series" => Operation::Status,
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
            "reportClose" => {
                self.report = None;
                return Ok(out);
            }
            "reportExport" | "reportOpen" | "reportPage" | "reportSave" => {
                let file = || -> mnemis::library::Result<PathBuf> {
                    let path = PathBuf::from(q["file"].as_str().ok_or("Нет файла")?);
                    if !path.is_absolute()
                        || !path
                            .extension()
                            .is_some_and(|s| s.eq_ignore_ascii_case("json"))
                    {
                        return Err("Выбери файл .json".into());
                    }
                    Ok(path)
                };
                if op == "reportExport" {
                    if source.is_empty() || source == "demo" || source != self.source {
                        return Err("Открой сохранённый снимок".into());
                    }
                    let s = self.cache.as_ref().ok_or("Снимок недоступен")?;
                    if format!("{:032x}", s.id()) != revision {
                        return Err("Обнови снимок".into());
                    }
                    let (a, b) = bounds.unwrap_or(s.bounds());
                    let bits = Library::open(&self.dir)?
                        .auto_info(source)?
                        .map_or(0, |x| x.0);
                    let report = mnemis::report::Report::project(s, a, b, bits)?;
                    report.encode()?;
                    self.report = Some((report, true, false));
                }
                if op == "reportOpen" {
                    self.report = Some((mnemis::report::Report::read(&file()?)?, false, false));
                }
                let (report, own, written) = self.report.as_mut().ok_or("Сначала открой отчёт")?;
                if op == "reportSave" {
                    if *written {
                        return Err("Создай новый предпросмотр для следующего экспорта".into());
                    }
                    if !*own {
                        return Err("Внешний отчёт доступен только для чтения".into());
                    }
                    let active = self.active.lock().map_err(|_| "Сеанс прерван")?;
                    if !*active {
                        return Err("Сеанс завершён".into());
                    }
                    report.save(&file()?)?;
                    *written = true;
                    out["written"] = json!(true);
                    return Ok(out);
                }
                let index = q["index"].as_u64().unwrap_or(0) as usize;
                let page = q["page"].as_u64().unwrap_or(0) as usize;
                out["report"] = report.preview(index, page);
                out["report"]["own"] = json!(own);
                return Ok(out);
            }
            "compare" => {
                let db = Library::open(&self.dir)?;
                let mut pair = vec![];
                for i in 0..2 {
                    let id = q["ids"][i].as_str().ok_or("Выбери два снимка")?;
                    let key = q["keys"][i].as_str().unwrap_or("");
                    pair.push(view::comparison(&db.load(id)?, key)?);
                }
                out["pair"] = json!(pair);
                if serde_json::to_vec(&out)?.len() > wire::RESPONSE - 1024 {
                    return Err("Слишком большой ответ для сравнения".into());
                }
                return Ok(out);
            }
            "list" | "annotate" | "delete" | "keep" => {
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
                    if op == "keep" {
                        db.keep(source)?;
                    } else {
                        let old = q["original"].as_str().ok_or("Нет исходного названия")?;
                        let original_note =
                            q["originalNote"].as_str().ok_or("Нет исходной заметки")?;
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
                }
                let (mut entries, used) = db.search(search)?;
                if q["largest"] == true {
                    entries.sort_by_key(|e| std::cmp::Reverse(e.bytes))
                }
                let page = (q["page"].as_u64().unwrap_or(0) as usize)
                    .min(entries.len().saturating_sub(1) / 200);
                let mut items = Vec::new();
                for e in entries.iter().skip(200 * page).take(200) {
                    let info=db.auto_info(&e.id)?.map(|(bits,gap,kept)|json!({"reasons":mnemis::automatic::names(bits),"gap":gap,"kept":kept}));
                    items.push(json!({"auto":info,"id":e.id,"title":e.title,"note":db.note(&e.id)?,"time":e.local_time,"from":e.from,"to":e.to,"bytes":e.bytes,"gaps":e.gaps}));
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
            "inspect" | "save" | "label" | "series" => {
                if self.source == "demo" && !matches!(op, "inspect" | "series") {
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
                if matches!(op, "label" | "series") {
                    let raw = q["key"].as_str().ok_or("Не указан запуск")?;
                    let (pid, born) = raw.split_once('-').ok_or("Неверный запуск")?;
                    let key = (pid.parse::<u32>()?, born.parse::<u64>()?);
                    if op == "series" {
                        let (a, b) = bounds.unwrap_or(s.bounds());
                        out["series"] = view::process_series(s, key, a, b)?;
                        return Ok(out);
                    }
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
                        self.last_save = Some((s.id(), Arc::new(s.view().freeze(a, b, None)?)));
                    }
                    let frozen = &self.last_save.as_ref().unwrap().1;
                    let active = self.active.lock().map_err(|_| "Сеанс прерван")?;
                    if !*active {
                        return Err("Сеанс завершён".into());
                    }
                    drop(active);
                    out["status"] = self.control(Operation::Enqueue(frozen.clone()))?.state;
                    out["accepted"] = json!(format!("{:032x}", frozen.id()));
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
            out["view"] = view::render_sorted(
                s,
                window,
                seconds,
                bounds,
                q["search"].as_str().unwrap_or(""),
                q["page"].as_u64().unwrap_or(0) as usize,
                view::Table {
                    instant: q["instant"] == true,
                    collapsed: collapsed.as_deref(),
                    sort: q["sort"].as_str().unwrap_or("contribution"),
                },
            )?;
        }
        Ok(out)
    }
}
