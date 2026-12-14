use mnemis::launcher::{Response, serve_one};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

fn pipe_name(tag: &str) -> String {
    format!(
        "\\\\.\\pipe\\mnemis-it-{tag}-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    )
}

#[test]
fn cli_runs_child_once_preserves_streams_exit_code_and_registers_label() {
    let name = pipe_name("accept");
    let calls = Arc::new(AtomicUsize::new(0));
    let seen = calls.clone();
    let server_name = name.clone();
    let server = std::thread::spawn(move || {
        serve_one(&server_name, move |launch| {
            seen.fetch_add(1, Ordering::SeqCst);
            assert_eq!(launch.label, "Project build");
            Response::accepted("0123456789abcdef0123456789abcdef")
        })
    });
    std::thread::sleep(Duration::from_millis(600));
    let output = Command::new(env!("CARGO_BIN_EXE_mnemis"))
        .args([
            "run",
            "--label",
            "Project build",
            "--",
            "cmd.exe",
            "/C",
            "echo hello-stdout & echo hello-stderr 1>&2 & ping -n 2 127.0.0.1 >nul & exit /b 9",
        ])
        .env("MNEMIS_PIPE", &name)
        .env("MNEMIS_LANG", "en")
        .env("MNEMIS_LANG", "en")
        .output()
        .unwrap();
    server.join().unwrap().unwrap();
    assert_eq!(output.status.code(), Some(9));
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stdout.contains("hello-stdout"), "{stdout}");
    assert!(stderr.contains("hello-stderr"), "{stderr}");
    assert!(stderr.contains("Label accepted: Project build"), "{stderr}");
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}

#[test]
fn cli_reports_missing_recorder_before_starting_the_command() {
    let name = pipe_name("missing");
    let output = Command::new(env!("CARGO_BIN_EXE_mnemis"))
        .args([
            "run",
            "--label",
            "Project build",
            "--",
            "cmd.exe",
            "/C",
            "echo should-not-run",
        ])
        .env("MNEMIS_PIPE", &name)
        .env("MNEMIS_LANG", "en")
        .env("MNEMIS_LANG", "en")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(!String::from_utf8_lossy(&output.stdout).contains("should-not-run"));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("Recorder is not running"), "{stderr}");
}

#[test]
fn cli_rejects_bad_usage_without_spawning() {
    let output = Command::new(env!("CARGO_BIN_EXE_mnemis"))
        .args(["run", "--label", "", "--", "cmd.exe", "/C", "exit 0"])
        .env("MNEMIS_LANG", "en")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("Label must contain"));
    let output = Command::new(env!("CARGO_BIN_EXE_mnemis"))
        .args(["run", "--", "cmd.exe"])
        .env("MNEMIS_LANG", "en")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("Usage: mnemis run"));
}
