use super::*;
use std::os::windows::ffi::OsStrExt;
use windows_sys::Win32::System::Registry::*;

const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
fn command(path: &std::path::Path) -> io::Result<Vec<u16>> {
    let mut value = vec![34];
    value.extend(path.as_os_str().encode_wide());
    value.extend(wide("\" --tray"));
    if value.len() > 260 {
        return Err(io::Error::other("Path is too long for startup"));
    }
    Ok(value)
}
fn matches_command(actual: &[u16], expected: &[u16]) -> io::Result<bool> {
    if actual == expected {
        Ok(true)
    } else {
        Err(io::Error::other(
            "Startup is registered by another Mnemis copy. Disable it in the previous version.",
        ))
    }
}
pub fn registered() -> io::Result<bool> {
    let mut data = [0u16; 260];
    let mut len = std::mem::size_of_val(&data) as u32;
    let code = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(KEY).as_ptr(),
            wide("Mnemis").as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            data.as_mut_ptr().cast(),
            &mut len,
        )
    };
    match code {
        ERROR_FILE_NOT_FOUND => Ok(false),
        ERROR_SUCCESS if len.is_multiple_of(2) => matches_command(
            &data[..len as usize / 2],
            &command(&std::env::current_exe()?)?,
        ),
        _ => Err(io::Error::other("Could not check Windows startup")),
    }
}
fn fingerprint() -> io::Result<Vec<u8>> {
    use sha2::{Digest, Sha256};
    let bytes: Vec<_> = command(&std::env::current_exe()?)?
        .into_iter()
        .flat_map(u16::to_le_bytes)
        .collect();
    Ok(Sha256::digest(bytes).to_vec())
}
pub fn enabled(dir: &std::path::Path) -> io::Result<bool> {
    Ok(registered()? && std::fs::read(dir.join("startup.v1")).ok() == Some(fingerprint()?))
}
pub fn set(dir: &std::path::Path, on: bool) -> io::Result<()> {
    let flag = dir.join("startup.v1");
    if on {
        register(true)?;
        std::fs::write(flag, fingerprint()?)?;
    } else {
        match std::fs::remove_file(flag) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => (),
        }
        register(false)?;
    }
    Ok(())
}
fn register(on: bool) -> io::Result<()> {
    if registered()? == on {
        return Ok(());
    }
    let key = wide(KEY);
    let name = wide("Mnemis");
    let code = if on {
        let cmd = command(&std::env::current_exe()?)?;
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                REG_SZ,
                cmd.as_ptr().cast(),
                (cmd.len() * 2) as u32,
            )
        }
    } else {
        unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr()) }
    };
    if code != ERROR_SUCCESS {
        return Err(io::Error::other("Windows refused to change startup"));
    }
    Ok(())
}
#[test]
fn startup_quotes_unicode_paths_and_rejects_other_copies() {
    let expected = command(std::path::Path::new(r"C:\München\mnemis-recorder.exe")).unwrap();
    assert_eq!(
        expected,
        wide("\"C:\\München\\mnemis-recorder.exe\" --tray")
    );
    assert!(matches_command(&expected, &expected).unwrap());
    assert!(matches_command(&wide("other"), &expected).is_err());
    assert!(command(std::path::Path::new(&"a".repeat(260))).is_err());
}
