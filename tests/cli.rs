use std::{
    fs,
    io::Write,
    process::{Command, Stdio},
};
#[test]
fn record_reopen_filter_and_delete() {
    let dir =
        std::env::temp_dir().join(format!("mnemis-cli-{:032x}", mnemis::win::uuid().unwrap()));
    fs::create_dir(&dir).unwrap();
    let run = |args: &[&str], input: &str, success: bool| {
        let mut c = Command::new(env!("CARGO_BIN_EXE_mnemis"))
            .args(args)
            .env("LOCALAPPDATA", &dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        c.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
        let out = c.wait_with_output().unwrap();
        assert_eq!(
            out.status.success(),
            success,
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    };
    run(
        &["2", "--inspect"],
        "save 0 1 Trial measurement\nrecent Second\n\n",
        true,
    );
    let list = run(&["list", "trial"], "", true);
    assert!(list.contains("Trial measurement") && !list.contains("Second"));
    let id = list.split_whitespace().next().unwrap();
    let view = run(&["open", id, "--inspect"], "0 1 mnemis\n0 2\n\n", true);
    assert!(view.contains("0–1 s") && view.contains("mnemis.exe"));
    assert!(!view.contains("0–2 s"));
    let copy = dir.join("report.mnemis.json");
    let path = copy.to_str().unwrap();
    run(&["export", id, path], "", true);
    let bytes = fs::read_to_string(&copy).unwrap();
    assert!(!bytes.contains("mnemis.exe") && !bytes.contains(id) && !bytes.contains("Trial"));
    run(&["export", id, path], "", false);
    assert_eq!(fs::read_to_string(&copy).unwrap(), bytes);
    assert!(run(&["report", path], "", true).contains("points"));
    fs::remove_file(copy).unwrap();
    run(&["delete", id, "Second"], "", false);
    run(&["delete", id, "Trial measurement"], "", true);
    run(&["open", id], "", false);
    assert!(run(&["list"], "", true).contains("Second"));
    run(&["1", "--save", "Third"], "", true);
    assert!(run(&["list"], "", true).contains("Third"));
    let app = dir.join("Mnemis");
    fs::remove_file(app.join("history.sqlite3")).unwrap();
    fs::remove_dir(app).unwrap();
    fs::remove_dir(dir).unwrap();
}

#[test]
fn cli_help_follows_the_persisted_language_and_environment() {
    let english = Command::new(env!("CARGO_BIN_EXE_mnemis"))
        .arg("--help")
        .env("MNEMIS_LANG", "en")
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&english.stdout).contains("mnemis run --label"));
    let russian = Command::new(env!("CARGO_BIN_EXE_mnemis"))
        .arg("--help")
        .env("MNEMIS_LANG", "ru")
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&russian.stdout);
    assert!(text.contains("Использование") || text.contains("mnemis run --label"));
    assert!(text.contains("секунды") || text.contains("Секунды"));
    let version = Command::new(env!("CARGO_BIN_EXE_mnemis"))
        .arg("--version")
        .output()
        .unwrap();
    assert!(
        String::from_utf8_lossy(&version.stdout)
            .contains(&format!("Mnemis {}", env!("CARGO_PKG_VERSION")))
    );
    let dir = std::env::temp_dir().join(format!(
        "mnemis-cli-ru-{:032x}",
        mnemis::win::uuid().unwrap()
    ));
    fs::create_dir(&dir).unwrap();
    let ru = Command::new(env!("CARGO_BIN_EXE_mnemis"))
        .arg("2")
        .env("LOCALAPPDATA", &dir)
        .env("MNEMIS_LANG", "ru")
        .output()
        .unwrap();
    assert!(ru.status.success());
    let out = String::from_utf8_lossy(&ru.stdout);
    assert!(out.contains("CPU системы"), "{out}");
    let app = dir.join("Mnemis");
    let _ = fs::remove_file(app.join("history.sqlite3"));
    let _ = fs::remove_dir(app);
    let _ = fs::remove_dir(dir);
}
