#![windows_subsystem = "windows"]
use mnemis::setup::{
    FileData, Paths, append_payload_to_file, create_payload_from_dir, embedded_payload,
    encode_payload, hex, install_package, installer_base, message_box, running_app, uninstall,
    verify_files, webview2_version,
};
use sha2::{Digest, Sha256};
use std::{
    fs,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::Command,
};
use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const VERSION: &str = env!("CARGO_PKG_VERSION");
const NO_SHORTCUT: &str = "--no-shortcut";

struct Args {
    source: Option<PathBuf>,
    install_dir: Option<PathBuf>,
    data_dir: Option<PathBuf>,
    registry_key: Option<String>,
    silent: bool,
    uninstall: bool,
    remove_data: Option<bool>,
    shortcut: bool,
    require_webview2: bool,
    allow_running: bool,
    webview2: Option<PathBuf>,
    mode: Mode,
}
#[derive(PartialEq)]
enum Mode {
    Install,
    Verify,
    Version,
    Pack,
}
fn parse(args: &[String]) -> Result<(Args, Option<(PathBuf, PathBuf)>), String> {
    let mut parsed = Args {
        source: None,
        install_dir: None,
        data_dir: None,
        registry_key: None,
        silent: false,
        uninstall: false,
        remove_data: None,
        shortcut: true,
        require_webview2: false,
        allow_running: false,
        webview2: None,
        mode: Mode::Install,
    };
    let mut pack: Option<(PathBuf, PathBuf)> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--version" => parsed.mode = Mode::Version,
            "--verify" => parsed.mode = Mode::Verify,
            "--pack" => {
                if i + 2 >= args.len() {
                    return Err("Usage: mnemis-setup --pack SOURCE_DIR OUTPUT_EXE".into());
                }
                parsed.mode = Mode::Pack;
                pack = Some((PathBuf::from(&args[i + 1]), PathBuf::from(&args[i + 2])));
                i += 2;
            }
            "--silent" => parsed.silent = true,
            "--uninstall" => parsed.uninstall = true,
            "--remove-data" => parsed.remove_data = Some(true),
            "--keep-data" => parsed.remove_data = Some(false),
            NO_SHORTCUT => parsed.shortcut = false,
            "--require-webview2" => parsed.require_webview2 = true,
            "--allow-running" => parsed.allow_running = true,
            "--source" | "--install-dir" | "--data-dir" | "--registry-key" | "--webview2" => {
                if i + 1 >= args.len() {
                    return Err(format!("{} needs a value", args[i]));
                }
                let value = args[i + 1].clone();
                match args[i].as_str() {
                    "--source" => parsed.source = Some(PathBuf::from(value)),
                    "--install-dir" => parsed.install_dir = Some(PathBuf::from(value)),
                    "--data-dir" => parsed.data_dir = Some(PathBuf::from(value)),
                    "--registry-key" => parsed.registry_key = Some(value),
                    "--webview2" => parsed.webview2 = Some(PathBuf::from(value)),
                    _ => unreachable!(),
                }
                i += 1;
            }
            "--help" | "-h" => {
                return Err("mnemis-setup [--silent] [--install-dir DIR] [--data-dir DIR]\nmnemis-setup --uninstall [--remove-data | --keep-data] [--silent]\nmnemis-setup --verify [--source DIR]\nmnemis-setup --pack SOURCE_DIR OUTPUT_EXE\nmnemis-setup --version".into());
            }
            other => return Err(format!("Unknown option: {other}")),
        }
        i += 1;
    }
    Ok((parsed, pack))
}
fn fail(interactive: bool, message: &str) -> ! {
    if interactive {
        message_box(message, MB_OK | MB_ICONERROR);
    } else {
        eprintln!("Mnemis setup: {message}");
    }
    std::process::exit(1)
}
fn success(interactive: bool, message: &str) {
    if interactive {
        message_box(message, MB_OK | MB_ICONINFORMATION);
    } else {
        println!("{message}");
    }
}
fn load_payload(args: &Args) -> Result<Vec<FileData>, String> {
    if let Some(dir) = &args.source {
        return create_payload_from_dir(dir);
    }
    embedded_payload(&std::env::current_exe().map_err(|e| e.to_string())?)
}
fn inside(path: &Path, dir: &Path) -> bool {
    let path = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let dir = dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf());
    path.starts_with(dir)
}
fn schedule_self_delete(exe: &Path, dir: &Path) {
    let exe = exe.to_string_lossy().replace('%', "%%");
    let dir = dir.to_string_lossy().replace('%', "%%");
    let command = format!(
        "ping -n 2 127.0.0.1 >nul & del /f /q \"{exe}\" >nul 2>nul & rmdir \"{dir}\" >nul 2>nul"
    );
    let mut child = Command::new("cmd.exe");
    std::os::windows::process::CommandExt::raw_arg(&mut child, "/C");
    std::os::windows::process::CommandExt::raw_arg(&mut child, &command);
    let _ = child.creation_flags(CREATE_NO_WINDOW).spawn();
}
fn main() {
    let raw: Vec<String> = std::env::args().skip(1).collect();
    let (args, pack) = match parse(&raw) {
        Ok(value) => value,
        Err(message) => {
            if raw.iter().any(|a| a == "--silent") {
                eprintln!("Mnemis setup: {message}");
                std::process::exit(2);
            }
            message_box(&message, MB_OK | MB_ICONWARNING);
            std::process::exit(2);
        }
    };
    let interactive = !args.silent && args.mode == Mode::Install;
    match args.mode {
        Mode::Version => {
            println!("Mnemis setup {VERSION}");
            return;
        }
        Mode::Pack => {
            let Some((source, output)) = pack else {
                eprintln!("Mnemis setup: missing pack paths");
                std::process::exit(2);
            };
            if let Err(error) = pack_installer(&source, &output) {
                eprintln!("Mnemis setup: {error}");
                std::process::exit(1);
            }
            return;
        }
        Mode::Verify => {
            let files = match load_payload(&args) {
                Ok(files) => files,
                Err(error) => fail(false, &error),
            };
            match verify_files(&files) {
                Ok(digest) => {
                    println!("Payload verified: {} files, SHA-256 {digest}", files.len());
                    return;
                }
                Err(error) => fail(false, &error),
            }
        }
        Mode::Install => {}
    }
    let mut paths = Paths::default_paths();
    if let Some(dir) = args.install_dir.clone() {
        paths.install_dir = dir;
    }
    if let Some(dir) = args.data_dir.clone() {
        paths.data_dir = dir;
    }
    if let Some(key) = args.registry_key.clone() {
        paths.registry_key = key;
    }
    if args.uninstall {
        run_uninstall(&args, &paths, interactive);
    } else {
        run_install(&args, &paths, interactive);
    }
}
fn pack_installer(source: &Path, output: &Path) -> Result<(), String> {
    let mut files = create_payload_from_dir(source)?;
    if !files.iter().any(|f| f.name == "mnemis-setup.exe") {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let base = installer_base(&exe)?;
        files.push(FileData::new("mnemis-setup.exe", base)?);
    }
    let payload = encode_payload(&files)?;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    if exe.canonicalize().ok() == output.canonicalize().ok() && output.exists() {
        return Err("Output would overwrite the running installer".into());
    }
    if let Some(parent) = output.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    append_payload_to_file(&exe, output, &payload)?;
    let bytes = fs::read(output).map_err(|e| e.to_string())?;
    let digest = hex(&Sha256::digest(&bytes));
    println!(
        "Packed {} files into {} ({} bytes)\nSHA-256 {digest}",
        files.len(),
        output.display(),
        bytes.len()
    );
    Ok(())
}
fn find_webview2_installer(args: &Args) -> Option<PathBuf> {
    if let Some(path) = &args.webview2 {
        return path.is_file().then(|| path.clone());
    }
    let exe = std::env::current_exe().ok()?;
    let sibling = exe.with_file_name("MicrosoftEdgeWebView2RuntimeInstallerX64.exe");
    sibling.is_file().then_some(sibling)
}
fn install_webview2(path: &Path) -> Result<(), String> {
    let status = Command::new(path)
        .args(["/silent", "/install"])
        .status()
        .map_err(|e| format!("Could not start the WebView2 Runtime installer: {e}"))?;
    if !status.success() {
        return Err("The WebView2 Runtime installer exited with an error. Install WebView2 manually and try again.".into());
    }
    Ok(())
}
fn run_install(args: &Args, paths: &Paths, interactive: bool) {
    let files = match load_payload(args) {
        Ok(mut files) => {
            if !files.iter().any(|f| f.name == "mnemis-setup.exe")
                && let Ok(exe) = std::env::current_exe()
                && let Ok(base) = installer_base(&exe)
            {
                let _ = FileData::new("mnemis-setup.exe", base).map(|f| files.push(f));
            }
            files
        }
        Err(error) => fail(interactive, &error),
    };
    if let Err(error) = verify_files(&files) {
        fail(interactive, &error);
    }
    if interactive && !args.allow_running && running_app() {
        fail(
            true,
            "Mnemis is running. Close it from the tray menu, then run the installer again.",
        );
    }
    if interactive {
        let result = message_box(
            &format!(
                "Install Mnemis {VERSION} to:\n{}\n\nSaved snapshots, labels, notes, and settings in {} are kept.\n\nContinue?",
                paths.install_dir.display(),
                paths.data_dir.display()
            ),
            MB_YESNO | MB_ICONQUESTION,
        );
        if result != IDYES {
            return;
        }
    }
    if webview2_version().is_none()
        && let Some(installer) = find_webview2_installer(args)
    {
        match install_webview2(&installer) {
            Ok(()) => {}
            Err(error) => {
                if args.require_webview2 {
                    fail(interactive, &error);
                }
                eprintln!("Mnemis setup: {error}");
            }
        }
    }
    if webview2_version().is_none() {
        let message = "WebView2 Runtime was not found. The recorder still runs in the system tray, but the Mnemis window needs WebView2 Runtime. Place MicrosoftEdgeWebView2RuntimeInstallerX64.exe next to this installer or pass --webview2 PATH, or install it from https://developer.microsoft.com/microsoft-edge/webview2/ and run the window again.";
        if interactive {
            if message_box(message, MB_OKCANCEL | MB_ICONWARNING) != IDOK {
                return;
            }
        } else if args.require_webview2 {
            fail(false, message);
        } else {
            eprintln!("Mnemis setup: {message}");
        }
    }
    if let Err(error) = install_package(&files, VERSION, paths, args.shortcut, false) {
        fail(interactive, &error);
    }
    success(
        interactive,
        &format!(
            "Mnemis {VERSION} is installed in {}.\n\nStart {} to open the recorder.\nSaved data remains in {}.",
            paths.install_dir.display(),
            paths.install_dir.join("mnemis-recorder.exe").display(),
            paths.data_dir.display()
        ),
    );
}
fn run_uninstall(args: &Args, paths: &Paths, interactive: bool) {
    if !args.allow_running && running_app() && !args.silent {
        fail(
            true,
            "Mnemis is running. Close it from the tray menu, then uninstall.",
        );
    }
    if !args.allow_running && running_app() && args.silent {
        fail(false, "Mnemis is running. Close it before uninstalling.");
    }
    let remove_data = match args.remove_data {
        Some(value) => value,
        None if interactive => {
            let answer = message_box(
                "Also delete ALL saved snapshots, labels, notes, and Mnemis settings?\n\nYes removes local user data. No keeps it for later.\nCancel stops the uninstall.",
                MB_YESNOCANCEL | MB_ICONQUESTION | MB_DEFBUTTON2,
            );
            match answer {
                IDYES => true,
                IDNO => false,
                _ => return,
            }
        }
        None => false,
    };
    if interactive {
        let result = message_box(
            &format!(
                "Remove Mnemis from {}?\n\n{}",
                paths.install_dir.display(),
                if remove_data {
                    "All saved snapshots, labels, notes, and settings will also be deleted."
                } else {
                    "Saved snapshots, labels, notes, and settings will be kept."
                }
            ),
            MB_YESNO | MB_ICONQUESTION,
        );
        if result != IDYES {
            return;
        }
    }
    let current = std::env::current_exe().ok();
    let skip = current
        .as_deref()
        .filter(|exe| inside(exe, &paths.install_dir));
    if let Err(error) = uninstall(paths, remove_data, skip, args.shortcut) {
        fail(interactive, &error);
    }
    if let Some(exe) = skip {
        schedule_self_delete(exe, &paths.install_dir);
    }
    success(
        interactive,
        if remove_data {
            "Mnemis was removed. Local user data was deleted."
        } else {
            "Mnemis was removed. Local user data was kept."
        },
    );
}
