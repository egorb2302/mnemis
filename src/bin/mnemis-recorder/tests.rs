use super::*;
use std::{
    fs,
    thread::sleep,
    time::{Duration, Instant},
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
fn wait_for(condition: impl Fn() -> bool) {
    let t = Instant::now();
    while !condition() {
        assert!(t.elapsed() < Duration::from_secs(8));
        sleep(Duration::from_millis(15))
    }
}
#[test]
#[ignore = "Requires a Windows desktop and notification area"]
fn tray_capture_and_cleanup() {
    let id = mnemis::win::uuid().unwrap();
    let dir = std::env::temp_dir().join(format!("mnemis-shell-{id:x}"));
    let win = window(&format!("Mnemis.Test.{id:x}")).unwrap();
    let mut tray = Tray::new(win.0).unwrap();
    let mut settings = Settings::default();
    let key = (8..=10)
        .find(|&v| tray.bind(v).is_ok())
        .expect("one free shortcut");
    settings.shortcut = key;
    assert!(tray.update(true, settings, false));
    let second = window_for_test(id);
    let mut other = Tray::new(second.0).unwrap();
    assert!(other.bind(key).is_err());
    assert_eq!(other.shortcut, 0);
    drop(other);
    let recorder = Recorder::start(dir.clone(), false).unwrap();
    let app = App {
        reset_after_exit: None,
        desktop: None,
        recorder,
        tray,
        dir: dir.clone(),
        settings,
        restart: 0,
        exit_after_save: false,
        open_watch: false,
        launches: None,
    };
    let menu = Menu::new(&app).unwrap();
    drop(menu);
    APP.with(|a| *a.borrow_mut() = Some(app));
    wait_for(|| with_app(|a| a.recorder.frames() >= 2) == Some(true));
    let send = |msg, w| unsafe { SendMessageW(win.0, msg, w, 0) };
    send(WM_POWERBROADCAST, PBT_APMSUSPEND as usize);
    send(WM_HOTKEY, key as usize);
    assert_eq!(with_app(|a| a.recorder.saving()), Some(false));
    send(WM_POWERBROADCAST, PBT_APMRESUMEAUTOMATIC as usize);
    fs::write(&dir, b"not a settings folder").unwrap();
    with_app(|app| {
        assert!(app.act(PAUSE).is_err());
        assert!(app.recorder.paused() && app.settings.paused);
        assert!(app.act(PAUSE).is_err());
        assert!(app.recorder.paused() && app.settings.paused);
    })
    .unwrap();
    fs::remove_file(&dir).unwrap();
    with_app(|app| {
        app.tray.bind(0).unwrap();
        let mut conflict = Tray::new(second.0).unwrap();
        conflict.bind(key).unwrap();
        app.change(Settings {
            automatic: true,
            ..app.settings
        })
        .unwrap();
        app.change(Settings {
            automatic: false,
            ..app.settings
        })
        .unwrap();
        assert!(!Settings::read(&dir).unwrap().automatic);
        drop(conflict);
        app.tray.bind(key).unwrap();
    });
    action(PAUSE);
    action(30);
    action(PAUSE);
    assert!(Settings::read(&dir).unwrap().paused);
    action(PAUSE);
    send(WM_HOTKEY, key as usize);
    send(WM_HOTKEY, key as usize);
    assert_eq!(with_app(|a| a.recorder.saving()), Some(true));
    wait_for(|| {
        send(WM_TIMER, 1);
        with_app(|a| !a.recorder.saving()) == Some(true)
    });
    let db = Library::open(&dir).unwrap();
    assert_eq!(db.list().unwrap().len(), 1);
    assert!(with_app(|a| a.act(LAST).unwrap().unwrap().contains("System CPU")).unwrap());
    drop(db);
    APP.with(|a| drop(a.borrow_mut().take()));
    unsafe {
        assert_ne!(
            RegisterHotKey(
                win.0,
                99,
                MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
                VK_F8 as u32 + key as u32 - 8
            ),
            0
        );
        UnregisterHotKey(win.0, 99);
    }
    fs::remove_file(dir.join("recorder.v1")).unwrap();
    fs::remove_file(dir.join("history.sqlite3")).unwrap();
    fs::remove_dir(dir).unwrap();
}
fn window_for_test(id: u128) -> Window {
    window(&format!("Mnemis.Other.{id:x}")).unwrap()
}
