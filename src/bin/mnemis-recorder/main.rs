#![windows_subsystem = "windows"]
mod desktop;
mod settings;
mod shell;
mod startup;
#[cfg(test)]
mod tests;
use mnemis::{
    i18n::{Language, tr},
    launcher,
    library::Library,
    recorder::{Capture, Recorder},
    snapshot::Snapshot,
};
use settings::Settings;
use shell::*;
use std::{
    cell::RefCell,
    io,
    path::PathBuf,
    ptr::{null, null_mut},
    sync::mpsc,
    thread,
    time::Duration,
};
use windows_sys::Win32::{
    Foundation::*,
    System::{LibraryLoader::GetModuleHandleW, Threading::CreateMutexW},
    UI::WindowsAndMessaging::*,
};

const CLASS: &str = "Mnemis.Recorder.v1";
const RESET_PROMPT: u32 = WM_APP + 24;
const LAUNCH: u32 = WM_APP + 25;
struct LaunchCall {
    launch: launcher::Launch,
    result: mpsc::SyncSender<launcher::Response>,
}
thread_local! {static APP:RefCell<Option<App>>=const{RefCell::new(None)};}
struct App {
    reset_after_exit: Option<Vec<String>>,
    desktop: Option<desktop::Desktop>,
    recorder: Recorder,
    tray: Tray,
    dir: PathBuf,
    settings: Settings,
    restart: u32,
    exit_after_save: bool,
    open_watch: bool,
    launches: Option<mpsc::Receiver<LaunchCall>>,
}
fn dispatch_launch(app: &mut App) {
    let Some(call) = app.launches.as_ref().and_then(|rx| rx.try_recv().ok()) else {
        return;
    };
    let response = match app.recorder.label_launch(
        call.launch.pid,
        call.launch.created,
        call.launch.label.clone(),
    ) {
        Ok(()) => launcher::Response::accepted(app.recorder.session()),
        Err(error) => launcher::Response::denied("RECORDER_REJECTED", error.to_string()),
    };
    let _ = call.result.send(response);
}
fn dialog(text: &str, flags: u32) -> i32 {
    unsafe {
        MessageBoxW(
            null_mut(),
            wide(text).as_ptr(),
            wide("Mnemis").as_ptr(),
            flags | MB_SETFOREGROUND,
        )
    }
}
fn lang_of(settings: Settings) -> Language {
    Language::from_byte(settings.language).unwrap_or_default()
}
fn summary(s: &Snapshot, lang: Language) -> String {
    let (cpu, stats) = s.measure();
    let (a, b) = s.bounds();
    let mut rows: Vec<_> = stats.iter().filter(|(_, r)| r.cpu.us > 0).collect();
    rows.sort_by(|x, y| {
        y.1.cpu
            .integral
            .total_cmp(&x.1.cpu.integral)
            .then(x.0.cmp(y.0))
    });
    let mut text = tr(lang, "dialog.summary_head")
        .replace("{a}", &a.to_string())
        .replace("{b}", &b.to_string())
        .replace("{gaps}", &s.view().gaps.to_string())
        .replace(
            "{cpu}",
            &cpu.avg().map_or_else(|| "—".into(), |v| format!("{v:.1}%")),
        )
        .replace("{seconds:.1}", &format!("{:.1}", cpu.us as f64 / 1e6));
    if rows.is_empty() {
        text.push_str(tr(lang, "dialog.no_pairs"))
    }
    for (k, r) in rows.into_iter().take(8) {
        let c = &s.view().cards[k];
        text.push_str(&format!(
            "\n{:.1}%   ·   {:.1} s   ·   {}  ({}){}",
            r.cpu.avg().unwrap_or_default(),
            r.cpu.us as f64 / 1e6,
            c.name,
            k.0,
            if c.absent.is_some() {
                tr(lang, "dialog.disappeared")
            } else {
                ""
            }
        ))
    }
    text.push_str(tr(lang, "dialog.summary_footer"));
    text
}
impl App {
    fn refresh(&self) {
        if !self
            .tray
            .update(false, self.settings, self.recorder.pending())
        {
            self.tray
                .update(true, self.settings, self.recorder.pending());
        }
    }
    fn change(&mut self, settings: Settings) -> io::Result<()> {
        if settings.paused && !self.settings.paused {
            self.recorder.pause(true);
            self.settings = settings;
            self.refresh();
            return settings.save(&self.dir).map_err(|e| {
                io::Error::other(format!(
                    "Sampling stopped. Pause was not saved for the next launch. {e}"
                ))
            });
        }
        let old = self.tray.shortcut;
        let lang = lang_of(settings);
        if settings.shortcut != self.settings.shortcut
            || old != settings.shortcut && settings == self.settings
        {
            self.tray
                .bind(settings.shortcut)
                .map_err(|_| io::Error::other(tr(lang, "shortcut.busy")))?
        }
        if let Err(e) = settings.save(&self.dir) {
            let _ = self.tray.bind(old);
            return Err(e);
        }
        if settings.paused != self.settings.paused {
            self.recorder.pause(settings.paused)
        }
        if settings.automatic != self.settings.automatic {
            self.recorder.automatic(settings.automatic);
        }
        self.settings = settings;
        self.refresh();
        Ok(())
    }
    fn tick(&mut self) {
        self.check_window();
        let lang = lang_of(self.settings);
        let outcomes = self.recorder.watch_poll();
        for outcome in outcomes {
            if outcome.code == "SAVED" {
                if outcome.notify {
                    self.tray.notify(tr(lang, "notify.watch_saved"), false);
                }
                self.refresh();
            }
        }
        if let Some(result) = self.recorder.poll() {
            match result {
                Err(e) => {
                    self.exit_after_save = false;
                    self.tray
                        .notify(&tr(lang, "notify.save_failed").replace("{error}", &e), true)
                }
                Ok(saved) => {
                    self.tray.notify(
                        &tr(lang, "notify.saved_lag")
                            .replace(
                                "{duration:.1}",
                                &format!("{:.1}", saved.duration_ms as f64 / 1000.),
                            )
                            .replace("{lag:.1}", &format!("{:.1}", saved.lag_ms as f64 / 1000.))
                            .replace(
                                "{warning}",
                                if saved.receipt.warning {
                                    tr(lang, "notify.library80")
                                } else {
                                    ""
                                },
                            ),
                        false,
                    );
                    if self.exit_after_save && !self.recorder.saving() {
                        unsafe { PostQuitMessage(0) }
                    }
                }
            }
            self.refresh();
        }
    }
    fn act(&mut self, id: usize) -> mnemis::library::Result<Option<String>> {
        let mut s = self.settings;
        let lang = lang_of(s);
        let t = |key| tr(lang, key);
        match id {
            STATUS => {
                if self.open_window() {
                    return Ok(None);
                }
                let paused = if s.paused {
                    t("tray.paused")
                } else {
                    t("tray.recording")
                };
                return Ok(Some(
                    t("dialog.status")
                        .replace("{paused}", paused)
                        .replace("{frames}", &self.recorder.frames().to_string())
                        .replace("{summary}", &summary(&self.recorder.preview()?, lang)),
                ));
            }
            WATCHLIST => {
                if self.open_window() {
                    self.open_watch = true;
                }
                return Ok(None);
            }
            LAST => {
                let db = Library::open(&self.dir)?;
                let item = db
                    .list()?
                    .into_iter()
                    .next()
                    .ok_or_else(|| t("dialog.no_snapshots").to_string())?;
                return Ok(Some(
                    t("dialog.last")
                        .replace("{title}", &item.title)
                        .replace("{time}", &item.local_time)
                        .replace("{summary}", &summary(&db.load(&item.id)?, lang)),
                ));
            }
            SAVE => match self.recorder.capture(s.duration)? {
                Capture::Started => (),
                Capture::Duplicate => self.tray.notify(t("notify.duplicate"), false),
                Capture::Queued => self.tray.notify(t("notify.queued"), false),
                Capture::Paused => self.tray.notify(t("notify.resume_first"), false),
                Capture::RetryPending => self.tray.notify(t("notify.retry_previous"), true),
            },
            PAUSE => {
                s.paused = !s.paused;
                self.change(s)?
            }
            CLEAR => {
                self.recorder.clear()?;
                self.desktop = None;
                self.tray.notify(t("notify.cleared"), false)
            }
            RETRY => self.recorder.retry_save()?,
            RESET => {
                if self.recorder.queued() > 0 || self.recorder.watch_pending() {
                    return Err("Finish the save queue first".into());
                }
                self.desktop = None;
                self.recorder.pause(true);
                unsafe { PostQuitMessage(0) }
            }
            DISCARD => {
                self.recorder.discard()?;
                self.refresh()
            }
            30 | 60 | 120 => {
                s.duration = id as u64;
                self.change(s)?
            }
            200 | 208..=210 => {
                s.shortcut = (id - DISABLE) as u8;
                self.change(s)?
            }
            QUIT => {
                if self.recorder.saving() {
                    self.exit_after_save = true
                } else {
                    unsafe { PostQuitMessage(0) }
                }
            }
            _ => (),
        }
        Ok(None)
    }
}
fn with_app<T>(f: impl FnOnce(&mut App) -> T) -> Option<T> {
    APP.with(|app| app.try_borrow_mut().ok()?.as_mut().map(f))
}
fn action(id: usize) {
    let lang = with_app(|a| lang_of(a.settings)).unwrap_or_default();
    let t = |key| tr(lang, key);
    let completed = with_app(|a| a.recorder.completed());
    let failed = with_app(|a| a.recorder.failed_id()).flatten();
    let reset_ids = if id == RESET {
        match with_app(|a| Settings::snapshot_ids(&a.dir)) {
            Some(Ok(ids)) => Some(ids),
            _ => {
                dialog(t("dialog.reset_read_error"), MB_OK);
                return;
            }
        }
    } else {
        None
    };
    let prompt = reset_ids
        .as_ref()
        .map(|ids| t("dialog.reset").replace("{count}", &ids.len().to_string()));
    let ask = match id {
        RESET => prompt.as_deref(),
        CLEAR => Some(t("dialog.clear")),
        DISCARD => Some(t("dialog.discard")),
        QUIT if failed.is_some() => Some(t("dialog.quit_failed")),
        QUIT if with_app(|a| a.recorder.saving()).unwrap_or(false) => Some(t("dialog.quit_saving")),
        _ => None,
    };
    if let Some(q) = ask
        && dialog(q, MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2) != IDYES
    {
        return;
    }
    if matches!(id, QUIT | DISCARD) && failed != with_app(|a| a.recorder.failed_id()).flatten() {
        return;
    }
    if id == RESET && completed != with_app(|a| a.recorder.completed()) {
        dialog(t("dialog.reset_changed"), MB_OK);
        return;
    }
    if let Some(result) = with_app(|a| {
        let result = a.act(id)?;
        if reset_ids.is_some() {
            a.reset_after_exit = reset_ids;
        }
        Ok::<_, Box<dyn std::error::Error>>(result)
    }) {
        match result {
            Ok(Some(text)) => {
                dialog(&text, MB_OK | MB_ICONINFORMATION);
            }
            Err(e) => {
                with_app(|a| a.tray.notify(&e.to_string(), true));
            }
            _ => (),
        }
    }
}
unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        CALLBACK => match l as u32 {
            WM_RBUTTONUP | WM_CONTEXTMENU => {
                if let Some(Ok(menu)) = with_app(|a| Menu::new(a)) {
                    action(menu.show(hwnd))
                }
            }
            WM_LBUTTONDBLCLK => action(STATUS),
            _ => (),
        },
        OPEN => action(STATUS),
        RESET_PROMPT => action(RESET),
        LAUNCH => {
            with_app(dispatch_launch);
        }
        desktop::POLL => {
            with_app(desktop::dispatch);
        }
        WM_TIMER => {
            with_app(|a| a.tick());
        }
        WM_HOTKEY => {
            if w != 0 && with_app(|a| a.tray.shortcut as usize == w) == Some(true) {
                action(SAVE)
            }
        }
        WM_POWERBROADCAST => {
            match w as u32 {
                PBT_APMSUSPEND => {
                    with_app(|a| a.recorder.sleep(true));
                }
                PBT_APMRESUMEAUTOMATIC | PBT_APMRESUMESUSPEND | PBT_APMRESUMECRITICAL => {
                    with_app(|a| a.recorder.sleep(false));
                }
                _ => (),
            }
            return 1;
        }
        WM_CLOSE => action(QUIT),
        WM_ENDSESSION if w != 0 => unsafe { PostQuitMessage(0) },
        _ => {
            if msg >= 0xc000 {
                with_app(|a| {
                    if a.restart == msg {
                        a.refresh()
                    }
                });
            }
            return unsafe { DefWindowProcW(hwnd, msg, w, l) };
        }
    }
    0
}
struct Instance(HANDLE);
impl Drop for Instance {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}
struct Window(HWND);
impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            KillTimer(self.0, 1);
            DestroyWindow(self.0);
        }
    }
}
fn window(class: &str) -> io::Result<Window> {
    unsafe {
        let module = GetModuleHandleW(null());
        let name = wide(class);
        let wc = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: module,
            lpszClassName: name.as_ptr(),
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 {
            return Err(io::Error::last_os_error());
        }
        let h = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            name.as_ptr(),
            name.as_ptr(),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            module,
            null(),
        );
        if h.is_null() {
            return Err(io::Error::last_os_error());
        }
        let window = Window(h);
        if SetTimer(h, 1, 300, None) == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(window)
    }
}
fn run() -> mnemis::library::Result<()> {
    let tray_only = std::env::args_os().nth(1).is_some_and(|s| s == "--tray");
    let name = wide("Local\\Mnemis.Recorder.v1");
    let lock = Instance(unsafe { CreateMutexW(null(), 0, name.as_ptr()) });
    if lock.0.is_null() {
        return Err(io::Error::last_os_error().into());
    }
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        let h = unsafe { FindWindowW(wide(CLASS).as_ptr(), null()) };
        if !tray_only && !h.is_null() {
            unsafe {
                PostMessageW(h, OPEN, 0, 0);
            }
        }
        return Ok(());
    }
    let dir = PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA is unavailable")?)
        .join("Mnemis");
    let ui = std::env::current_exe()?.with_file_name("mnemis-ui.exe");
    if tray_only && !startup::enabled(&dir).unwrap_or(false) {
        return Ok(());
    }
    let mut show_window = desktop::available(&ui);
    let mut settings = match Settings::load(&dir) {
        settings::Loaded::Ready(s) => s,
        settings::Loaded::Corrupt => {
            if tray_only {
                return Ok(());
            }
            dialog(
                tr(Language::En, "dialog.corrupt_settings"),
                MB_OK | MB_ICONWARNING,
            );
            Settings::safe()
        }
        settings::Loaded::Missing => {
            if tray_only {
                return Ok(());
            }
            if show_window {
                match desktop::welcome(ui) {
                    Ok(true) => (),
                    Ok(false) => return Ok(()),
                    Err(_) => show_window = false,
                }
            }
            if !show_window
                && dialog(
                    tr(Language::En, "dialog.window_unavailable"),
                    MB_YESNOCANCEL | MB_ICONINFORMATION | MB_DEFBUTTON2,
                ) != IDYES
            {
                return Ok(());
            }
            Settings::default()
        }
    };
    let window = window(CLASS)?;
    let (launch_tx, launch_rx) = mpsc::sync_channel::<LaunchCall>(4);
    if let Ok(pipe) = launcher::pipe_name() {
        let hwnd = window.0 as usize;
        thread::Builder::new()
            .name("mnemis-launch".into())
            .spawn(move || {
                loop {
                    let tx = launch_tx.clone();
                    let result = launcher::serve_one(&pipe, move |launch| {
                        let (reply_tx, reply_rx) = mpsc::sync_channel(1);
                        if tx
                            .send(LaunchCall {
                                launch: launch.clone(),
                                result: reply_tx,
                            })
                            .is_err()
                        {
                            return launcher::Response::denied(
                                "RECORDER_CLOSED",
                                "Recorder is shutting down",
                            );
                        }
                        if unsafe { PostMessageW(hwnd as HWND, LAUNCH, 0, 0) } == 0 {
                            return launcher::Response::denied(
                                "RECORDER_CLOSED",
                                "Recorder window is closed",
                            );
                        }
                        reply_rx
                            .recv_timeout(Duration::from_secs(2))
                            .unwrap_or_else(|_| {
                                launcher::Response::denied(
                                    "RECORDER_TIMEOUT",
                                    "Recorder is not responding",
                                )
                            })
                    });
                    if result.is_err() {
                        thread::sleep(Duration::from_millis(50));
                    }
                }
            })
            .ok();
    }
    let mut tray = Tray::new(window.0)?;
    let hotkey = tray.bind(settings.shortcut);
    if !tray.update(true, settings, false) {
        return Err("Could not add the tray icon. Recording did not start.".into());
    }
    let unexpected = !settings.clean;
    settings.clean = false;
    settings.save(&dir)?;
    let recorder = Recorder::start(dir.clone(), settings.paused)?;
    let (watch_config, watch_cooldowns) = match Library::open(&dir).and_then(|db| {
        let (enabled, _, rules, cooldowns) = db.watch_state_with_cooldowns(mnemis::win::utc())?;
        Ok((
            mnemis::watch::Config {
                enabled,
                rules,
                degraded: false,
            },
            cooldowns,
        ))
    }) {
        Ok(config) => config,
        Err(_) => (
            mnemis::watch::Config {
                enabled: false,
                rules: vec![],
                degraded: true,
            },
            vec![],
        ),
    };
    recorder.watch_configure_loaded(watch_config, &watch_cooldowns);
    recorder.automatic(settings.automatic);
    let lang = lang_of(settings);
    if hotkey.is_err() {
        tray.notify(tr(lang, "shortcut.busy"), true)
    } else if unexpected {
        tray.notify(tr(lang, "notify.unexpected"), true)
    } else {
        tray.notify(
            if settings.paused {
                tr(lang, "notify.paused")
            } else {
                tr(lang, "notify.started")
            },
            false,
        )
    }
    let restart = unsafe { RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()) };
    APP.with(|a| {
        *a.borrow_mut() = Some(App {
            reset_after_exit: None,
            desktop: None,
            recorder,
            tray,
            settings,
            dir: dir.clone(),
            restart,
            exit_after_save: false,
            open_watch: false,
            launches: Some(launch_rx),
        })
    });
    let mut msg = MSG::default();
    if !tray_only && show_window {
        with_app(|a| a.open_window());
    } else if !tray_only {
        with_app(|a| {
            a.tray
                .notify(tr(lang_of(a.settings), "window.failure"), true)
        });
    }
    let result = loop {
        unsafe {
            match GetMessageW(&mut msg, null_mut(), 0, 0) {
                -1 => break Err(io::Error::last_os_error()),
                0 => break Ok(()),
                _ => {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        }
    };
    let mut app = APP.with(|a| a.borrow_mut().take()).unwrap();
    let mut settings = app.settings;
    let reset = app.reset_after_exit.take();
    drop(app);
    result?;
    if let Some(ids) = reset {
        Settings::reset(&dir, &ids)?;
        match startup::registered() {
            Ok(true) => startup::set(&dir, false)?,
            Ok(false) => (),
            Err(_) => {
                dialog(tr(lang_of(settings), "dialog.startup_foreign"), MB_OK);
            }
        }
        return Ok(());
    }
    settings.clean = true;
    settings.save(&dir)?;
    Ok(())
}
fn main() {
    if let Err(e) = run() {
        dialog(&e.to_string(), MB_OK | MB_ICONERROR);
    }
}
