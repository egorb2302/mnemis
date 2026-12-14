use crate::win;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs, io,
    path::{Path, PathBuf},
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*,
    System::{Diagnostics::ToolHelp::*, Registry::*},
    UI::WindowsAndMessaging::{MB_SETFOREGROUND, MessageBoxW},
};

pub const PAYLOAD_MAGIC: &[u8; 16] = b"MNEMIS_PAYLOAD_1";
pub const FOOTER_MAGIC: &[u8; 16] = b"MNEMIS__SETUP__1";
pub const MAX_FILE: u64 = 256 << 20;
pub const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Mnemis";
pub const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
pub const WEBVIEW2_CLIENT: &str = "{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";

#[derive(Debug, Clone, PartialEq)]
pub struct FileData {
    pub name: String,
    pub bytes: Vec<u8>,
    pub digest: [u8; 32],
}
impl FileData {
    pub fn new(name: &str, bytes: Vec<u8>) -> Result<Self, String> {
        validate_name(name)?;
        let digest: [u8; 32] = Sha256::digest(&bytes).into();
        Ok(Self {
            name: name.to_owned(),
            bytes,
            digest,
        })
    }
}
fn validate_name(name: &str) -> Result<(), String> {
    if name.is_empty()
        || name.len() > 200
        || name.contains('/')
        || name.contains('\\')
        || name.contains("..")
        || name.starts_with('.')
        || name.chars().any(char::is_control)
    {
        return Err(format!("Invalid payload file name: {name}"));
    }
    Ok(())
}
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02X}")).collect()
}
pub fn encode_payload(files: &[FileData]) -> Result<Vec<u8>, String> {
    if files.is_empty() || files.len() > 64 {
        return Err("Invalid payload entry count".into());
    }
    let total: usize = files
        .iter()
        .try_fold(0usize, |sum, f| sum.checked_add(f.bytes.len()))
        .ok_or("Payload is too large")?;
    if total > MAX_FILE as usize {
        return Err("Payload is too large".into());
    }
    let mut out = Vec::with_capacity(16 + 4 + total + files.len() * 64);
    out.extend_from_slice(PAYLOAD_MAGIC);
    out.extend_from_slice(&(files.len() as u32).to_le_bytes());
    for file in files {
        validate_name(&file.name)?;
        let name = file.name.as_bytes();
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(name);
        out.extend_from_slice(&(file.bytes.len() as u64).to_le_bytes());
        out.extend_from_slice(&file.digest);
        out.extend_from_slice(&file.bytes);
    }
    Ok(out)
}
fn take<'a>(data: &'a [u8], at: &mut usize, n: usize) -> Result<&'a [u8], String> {
    let end = at.checked_add(n).ok_or("Truncated payload")?;
    if end > data.len() {
        return Err("Truncated payload".into());
    }
    let slice = &data[*at..end];
    *at = end;
    Ok(slice)
}
fn take_u64(data: &[u8], at: &mut usize) -> Result<u64, String> {
    let mut buf = [0u8; 8];
    buf.copy_from_slice(take(data, at, 8)?);
    Ok(u64::from_le_bytes(buf))
}
pub fn decode_payload(payload: &[u8]) -> Result<Vec<FileData>, String> {
    let mut at = 0usize;
    if take(payload, &mut at, 16)? != PAYLOAD_MAGIC {
        return Err("Payload magic is missing".into());
    }
    let mut count_bytes = [0u8; 4];
    count_bytes.copy_from_slice(take(payload, &mut at, 4)?);
    let count = u32::from_le_bytes(count_bytes) as usize;
    if count == 0 || count > 64 {
        return Err("Invalid payload entry count".into());
    }
    let mut out = Vec::with_capacity(count);
    let mut total = 0u64;
    for _ in 0..count {
        let mut len_bytes = [0u16; 1];
        let raw_len = take(payload, &mut at, 2)?;
        len_bytes[0] = u16::from_le_bytes([raw_len[0], raw_len[1]]);
        let name = String::from_utf8(take(payload, &mut at, len_bytes[0] as usize)?.to_vec())
            .map_err(|_| "Invalid payload file name")?;
        validate_name(&name)?;
        let size = take_u64(payload, &mut at)?;
        if size > MAX_FILE {
            return Err("Payload file is too large".into());
        }
        total = total.checked_add(size).ok_or("Payload is too large")?;
        if total > MAX_FILE {
            return Err("Payload is too large".into());
        }
        let mut digest = [0u8; 32];
        digest.copy_from_slice(take(payload, &mut at, 32)?);
        let bytes = take(payload, &mut at, size as usize)?.to_vec();
        if Sha256::digest(&bytes).as_slice() != digest {
            return Err(format!("Integrity check failed for {name}"));
        }
        if out.iter().any(|f: &FileData| f.name == name) {
            return Err("Duplicate payload file name".into());
        }
        out.push(FileData {
            name,
            bytes,
            digest,
        });
    }
    if at != payload.len() {
        return Err("Unexpected bytes after payload".into());
    }
    Ok(out)
}
pub fn append_payload_to_file(exe: &Path, output: &Path, payload: &[u8]) -> Result<(), String> {
    let base = fs::read(exe).map_err(|e| format!("Could not read installer binary: {e}"))?;
    let mut out = base;
    out.extend_from_slice(payload);
    out.extend_from_slice(&(payload.len() as u64).to_le_bytes());
    out.extend_from_slice(FOOTER_MAGIC);
    fs::write(output, out).map_err(|e| format!("Could not write installer: {e}"))?;
    Ok(())
}
fn split_embedded(all: &[u8]) -> Option<(&[u8], &[u8])> {
    if all.len() < 24 {
        return None;
    }
    let tail = &all[all.len() - 24..];
    if &tail[8..] != FOOTER_MAGIC {
        return None;
    }
    let mut len_bytes = [0u8; 8];
    len_bytes.copy_from_slice(&tail[..8]);
    let len = u64::from_le_bytes(len_bytes) as usize;
    let end = all.len().checked_sub(24)?;
    let start = end.checked_sub(len)?;
    Some((&all[..start], &all[start..end]))
}
pub fn embedded_payload(path: &Path) -> Result<Vec<FileData>, String> {
    let all = fs::read(path).map_err(|e| format!("Could not read installer: {e}"))?;
    let Some((_, payload)) = split_embedded(&all) else {
        return Err("This installer has no embedded payload. Use --source DIR.".into());
    };
    decode_payload(payload)
}
pub fn installer_base(path: &Path) -> Result<Vec<u8>, String> {
    let all = fs::read(path).map_err(|e| format!("Could not read installer: {e}"))?;
    Ok(match split_embedded(&all) {
        Some((base, _)) => base.to_vec(),
        None => all,
    })
}
pub fn verify_files(files: &[FileData]) -> Result<String, String> {
    if files.is_empty() {
        return Err("Payload is empty".into());
    }
    let mut combined = Sha256::new();
    for file in files {
        validate_name(&file.name)?;
        let digest: [u8; 32] = Sha256::digest(&file.bytes).into();
        if digest != file.digest {
            return Err(format!("Integrity check failed for {}", file.name));
        }
        combined.update(digest);
    }
    Ok(hex(&combined.finalize()))
}
pub fn read_source_dir(dir: &Path, names: &[&str]) -> Result<Vec<FileData>, String> {
    let mut out = Vec::new();
    for name in names {
        let bytes = fs::read(dir.join(name)).map_err(|e| format!("Missing {name}: {e}"))?;
        out.push(FileData::new(name, bytes)?);
    }
    Ok(out)
}
pub const PAYLOAD_NAMES: &[&str] = &[
    "mnemis-recorder.exe",
    "mnemis-ui.exe",
    "WebView2Loader.dll",
    "mnemis.exe",
    "START.md",
    "RELEASE-NOTES.md",
    "README.md",
];
pub fn create_payload_from_dir(dir: &Path) -> Result<Vec<FileData>, String> {
    let mut out = Vec::new();
    for name in PAYLOAD_NAMES {
        let path = dir.join(name);
        if path.is_file() {
            let bytes = fs::read(&path).map_err(|e| format!("Missing {name}: {e}"))?;
            out.push(FileData::new(name, bytes)?);
        }
    }
    if !out.iter().any(|f| f.name == "mnemis-recorder.exe") {
        return Err("mnemis-recorder.exe is missing from the source directory".into());
    }
    Ok(out)
}
#[derive(Debug, Clone)]
pub struct Paths {
    pub install_dir: PathBuf,
    pub data_dir: PathBuf,
    pub registry_key: String,
}
impl Paths {
    pub fn default_paths() -> Self {
        let local = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default());
        Self {
            install_dir: local.join("Programs").join("Mnemis"),
            data_dir: local.join("Mnemis"),
            registry_key: UNINSTALL_KEY.into(),
        }
    }
}
#[derive(Serialize, Deserialize)]
struct ManifestFile {
    name: String,
    sha256: String,
    bytes: u64,
}
#[derive(Serialize, Deserialize)]
struct Manifest {
    product: String,
    version: String,
    installed_utc: u64,
    files: Vec<ManifestFile>,
}
fn write_manifest(staging: &Path, version: &str, files: &[FileData]) -> Result<(), String> {
    let manifest = Manifest {
        product: "Mnemis".into(),
        version: version.into(),
        installed_utc: win::utc(),
        files: files
            .iter()
            .map(|f| ManifestFile {
                name: f.name.clone(),
                sha256: hex(&f.digest),
                bytes: f.bytes.len() as u64,
            })
            .collect(),
    };
    let text = serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?;
    fs::write(staging.join("manifest.json"), text)
        .map_err(|e| format!("Could not write manifest: {e}"))
}
fn ensure_safe_target(path: &Path) -> Result<(), String> {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|e| e.to_string())?
            .join(path)
    };
    let components = absolute.components().count();
    if components < 3 || absolute.parent().is_none() {
        return Err("Refusing to use a top-level directory as an install path".into());
    }
    Ok(())
}
fn unique_sibling(install: &Path, tag: &str) -> PathBuf {
    let name = install
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("Mnemis");
    install.with_file_name(format!(
        "{name}.{tag}-{}-{}",
        std::process::id(),
        win::utc()
    ))
}
pub fn recover(install: &Path) -> Result<(), String> {
    let Some(parent) = install.parent() else {
        return Ok(());
    };
    if !parent.exists() {
        return Ok(());
    }
    let base = install
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("Mnemis")
        .to_owned();
    let mut old: Vec<PathBuf> = Vec::new();
    let mut new: Vec<PathBuf> = Vec::new();
    for entry in fs::read_dir(parent).map_err(|e| e.to_string())? {
        let Ok(entry) = entry else { continue };
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with(&format!("{base}.old-")) {
            old.push(entry.path());
        } else if name.starts_with(&format!("{base}.new-")) {
            new.push(entry.path());
        }
    }
    if !install.exists() {
        old.sort();
        if let Some(latest) = old.pop() {
            fs::rename(&latest, install)
                .map_err(|e| format!("Could not restore the previous installation: {e}"))?;
        }
    }
    for path in old.into_iter().chain(new) {
        if path.exists() {
            let _ = fs::remove_dir_all(path);
        }
    }
    Ok(())
}
fn swap_install(
    staging: &Path,
    install: &Path,
    backup: &Path,
    fail_new_for_test: bool,
) -> Result<bool, String> {
    let had_old = install.exists();
    if had_old {
        fs::rename(install, backup)
            .map_err(|e| format!("Could not move the existing installation: {e}"))?;
    }
    let moved = if fail_new_for_test {
        Err("Injected update failure".to_string())
    } else {
        fs::rename(staging, install).map_err(|e| format!("Could not place the new files: {e}"))
    };
    if let Err(error) = moved {
        if had_old {
            let _ = fs::rename(backup, install);
        }
        return Err(error);
    }
    Ok(had_old)
}
pub fn write_uninstall_entry(paths: &Paths, version: &str, size_kb: u64) -> Result<(), String> {
    let install = paths.install_dir.to_string_lossy().replace('/', "\\");
    let setup = format!("{install}\\mnemis-setup.exe");
    let exe = format!("{install}\\mnemis-recorder.exe");
    reg_create_key(&paths.registry_key)?;
    for (name, value) in [
        ("DisplayName", "Mnemis".to_string()),
        ("DisplayVersion", version.to_string()),
        ("Publisher", "Mnemis".to_string()),
        ("InstallLocation", install.clone()),
        ("UninstallString", format!("\"{setup}\" --uninstall")),
        ("DisplayIcon", exe),
        (
            "ReleaseNotes",
            "See RELEASE-NOTES.md in the installation folder".into(),
        ),
    ] {
        reg_set_sz(&paths.registry_key, name, &value)?;
    }
    reg_set_dword(&paths.registry_key, "NoModify", 1)?;
    reg_set_dword(&paths.registry_key, "NoRepair", 1)?;
    reg_set_dword(&paths.registry_key, "EstimatedSize", size_kb as u32)?;
    Ok(())
}
pub fn remove_uninstall_entry(paths: &Paths) -> Result<(), String> {
    let key = wide(&paths.registry_key);
    unsafe {
        RegDeleteTreeW(HKEY_CURRENT_USER, key.as_ptr());
    }
    let run = wide(RUN_KEY);
    let name = wide("Mnemis");
    unsafe {
        RegDeleteKeyValueW(HKEY_CURRENT_USER, run.as_ptr(), name.as_ptr());
    }
    Ok(())
}
pub fn install_package(
    files: &[FileData],
    version: &str,
    paths: &Paths,
    shortcut: bool,
    fail_new_for_test: bool,
) -> Result<(), String> {
    ensure_safe_target(&paths.install_dir)?;
    let digest = verify_files(files)?;
    let _ = digest;
    let parent = paths
        .install_dir
        .parent()
        .ok_or("Invalid install directory")?;
    fs::create_dir_all(parent).map_err(|e| format!("Could not create {parent:?}: {e}"))?;
    recover(&paths.install_dir)?;
    let staging = unique_sibling(&paths.install_dir, "new");
    if staging.exists() {
        let _ = fs::remove_dir_all(&staging);
    }
    fs::create_dir(&staging).map_err(|e| format!("Could not create staging folder: {e}"))?;
    let cleanup = |staging: &Path| {
        let _ = fs::remove_dir_all(staging);
    };
    for file in files {
        let path = staging.join(&file.name);
        if let Err(e) = fs::write(&path, &file.bytes) {
            cleanup(&staging);
            return Err(format!("Could not write {}: {e}", file.name));
        }
        let written = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(e) => {
                cleanup(&staging);
                return Err(format!("Could not verify {}: {e}", file.name));
            }
        };
        if Sha256::digest(&written).as_slice() != file.digest {
            cleanup(&staging);
            return Err(format!(
                "Integrity check failed after writing {}",
                file.name
            ));
        }
    }
    if let Err(e) = write_manifest(&staging, version, files) {
        cleanup(&staging);
        return Err(e);
    }
    let backup = unique_sibling(&paths.install_dir, "old");
    let had_old = match swap_install(&staging, &paths.install_dir, &backup, fail_new_for_test) {
        Ok(had_old) => had_old,
        Err(error) => {
            cleanup(&staging);
            return Err(error);
        }
    };
    let total_kb = files.iter().map(|f| f.bytes.len() as u64).sum::<u64>() / 1024 + 1;
    if let Err(e) = write_uninstall_entry(paths, version, total_kb) {
        let _ = fs::remove_dir_all(&paths.install_dir);
        if had_old {
            let _ = fs::rename(&backup, &paths.install_dir);
        }
        return Err(e);
    }
    if shortcut {
        let _ = create_shortcut(&paths.install_dir);
    }
    if had_old && backup.exists() {
        let _ = fs::remove_dir_all(&backup);
    }
    Ok(())
}
pub fn managed_files(paths: &Paths) -> Vec<String> {
    let manifest = paths.install_dir.join("manifest.json");
    if let Ok(bytes) = fs::read(manifest)
        && let Ok(parsed) = serde_json::from_slice::<Manifest>(&bytes)
    {
        let mut names: Vec<String> = parsed.files.into_iter().map(|f| f.name).collect();
        if !names.iter().any(|n| n == "manifest.json") {
            names.push("manifest.json".into());
        }
        return names;
    }
    [
        "mnemis-recorder.exe",
        "mnemis-ui.exe",
        "WebView2Loader.dll",
        "mnemis.exe",
        "mnemis-setup.exe",
        "START.md",
        "RELEASE-NOTES.md",
        "README.md",
        "manifest.json",
    ]
    .into_iter()
    .map(String::from)
    .collect()
}
pub fn uninstall(
    paths: &Paths,
    remove_data: bool,
    skip_delete: Option<&Path>,
    remove_shortcut: bool,
) -> Result<(), String> {
    ensure_safe_target(&paths.install_dir)?;
    let mut first_error: Option<String> = None;
    let mut record = |error: String| {
        if first_error.is_none() {
            first_error = Some(error);
        }
    };
    for name in managed_files(paths) {
        let _ = validate_name(&name);
        let path = paths.install_dir.join(&name);
        if skip_delete.is_some_and(|skip| {
            let skip = skip.canonicalize().unwrap_or_else(|_| skip.to_path_buf());
            let target = path.canonicalize().unwrap_or_else(|_| path.clone());
            skip == target
        }) {
            continue;
        }
        match fs::remove_file(&path) {
            Ok(()) => (),
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            Err(e) => record(format!("Could not remove {}: {e}", path.display())),
        }
    }
    if remove_shortcut {
        remove_shortcut_file();
    }
    remove_uninstall_entry(paths)?;
    if remove_data {
        remove_data_dir(&paths.data_dir)?;
    }
    if paths.install_dir.exists() {
        let _ = fs::remove_dir(&paths.install_dir);
    }
    match first_error {
        Some(error) => Err(error),
        None => Ok(()),
    }
}
pub fn remove_data_dir(dir: &Path) -> Result<(), String> {
    if !dir.exists() {
        return Ok(());
    }
    let name = dir.file_name().and_then(|s| s.to_str()).unwrap_or_default();
    if !name.eq_ignore_ascii_case("Mnemis") {
        return Err("Refusing to delete a directory that is not the Mnemis data directory".into());
    }
    ensure_safe_target(dir)?;
    for entry in fs::read_dir(dir).map_err(|e| e.to_string())? {
        let Ok(entry) = entry else { continue };
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = entry.path();
        if name == "history.sqlite3"
            || name == "recorder.v1"
            || name == "startup.v1"
            || name == "recorder.v1.tmp"
        {
            fs::remove_file(&path).map_err(|e| format!("Could not remove {name}: {e}"))?;
        } else if name.starts_with("history.sqlite3-") {
            fs::remove_file(&path).map_err(|e| format!("Could not remove {name}: {e}"))?;
        }
    }
    if fs::read_dir(dir).map(|d| d.count() == 0).unwrap_or(false) {
        let _ = fs::remove_dir(dir);
    }
    Ok(())
}
fn shortcut_path() -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA")?;
    Some(
        PathBuf::from(appdata)
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs")
            .join("Mnemis.lnk"),
    )
}
fn create_shortcut(install: &Path) -> io::Result<()> {
    let Some(link) = shortcut_path() else {
        return Ok(());
    };
    let Some(parent) = link.parent() else {
        return Ok(());
    };
    fs::create_dir_all(parent)?;
    let target = install.join("mnemis-recorder.exe");
    let script = "$s=(New-Object -ComObject WScript.Shell).CreateShortcut($env:MNEMIS_LNK); $s.TargetPath=$env:MNEMIS_TARGET; $s.WorkingDirectory=$env:MNEMIS_DIR; $s.Save()";
    let status = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .env("MNEMIS_LNK", &link)
        .env("MNEMIS_TARGET", &target)
        .env("MNEMIS_DIR", install)
        .status()?;
    if !status.success() {
        return Err(io::Error::other("Shortcut creation failed"));
    }
    Ok(())
}
fn remove_shortcut_file() {
    if let Some(path) = shortcut_path() {
        let _ = fs::remove_file(path);
    }
}
pub fn webview2_version() -> Option<String> {
    let paths = [
        (
            HKEY_LOCAL_MACHINE,
            format!(r"SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{WEBVIEW2_CLIENT}"),
        ),
        (
            HKEY_LOCAL_MACHINE,
            format!(r"SOFTWARE\Microsoft\EdgeUpdate\Clients\{WEBVIEW2_CLIENT}"),
        ),
        (
            HKEY_CURRENT_USER,
            format!(r"Software\Microsoft\EdgeUpdate\Clients\{WEBVIEW2_CLIENT}"),
        ),
    ];
    for (root, path) in paths {
        let path_w = wide(&path);
        let name_w = wide("pv");
        let mut buffer = [0u16; 128];
        let mut len = std::mem::size_of_val(&buffer) as u32;
        let code = unsafe {
            RegGetValueW(
                root,
                path_w.as_ptr(),
                name_w.as_ptr(),
                RRF_RT_REG_SZ,
                null_mut(),
                buffer.as_mut_ptr().cast(),
                &mut len,
            )
        };
        if code == ERROR_SUCCESS && len > 2 {
            let count = (len as usize / 2).saturating_sub(1);
            let value = String::from_utf16_lossy(&buffer[..count]);
            let value = value.trim_matches('\0').trim().to_string();
            if !value.is_empty() && value != "0.0.0.0" {
                return Some(value);
            }
        }
    }
    None
}
pub fn running_app() -> bool {
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return false;
        }
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut ok = Process32FirstW(snapshot, &mut entry);
        let mut found = false;
        while ok != 0 {
            let len = entry
                .szExeFile
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(entry.szExeFile.len());
            let name = String::from_utf16_lossy(&entry.szExeFile[..len]);
            if name.eq_ignore_ascii_case("mnemis-recorder.exe")
                || name.eq_ignore_ascii_case("mnemis-ui.exe")
            {
                found = true;
                break;
            }
            ok = Process32NextW(snapshot, &mut entry);
        }
        CloseHandle(snapshot);
        found
    }
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn reg_create_key(key: &str) -> Result<(), String> {
    let key_w = wide(key);
    let mut handle: HKEY = null_mut();
    let code = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            key_w.as_ptr(),
            0,
            null(),
            0,
            KEY_WRITE,
            null(),
            &mut handle,
            null_mut(),
        )
    };
    if code != ERROR_SUCCESS {
        return Err(format!("Registry create key failed: {code}"));
    }
    unsafe {
        RegCloseKey(handle);
    }
    Ok(())
}
fn reg_set_sz(key: &str, name: &str, value: &str) -> Result<(), String> {
    let key_w = wide(key);
    let name_w = wide(name);
    let value_w = wide(value);
    let mut handle: HKEY = null_mut();
    let code = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            key_w.as_ptr(),
            0,
            null(),
            0,
            KEY_WRITE,
            null(),
            &mut handle,
            null_mut(),
        )
    };
    if code != ERROR_SUCCESS {
        return Err(format!("Registry open failed: {code}"));
    }
    let code = unsafe {
        RegSetValueExW(
            handle,
            name_w.as_ptr(),
            0,
            REG_SZ,
            value_w.as_ptr().cast(),
            (value_w.len() * 2) as u32,
        )
    };
    unsafe {
        RegCloseKey(handle);
    }
    if code != ERROR_SUCCESS {
        return Err(format!("Registry write failed: {code}"));
    }
    Ok(())
}
fn reg_set_dword(key: &str, name: &str, value: u32) -> Result<(), String> {
    let key_w = wide(key);
    let name_w = wide(name);
    let mut handle: HKEY = null_mut();
    let code = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            key_w.as_ptr(),
            0,
            null(),
            0,
            KEY_WRITE,
            null(),
            &mut handle,
            null_mut(),
        )
    };
    if code != ERROR_SUCCESS {
        return Err(format!("Registry open failed: {code}"));
    }
    let bytes = value.to_le_bytes();
    let code = unsafe {
        RegSetValueExW(
            handle,
            name_w.as_ptr(),
            0,
            REG_DWORD,
            bytes.as_ptr(),
            bytes.len() as u32,
        )
    };
    unsafe {
        RegCloseKey(handle);
    }
    if code != ERROR_SUCCESS {
        return Err(format!("Registry write failed: {code}"));
    }
    Ok(())
}
pub fn message_box(text: &str, flags: u32) -> i32 {
    unsafe {
        MessageBoxW(
            null_mut(),
            wide(text).as_ptr(),
            wide("Mnemis setup").as_ptr(),
            flags | MB_SETFOREGROUND,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn temp(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!("mnemis-setup-{tag}-{:x}", win::uuid().unwrap()))
    }
    fn key(tag: &str) -> String {
        format!(
            "Software\\MnemisSetupTests\\{tag}-{:x}",
            win::uuid().unwrap()
        )
    }
    #[test]
    fn payload_roundtrip_and_tamper_detection() -> Result<(), String> {
        let files = vec![
            FileData::new("a.exe", b"alpha".to_vec())?,
            FileData::new("b.txt", b"beta\n".to_vec())?,
        ];
        let payload = encode_payload(&files)?;
        assert_eq!(decode_payload(&payload)?, files);
        let mut bad = payload.clone();
        let last = bad.len() - 1;
        bad[last] ^= 1;
        assert!(decode_payload(&bad).is_err());
        assert!(decode_payload(&payload[..payload.len() - 1]).is_err());
        assert!(FileData::new("../evil", vec![]).is_err());
        let dir = temp("embed");
        fs::create_dir_all(&dir).unwrap();
        let base = dir.join("base.exe");
        let packed = dir.join("packed.exe");
        fs::write(&base, b"BASE-EXE").unwrap();
        append_payload_to_file(&base, &packed, &payload)?;
        assert_eq!(installer_base(&packed)?, b"BASE-EXE");
        assert_eq!(embedded_payload(&packed)?, files);
        assert!(verify_files(&files)?.len() == 64);
        fs::remove_dir_all(dir).unwrap();
        Ok(())
    }
    #[test]
    fn install_upgrade_uninstall_preserves_then_removes_user_data() -> Result<(), String> {
        let root = temp("install");
        let paths = Paths {
            install_dir: root.join("Programs").join("Mnemis"),
            data_dir: root.join("Mnemis"),
            registry_key: key("uninstall"),
        };
        fs::create_dir_all(&paths.data_dir).unwrap();
        fs::write(paths.data_dir.join("recorder.v1"), b"settings").unwrap();
        fs::write(paths.data_dir.join("history.sqlite3"), b"db").unwrap();
        fs::write(paths.data_dir.join("unrelated.txt"), b"keep").unwrap();
        let v1 = vec![
            FileData::new("mnemis-recorder.exe", b"v1-recorder".to_vec())?,
            FileData::new("mnemis-setup.exe", b"v1-setup".to_vec())?,
        ];
        install_package(&v1, "0.3.0", &paths, false, false)?;
        assert_eq!(
            fs::read(paths.install_dir.join("mnemis-recorder.exe")).unwrap(),
            b"v1-recorder"
        );
        assert!(
            fs::read_to_string(paths.install_dir.join("manifest.json"))
                .unwrap()
                .contains("\"version\": \"0.3.0\"")
        );
        let v2 = vec![
            FileData::new("mnemis-recorder.exe", b"v2-recorder".to_vec())?,
            FileData::new("mnemis-setup.exe", b"v2-setup".to_vec())?,
            FileData::new("START.md", b"start".to_vec())?,
        ];
        install_package(&v2, "0.4.0", &paths, false, false)?;
        assert_eq!(
            fs::read(paths.install_dir.join("mnemis-recorder.exe")).unwrap(),
            b"v2-recorder"
        );
        assert_eq!(
            fs::read(paths.data_dir.join("history.sqlite3")).unwrap(),
            b"db"
        );
        assert_eq!(
            fs::read_dir(paths.install_dir.parent().unwrap())
                .unwrap()
                .filter_map(|e| e.ok())
                .filter(|e| e.file_name().to_string_lossy().contains(".old-"))
                .count(),
            0
        );
        uninstall(&paths, false, None, false)?;
        assert!(!paths.install_dir.exists());
        assert!(paths.data_dir.join("history.sqlite3").exists());
        assert!(paths.data_dir.join("unrelated.txt").exists());
        uninstall(&paths, true, None, false)?;
        assert!(!paths.data_dir.join("history.sqlite3").exists());
        assert!(!paths.data_dir.join("recorder.v1").exists());
        assert!(paths.data_dir.join("unrelated.txt").exists());
        let key_w = wide(&paths.registry_key);
        let mut probe: HKEY = null_mut();
        let code =
            unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, key_w.as_ptr(), 0, KEY_READ, &mut probe) };
        if code == ERROR_SUCCESS {
            unsafe { RegCloseKey(probe) };
            return Err("Uninstall registry key was not removed".into());
        }
        fs::remove_dir_all(root).unwrap();
        Ok(())
    }
    #[test]
    fn failed_update_restores_previous_installation() -> Result<(), String> {
        let root = temp("rollback");
        let paths = Paths {
            install_dir: root.join("Programs").join("Mnemis"),
            data_dir: root.join("Mnemis"),
            registry_key: key("rollback"),
        };
        let v1 = vec![FileData::new("mnemis-recorder.exe", b"good".to_vec())?];
        install_package(&v1, "0.3.0", &paths, false, false)?;
        let v2 = vec![FileData::new("mnemis-recorder.exe", b"bad".to_vec())?];
        let result = install_package(&v2, "0.4.0", &paths, false, true);
        assert!(result.is_err());
        assert_eq!(
            fs::read(paths.install_dir.join("mnemis-recorder.exe")).unwrap(),
            b"good"
        );
        // Simulate a crash after moving the old directory away
        let old = unique_sibling(&paths.install_dir, "old");
        fs::rename(&paths.install_dir, &old).unwrap();
        recover(&paths.install_dir)?;
        assert_eq!(
            fs::read(paths.install_dir.join("mnemis-recorder.exe")).unwrap(),
            b"good"
        );
        uninstall(&paths, true, None, false)?;
        fs::remove_dir_all(root).unwrap();
        Ok(())
    }
    #[test]
    fn data_removal_only_touches_app_owned_files() -> Result<(), String> {
        let root = temp("data");
        let dir = root.join("Mnemis");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("recorder.v1"), b"x").unwrap();
        fs::write(dir.join("history.sqlite3-wal"), b"x").unwrap();
        fs::write(dir.join("notes.txt"), b"x").unwrap();
        remove_data_dir(&dir)?;
        assert!(dir.join("notes.txt").exists());
        let other = root.join("Other");
        fs::create_dir_all(&other).unwrap();
        assert!(remove_data_dir(&other).is_err());
        fs::remove_dir_all(root).unwrap();
        Ok(())
    }
    #[test]
    fn environment_detection_returns_without_panicking() {
        let _ = webview2_version();
        let _ = running_app();
        let paths = Paths::default_paths();
        assert!(paths.install_dir.ends_with("Mnemis"));
        assert!(paths.data_dir.ends_with("Mnemis"));
    }
}
