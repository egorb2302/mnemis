use std::{
    fs,
    io::{self, Write},
    path::Path,
};
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub paused: bool,
    pub duration: u64,
    pub shortcut: u8,
    pub clean: bool,
    pub automatic: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            paused: false,
            duration: 120,
            shortcut: 8,
            clean: true,
            automatic: false,
        }
    }
}
impl Settings {
    pub fn snapshot_ids(dir: &Path) -> mnemis::library::Result<Vec<String>> {
        if dir.join("history.sqlite3").try_exists()? {
            return mnemis::library::Library::open(dir)?.snapshot_ids();
        }
        Ok(Vec::new())
    }
    pub fn reset(dir: &Path, expected: &[String]) -> mnemis::library::Result<()> {
        if dir.join("history.sqlite3").try_exists()? {
            mnemis::library::Library::open(dir)?.clear_snapshots(expected)?;
        } else if !expected.is_empty() {
            return Err("Library is unavailable. Reset canceled.".into());
        }
        for file in ["startup.v1", "recorder.v1.tmp", "recorder.v1"] {
            match fs::remove_file(dir.join(file)) {
                Ok(()) => (),
                Err(e) if e.kind() == io::ErrorKind::NotFound => (),
                Err(e) => {
                    return Err(
                        format!("Snapshots cleared, settings not fully removed. {e}").into(),
                    );
                }
            }
        }
        Ok(())
    }
    pub fn read(dir: &Path) -> io::Result<Self> {
        let bytes = fs::read(dir.join("recorder.v1"))?;
        match bytes.as_slice() {
            [
                b'M',
                1,
                paused @ 0..=1,
                duration @ (30 | 60 | 120),
                shortcut @ (0 | 8 | 9 | 10),
                clean @ 0..=1,
                tail @ ..,
            ] if matches!(tail, [] | [1]) => Ok(Self {
                automatic: !tail.is_empty(),
                paused: *paused != 0,
                duration: *duration as u64,
                shortcut: *shortcut,
                clean: *clean != 0,
            }),
            _ => Err(io::Error::other(
                "Settings are corrupt or the version is unknown",
            )),
        }
    }
    pub fn save(&self, dir: &Path) -> io::Result<()> {
        fs::create_dir_all(dir)?;
        let tmp = dir.join("recorder.v1.tmp");
        let mut f = fs::File::create(&tmp)?;
        f.write_all(&[
            b'M',
            1,
            self.paused as u8,
            self.duration as u8,
            self.shortcut,
            self.clean as u8,
        ])?;
        if self.automatic {
            f.write_all(&[1])?;
        }
        f.sync_all()?;
        drop(f);
        fs::rename(tmp, dir.join("recorder.v1"))
    }
}
#[test]
fn settings_require_valid_consent_and_preserve_pause() {
    let dir = std::env::temp_dir().join(format!(
        "mnemis-prefs-{:032x}",
        mnemis::win::uuid().unwrap()
    ));
    assert!(Settings::read(&dir).is_err());
    let mut s = Settings::default();
    s.save(&dir).unwrap();
    s.paused = true;
    s.shortcut = 0;
    s.duration = 30;
    s.clean = false;
    s.save(&dir).unwrap();
    assert_eq!(Settings::read(&dir).unwrap(), s);
    let file = dir.join("recorder.v1");
    fs::write(&file, b"M\x02\0\x78\x08\x01").unwrap();
    assert!(Settings::read(&dir).is_err());
    fs::remove_file(file).unwrap();
    fs::remove_dir(dir).unwrap()
}
