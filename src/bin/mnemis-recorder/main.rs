#![windows_subsystem = "windows"]
mod desktop;
mod settings;
mod shell;
mod startup;
#[cfg(test)]
mod tests;
use mnemis::{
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
};
use windows_sys::Win32::{
    Foundation::*,
    System::{LibraryLoader::GetModuleHandleW, Threading::CreateMutexW},
    UI::WindowsAndMessaging::*,
};

const CLASS: &str = "Mnemis.Recorder.v1";
const RESET_PROMPT: u32 = WM_APP + 24;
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
fn summary(s: &Snapshot) -> String {
    let (cpu, stats) = s.measure();
    let (a, b) = s.bounds();
    let mut rows: Vec<_> = stats.iter().filter(|(_, r)| r.cpu.us > 0).collect();
    rows.sort_by(|x, y| {
        y.1.cpu
            .integral
            .total_cmp(&x.1.cpu.integral)
            .then(x.0.cmp(y.0))
    });
    let mut text = format!(
        "Interval {a}–{b} s   ·   Gaps {}\nSystem CPU {}   ·   Data for {:.1} s\n\nProcesses by CPU contribution",
        s.view().gaps,
        cpu.avg().map_or_else(|| "—".into(), |v| format!("{v:.1}%")),
        cpu.us as f64 / 1e6
    );
    if rows.is_empty() {
        text.push_str("\nNo two consecutive samples yet.")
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
                "   ·   disappeared"
            } else {
                ""
            }
        ))
    }
    text.push_str("\n\nPercentages are averaged over the observed time.");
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
        if settings.shortcut != self.settings.shortcut
            || old != settings.shortcut && settings == self.settings
        {
            self.tray.bind(settings.shortcut)?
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
        if let Some(result) = self.recorder.poll() {
            match result {
                Err(e) => {
                    self.exit_after_save = false;
                    self.tray.notify(
                        &format!("Snapshot not saved. Retry from the menu. {e}"),
                        true,
                    )
                }
                Ok(saved) => {
                    self.tray.notify(
                        &format!(
                            "Saved {:.1} s. From the last sample to the mark {:.1} s.{}",
                            saved.duration_ms as f64 / 1000.,
                            saved.lag_ms as f64 / 1000.,
                            if saved.receipt.warning {
                                " The library is 80% full or more."
                            } else {
                                ""
                            }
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
        match id {
            STATUS => {
                if self.open_window() {
                    return Ok(None);
                }
                let paused = if s.paused { "Paused" } else { "Recording" };
                return Ok(Some(format!(
                    "{paused}   ·   {} samples in history\n\n{}",
                    self.recorder.frames(),
                    summary(&self.recorder.preview()?)
                )));
            }
            LAST => {
                let db = Library::open(&self.dir)?;
                let item = db
                    .list()?
                    .into_iter()
                    .next()
                    .ok_or("No saved snapshots yet")?;
                return Ok(Some(format!(
                    "{}   ·   {}\n\n{}",
                    item.title,
                    item.local_time,
                    summary(&db.load(&item.id)?)
                )));
            }
            SAVE => match self.recorder.capture(s.duration)? {
                Capture::Started => (),
                Capture::Duplicate => self.tray.notify("Duplicate mark skipped.", false),
                Capture::Queued => self.tray.notify("Snapshot queued for saving.", false),
                Capture::Paused => self.tray.notify("Resume recording first.", false),
                Capture::RetryPending => self
                    .tray
                    .notify("Retry the previous snapshot save from the menu.", true),
            },
            PAUSE => {
                s.paused = !s.paused;
                self.change(s)?
            }
            CLEAR => {
                self.recorder.clear()?;
                self.desktop = None;
                self.tray.notify("Live history cleared.", false)
            }
            RETRY => self.recorder.retry_save()?,
            RESET => {
                if self.recorder.queued() > 0 {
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
    let completed = with_app(|a| a.recorder.completed());
    let failed = with_app(|a| a.recorder.failed_id()).flatten();
    let reset_ids = if id == RESET {
        match with_app(|a| Settings::snapshot_ids(&a.dir)) {
            Some(Ok(ids)) => Some(ids),
            _ => {
                dialog("Could not read the snapshot list. Reset canceled.", MB_OK);
                return;
            }
        }
    } else {
        None
    };
    let prompt = reset_ids.as_ref().map(|ids| format!("Delete ALL snapshots ({}), labels, notes, and Mnemis settings? Live history will be lost and the app will close. This cannot be undone. The next launch will ask for recording consent.", ids.len()));
    let ask = match id {
        RESET => prompt.as_deref(),
        CLEAR => Some("Clear live history? Saved snapshots stay in the library."),
        DISCARD => Some("Skip the first failed snapshot and continue saving the rest?"),
        QUIT if failed.is_some() => {
            Some("Saving stopped. Exit and lose all unsaved snapshots in the queue?")
        }
        QUIT if with_app(|a| a.recorder.saving()).unwrap_or(false) => {
            Some("Saving is in progress. Exit after it finishes?")
        }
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
        dialog(
            "The library changed. Check the new snapshots and retry the reset.",
            MB_OK,
        );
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
    let mut settings = match Settings::read(&dir) {
        Ok(s) => s,
        Err(e) => {
            if tray_only {
                return Ok(());
            }
            if e.kind() != io::ErrorKind::NotFound {
                return Err(e.into());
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
                    "The Mnemis window is unavailable. Check the build files and the WebView2 Runtime. You can work from the tray icon without the window. Close this prompt or choose «No» to exit without recording.\n\nMnemis records process names, PIDs, connections, CPU, memory, and I/O once a second. Up to 20 minutes of history stays in memory. Snapshots stay on this computer in %LOCALAPPDATA%\\Mnemis.\n\nCtrl+Alt+F8 saves the last 2 minutes. Right-click the tray icon to open the menu. Startup is off.\n\nStart recording on every manual launch?",
                    MB_YESNOCANCEL | MB_ICONINFORMATION | MB_DEFBUTTON2,
                ) != IDYES
            {
                return Ok(());
            }
            Settings::default()
        }
    };
    let window = window(CLASS)?;
    let mut tray = Tray::new(window.0)?;
    let hotkey = tray.bind(settings.shortcut);
    if !tray.update(true, settings, false) {
        return Err("Could not add the tray icon. Recording did not start.".into());
    }
    let unexpected = !settings.clean;
    settings.clean = false;
    settings.save(&dir)?;
    let recorder = Recorder::start(dir.clone(), settings.paused)?;
    recorder.automatic(settings.automatic);
    if let Err(e) = hotkey {
        tray.notify(&e.to_string(), true)
    } else if unexpected {
        tray.notify("The previous session ended unexpectedly. Live history is lost; saved snapshots are available.",true)
    } else {
        tray.notify(
            if settings.paused {
                "Recording is paused. Resume from the menu."
            } else {
                "Recording started. Right-click the icon to open the menu."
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
        })
    });
    let mut msg = MSG::default();
    if !tray_only && show_window {
        with_app(|a| a.open_window());
    } else if !tray_only {
        with_app(|a| a.tray.notify(desktop::WINDOW_FAILURE, true));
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
                dialog(
                    "Reset complete. A foreign or inaccessible Windows startup entry was left unchanged. Check the startup apps.",
                    MB_OK,
                );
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
