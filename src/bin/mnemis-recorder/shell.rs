use super::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::Shell::*;

pub const CALLBACK: u32 = WM_APP + 10;
pub const OPEN: u32 = WM_APP + 11;
pub const STATUS: usize = 1;
pub const SAVE: usize = 2;
pub const PAUSE: usize = 3;
pub const CLEAR: usize = 4;
pub const LAST: usize = 5;
pub const RETRY: usize = 6;
pub const DISCARD: usize = 7;
pub const QUIT: usize = 8;
pub const RESET: usize = 9;
pub const DISABLE: usize = 200;

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn fill(out: &mut [u16], s: &str) {
    let n = out.len() - 1;
    for (slot, v) in out[..n].iter_mut().zip(s.encode_utf16()) {
        *slot = v
    }
    if (0xd800..=0xdbff).contains(&out[n - 1]) {
        out[n - 1] = 0
    }
}
fn icon(paused: bool) -> io::Result<HICON> {
    let mut bits = [0u32; 32 * 32];
    let mut mask = [0xffu8; 32 * 4];
    for y in 0..32usize {
        for x in 0..32usize {
            let dx = x.abs_diff(x.clamp(8, 23));
            let dy = y.abs_diff(y.clamp(8, 23));
            if dx * dx + dy * dy > 64 {
                continue;
            }
            mask[y * 4 + x / 8] &= !(128 >> (x % 8));
            let mark = if paused {
                (8..24).contains(&y) && ((9..14).contains(&x) || (18..23).contains(&x))
            } else {
                let h = [5, 10, 7, 3][(x / 8).min(3)];
                (5..27).contains(&x) && ((x + 3) % 6) < 4 && y.abs_diff(16) <= h
            };
            bits[(31 - y) * 32 + x] = if mark {
                if paused { 0xffffc560 } else { 0xff77f4cf }
            } else {
                0xff182539
            };
        }
    }
    let h = unsafe {
        CreateIcon(
            null_mut(),
            32,
            32,
            1,
            32,
            mask.as_ptr(),
            bits.as_ptr().cast(),
        )
    };
    if h.is_null() {
        return Err(io::Error::last_os_error());
    }
    Ok(h)
}
pub struct Tray {
    pub hwnd: HWND,
    icons: [HICON; 2],
    pub shortcut: u8,
}
impl Tray {
    pub fn new(hwnd: HWND) -> io::Result<Self> {
        let mut t = Self {
            hwnd,
            icons: [null_mut(); 2],
            shortcut: 0,
        };
        t.icons[0] = icon(false)?;
        t.icons[1] = icon(true)?;
        Ok(t)
    }
    fn data(&self) -> NOTIFYICONDATAW {
        NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: 1,
            ..Default::default()
        }
    }
    pub fn update(&self, add: bool, settings: Settings, failed: bool) -> bool {
        let mut d = self.data();
        d.uFlags = NIF_ICON | NIF_TIP | NIF_MESSAGE;
        d.uCallbackMessage = CALLBACK;
        d.hIcon = self.icons[settings.paused as usize];
        let lang = mnemis::i18n::Language::from_byte(settings.language).unwrap_or_default();
        let t = |key| mnemis::i18n::tr(lang, key);
        let state = if failed {
            t("tray.save_failed")
        } else if settings.paused {
            t("tray.paused")
        } else {
            t("tray.recording")
        };
        let key = if self.shortcut == 0 {
            t("tray.via_menu").into()
        } else {
            format!("Ctrl+Alt+F{}", self.shortcut)
        };
        let tip = t("tray.tip")
            .replace("{state}", state)
            .replace("{duration}", &settings.duration.to_string())
            .replace("{key}", &key);
        fill(&mut d.szTip, &tip);
        unsafe { Shell_NotifyIconW(if add { NIM_ADD } else { NIM_MODIFY }, &d) != 0 }
    }
    pub fn notify(&self, msg: &str, error: bool) {
        if cfg!(test) {
            return;
        }
        let mut d = self.data();
        d.uFlags = NIF_INFO;
        d.dwInfoFlags = if error { NIIF_WARNING } else { NIIF_INFO };
        fill(&mut d.szInfoTitle, "Mnemis");
        fill(&mut d.szInfo, msg);
        unsafe {
            Shell_NotifyIconW(NIM_MODIFY, &d);
        }
    }
    pub fn bind(&mut self, key: u8) -> io::Result<()> {
        if key == self.shortcut {
            return Ok(());
        }
        unsafe {
            if key != 0
                && RegisterHotKey(
                    self.hwnd,
                    key as i32,
                    MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
                    VK_F8 as u32 + key as u32 - 8,
                ) == 0
            {
                return Err(io::Error::other(
                    "Shortcut is in use. Choose another one in the menu or save from the tray.",
                ));
            }
            if self.shortcut != 0 {
                UnregisterHotKey(self.hwnd, self.shortcut as i32);
            }
        }
        self.shortcut = key;
        Ok(())
    }
}
impl Drop for Tray {
    fn drop(&mut self) {
        let _ = self.bind(0);
        unsafe {
            Shell_NotifyIconW(NIM_DELETE, &self.data());
            for &icon in &self.icons {
                if !icon.is_null() {
                    DestroyIcon(icon);
                }
            }
        }
    }
}
pub struct Menu(HMENU);
impl Menu {
    pub fn new(app: &App) -> io::Result<Self> {
        let h = unsafe { CreatePopupMenu() };
        if h.is_null() {
            return Err(io::Error::last_os_error());
        }
        let menu = Self(h);
        let s = app.settings;
        let add = |id: usize, label: &str, flags: u32| -> io::Result<()> {
            if unsafe { AppendMenuW(h, flags, id, wide(label).as_ptr()) } == 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        };
        let lang = mnemis::i18n::Language::from_byte(s.language).unwrap_or_default();
        let t = |key| mnemis::i18n::tr(lang, key);
        add(STATUS, t("menu.open"), 0)?;
        add(
            SAVE,
            &t("menu.save").replace("{duration}", &s.duration.to_string()),
            if s.paused || app.recorder.queued() >= 3 || app.recorder.pending() {
                MF_GRAYED
            } else {
                0
            },
        )?;
        if app.recorder.pending() {
            add(RETRY, t("menu.retry"), 0)?;
            add(DISCARD, t("menu.skip_retry"), 0)?;
        }
        add(LAST, t("menu.last"), 0)?;
        add(0, "", MF_SEPARATOR)?;
        add(
            PAUSE,
            if s.paused {
                t("menu.resume")
            } else {
                t("menu.pause")
            },
            0,
        )?;
        add(CLEAR, t("menu.clear"), 0)?;
        add(
            RESET,
            t("menu.reset"),
            if app.recorder.queued() > 0 {
                MF_GRAYED
            } else {
                0
            },
        )?;
        add(0, "", MF_SEPARATOR)?;
        for seconds in [30, 60, 120] {
            add(
                seconds,
                &t("menu.capture").replace("{seconds}", &seconds.to_string()),
                if s.duration == seconds as u64 {
                    MF_CHECKED
                } else {
                    0
                },
            )?
        }
        add(0, "", MF_SEPARATOR)?;
        for key in [8, 9, 10, 0] {
            let label = if key == 0 {
                t("menu.no_shortcut").into()
            } else {
                format!("Ctrl+Alt+F{key}")
            };
            add(
                DISABLE + key,
                &label,
                if app.tray.shortcut == key as u8 {
                    MF_CHECKED
                } else {
                    0
                },
            )?
        }
        add(0, "", MF_SEPARATOR)?;
        add(QUIT, t("menu.exit"), 0)?;
        Ok(menu)
    }
    pub fn show(self, hwnd: HWND) -> usize {
        unsafe {
            let mut p = POINT::default();
            if GetCursorPos(&mut p) == 0 {
                return 0;
            }
            SetForegroundWindow(hwnd);
            let id = TrackPopupMenu(
                self.0,
                TPM_RETURNCMD | TPM_RIGHTBUTTON,
                p.x,
                p.y,
                0,
                hwnd,
                null(),
            );
            PostMessageW(hwnd, WM_NULL, 0, 0);
            id as usize
        }
    }
}
impl Drop for Menu {
    fn drop(&mut self) {
        unsafe {
            DestroyMenu(self.0);
        }
    }
}
