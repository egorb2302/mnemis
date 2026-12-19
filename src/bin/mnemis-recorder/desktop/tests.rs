use super::*;
use mnemis::{
    history::History,
    win::{Frame, uuid},
};
use std::fs;
fn sample() -> Snapshot {
    let mut h = History::new().unwrap();
    for i in 0..5 {
        let start = i * 1_000_000;
        h.push(
            Frame {
                seq: i,
                start,
                end: start + 100,
                utc: 10 * start,
                cores: 4,
                system: Some([10 * i, 0, 5 * i]),
                rows: vec![mnemis::win::Raw {
                    pid: 42,
                    parent: 0,
                    name: "task".into(),
                    sample: Some((
                        7,
                        mnemis::win::Counters {
                            at: start + 1,
                            cpu: start,
                            mem: None,
                            io: None,
                        },
                    )),
                }],
                ..Default::default()
            },
            false,
        )
    }
    h.freeze(0, 4, None).unwrap()
}
fn blank() -> Reply {
    Reply {
        state: Value::Null,
        snapshot: None,
    }
}
#[test]
fn pin_during_refresh_and_repeat_save() -> mnemis::library::Result<()> {
    let dir = std::env::temp_dir().join(format!("mnemis-view-{:032x}", uuid()?));
    let mut c = Channel {
        report: None,
        tx: mpsc::sync_channel(1).0,
        session: "test".into(),
        hwnd: 0,
        dir: dir.clone(),
        cache: None,
        source: String::new(),
        previous: None,
        last_save: None,
        active: Arc::new(Mutex::new(true)),
    };
    let live = || Reply {
        snapshot: Some(sample()),
        ..blank()
    };
    let demo = c.respond(&Value::Null, blank(), "open", "demo", "", None)?;
    let rev = demo["view"]["revision"].as_str().unwrap();
    let selected = c.respond(
        &Value::Null,
        blank(),
        "inspect",
        "demo",
        rev,
        Some((15, 33)),
    )?;
    assert_eq!(selected["view"]["rows"][0]["pid"], 4101);
    assert_eq!(selected["view"]["rows"][0]["state"], "disappeared");
    for op in ["save", "label"] {
        assert!(
            c.respond(&Value::Null, blank(), op, "demo", rev, None)
                .is_err()
        )
    }
    assert!(!dir.exists());
    let data = c.respond(&Value::Null, live(), "live", "", "", None)?;
    let rev = data["view"]["revision"].as_str().unwrap();
    c.respond(&Value::Null, live(), "live", "", "", None)?;
    let range = Some((1, 3));
    let result = c.respond(&Value::Null, blank(), "inspect", "", rev, range)?;
    assert_eq!(result["view"]["from"], 1);
    assert_eq!(result["view"]["revision"], rev);
    assert!(
        c.respond(&Value::Null, blank(), "inspect", "", "unknown", range)
            .is_err()
    );
    let (tx, rx) = mpsc::sync_channel::<Call>(1);
    c.tx = tx;
    let dest = dir.clone();
    let worker = thread::spawn(move || {
        let mut recorder = Recorder::start(dest, true).unwrap();
        for _ in 0..2 {
            let call = rx.recv_timeout(Duration::from_secs(5)).unwrap();
            let Operation::Enqueue(snapshot) = call.op else {
                panic!()
            };
            recorder.enqueue(snapshot).unwrap();
            assert!(call.result.send(Ok(blank())).is_ok());
        }
    });
    let mut save = || c.respond(&Value::Null, blank(), "save", "", rev, range);
    let first = save()?;
    assert_eq!(first["accepted"], save()?["accepted"]);
    worker.join().unwrap();
    let db = Library::open(&dir)?;
    assert_eq!(db.list()?.len(), 1);
    assert_eq!(
        db.load(first["accepted"].as_str().unwrap())?.bounds(),
        (1, 3)
    );
    drop(db);
    let id = first["accepted"].as_str().unwrap();
    let saved = c.respond(&Value::Null, blank(), "open", id, "", None)?;
    let revision = saved["view"]["revision"].as_str().unwrap();
    let edit = json!({"key":"42-7","value":"Compile"});
    assert!(c.respond(&edit, blank(), "label", id, rev, range).is_err());
    assert!(
        c.respond(&edit, blank(), "label", "", revision, range)
            .is_err()
    );
    c.respond(&edit, blank(), "label", id, revision, range)?;
    let reopened = c.respond(&Value::Null, blank(), "open", id, "", None)?;
    assert_eq!(reopened["view"]["rows"][0]["label"], "Compile");
    let title = Library::open(&dir)?.list()?.remove(0).title;
    let export = c.respond(&Value::Null, blank(), "reportExport", id, revision, None)?;
    assert_eq!(export["report"]["own"], true);
    let path = dir.join("trial.json");
    c.respond(&json!({"file":path}), blank(), "reportSave", "", "", None)?;
    let duplicate = dir.join("again.json");
    assert!(
        c.respond(
            &json!({"file":duplicate}),
            blank(),
            "reportSave",
            "",
            "",
            None
        )
        .is_err()
    );
    assert!(!duplicate.exists());
    let mut guest = Channel::welcome()?;
    let report = guest.query(&json!({"op":"reportOpen","file":path}), true)?;
    assert_eq!(report["report"]["own"], false);
    assert!(!report.to_string().contains("Compile"));
    assert!(
        guest
            .query(&json!({"op":"reportSave","file":path}), true)
            .is_err()
    );
    guest.query(&json!({"op":"reportClose"}), true)?;
    assert!(guest.report.is_none());
    fs::remove_file(path)?;
    let change = json!({"original":title,"originalNote":"","title":"Review","note":"check","search":"compile","page":99});
    let listed = c.respond(&change, blank(), "annotate", id, "", None)?;
    assert_eq!(listed["page"], 0);
    assert_eq!(listed["items"][0]["note"], "check");
    assert!(
        c.respond(
            &json!({"original":"Review","originalNote":"check"}),
            blank(),
            "delete",
            id,
            "",
            None
        )
        .is_err()
    );
    let demo = c.respond(&Value::Null, blank(), "open", "demo", "", None)?;
    let rendered = demo.to_string();
    for marker in [id, "Review", "check", "Compile", "mnemis-view-", "\"task\""] {
        assert!(!rendered.contains(marker), "leaked {marker}");
    }
    assert!(c.previous.is_none());
    assert!(
        c.respond(&edit, blank(), "series", id, revision, range)
            .is_err()
    );
    let deleted = c.respond(
        &json!({"original":"Review","originalNote":"check","confirm":"Review"}),
        blank(),
        "delete",
        id,
        "",
        None,
    )?;
    assert_eq!(deleted["count"], 0);
    assert!(c.query(&json!({"op":"duration","value":8}), false).is_err());
    assert!(c.query(&json!({"op":"unknown"}), false).is_err());
    fs::remove_file(dir.join("history.sqlite3"))?;
    fs::remove_dir(dir)?;
    Ok(())
}
#[test]
fn card_projection_is_bounded_stale_checked_and_redacted() -> mnemis::library::Result<()> {
    let (tx, _rx) = mpsc::sync_channel(1);
    let snap = sample();
    let rev = format!("{:032x}", snap.id());
    let mut c = Channel {
        report: None,
        tx,
        session: "test".into(),
        hwnd: 0,
        dir: PathBuf::new(),
        cache: Some(snap),
        previous: None,
        last_save: None,
        active: Arc::new(Mutex::new(true)),
        source: "saved".into(),
    };
    let hidden = c.respond(
        &json!({"names": false}),
        blank(),
        "cardProject",
        "saved",
        &rev,
        Some((0, 4)),
    )?;
    let text = hidden["card"].to_string();
    assert!(!text.contains("task"), "{text}");
    assert_eq!(hidden["card"]["namesHidden"], true);
    assert_eq!(hidden["card"]["processes"][0]["alias"], "Process 1");
    let visible = c.respond(
        &json!({"names": true}),
        blank(),
        "cardProject",
        "saved",
        &rev,
        None,
    )?;
    assert!(visible["card"].to_string().contains("task"));
    let stale = c
        .respond(
            &json!({"names": false}),
            blank(),
            "cardProject",
            "saved",
            "old",
            None,
        )
        .err()
        .unwrap();
    assert_eq!(stale.code, "STALE_VIEW");
    let wrong_source = c
        .respond(
            &json!({"names": false}),
            blank(),
            "cardProject",
            "other",
            &rev,
            None,
        )
        .err()
        .unwrap();
    assert_eq!(wrong_source.code, "STALE_VIEW");
    let bad_range = c
        .respond(
            &json!({"names": false}),
            blank(),
            "cardProject",
            "saved",
            &rev,
            Some((1, 1)),
        )
        .err()
        .unwrap();
    assert_eq!(bad_range.code, "CARD_UNSUPPORTED");
    let empty_range = c
        .respond(
            &json!({"names": false}),
            blank(),
            "cardProject",
            "saved",
            &rev,
            Some((0, 99)),
        )
        .err()
        .unwrap();
    assert_eq!(empty_range.code, "CARD_UNSUPPORTED");
    c.source.clear();
    let live = c
        .respond(
            &json!({"names": false}),
            blank(),
            "cardProject",
            "",
            &rev,
            None,
        )
        .err()
        .unwrap();
    assert_eq!(live.code, "CARD_SAVE_FIRST");
    // Welcome mode allows only the clearly synthetic read-only demo card.
    let mut guest = Channel::welcome()?;
    guest.query(&json!({"op":"open","source":"demo"}), true)?;
    let card = guest.query(
        &json!({"op":"cardProject","source":"demo","names":false}),
        true,
    )?;
    assert_eq!(card["card"]["scope"], "snapshot");
    assert!(
        guest
            .query(&json!({"op":"cardProject","source":"saved"}), true)
            .is_err()
    );
    Ok(())
}

#[test]
fn what_changed_validates_source_revision_range_and_live_freeze() -> mnemis::library::Result<()> {
    let (tx, _rx) = mpsc::sync_channel(1);
    let snap = sample();
    let rev = format!("{:032x}", snap.id());
    let mut c = Channel {
        report: None,
        tx,
        session: "test".into(),
        hwnd: 0,
        dir: PathBuf::new(),
        cache: Some(snap),
        previous: None,
        last_save: None,
        active: Arc::new(Mutex::new(true)),
        source: String::new(),
    };
    let live = c.respond(&json!({}), blank(), "whatChanged", "", &rev, Some((0, 4)))?;
    assert_eq!(live["whatChanged"]["ok"], false);
    assert!(
        live["whatChanged"]["windows"].is_null()
            || live["whatChanged"]["reason"] == "insufficient_history"
    );
    let stale = c
        .respond(&json!({}), blank(), "whatChanged", "", "old", Some((0, 4)))
        .err()
        .unwrap();
    assert_eq!(stale.code, "STALE_VIEW");
    let missing = c
        .respond(&json!({}), blank(), "whatChanged", "", &rev, None)
        .err()
        .unwrap();
    assert_eq!(missing.code, "INVALID_RANGE");
    let mut guest = Channel::welcome()?;
    guest.query(&json!({"op":"open","source":"demo"}), true)?;
    let demo = guest.query(
        &json!({"op":"whatChanged","source":"demo","from":15,"to":30}),
        true,
    )?;
    assert_eq!(demo["whatChanged"]["ok"], true, "{}", demo);
    assert_eq!(demo["whatChanged"]["baseline"]["status"], "ok");
    Ok(())
}

#[test]
fn watch_bridge_validates_requests_and_lists_presets() -> mnemis::library::Result<()> {
    let dir = std::env::temp_dir().join(format!("mnemis-watch-chan-{:032x}", uuid()?));
    let draft = mnemis::watch::RuleDraft {
        title: "Listed rule".into(),
        enabled: false,
        target_kind: "basename".into(),
        target_name: "app.exe".into(),
        target_session: String::new(),
        scope: "instance".into(),
        condition: "cpu".into(),
        threshold: Some(50),
        duration_s: 5,
        before_s: 30,
        after_s: 10,
        cooldown_min: 5,
        notify: false,
    };
    let rule = Library::open(&dir)?.create_watch_rule(&draft)?;
    let (tx, _rx) = mpsc::sync_channel(1);
    let mut c = Channel {
        report: None,
        tx,
        session: "test".into(),
        hwnd: 0,
        dir: dir.clone(),
        cache: None,
        previous: None,
        last_save: None,
        active: Arc::new(Mutex::new(true)),
        source: String::new(),
    };
    let status = json!({"health":{"watch":{"degraded":false,"statuses":{}}}});
    let reply = Reply {
        state: status,
        snapshot: None,
    };
    let listed = c.respond(&json!({}), reply, "watchList", "", "", None)?;
    assert_eq!(listed["watch"]["degraded"], false);
    assert_eq!(listed["watch"]["rules"].as_array().unwrap().len(), 1);
    assert_eq!(listed["watch"]["rules"][0]["id"], rule.id.as_str());
    assert_eq!(listed["watch"]["presets"].as_array().unwrap().len(), 5);
    assert_eq!(listed["watch"]["config"]["enabled"], false);
    let stale = c
        .respond(
            &json!({"enabled":true,"expectedRevision":9}),
            Reply {
                state: json!({}),
                snapshot: None,
            },
            "watchConfig",
            "",
            "",
            None,
        )
        .err()
        .unwrap();
    assert_eq!(stale.code, "STALE_VIEW");
    let bad = c
        .respond(
            &json!({"draft":{"title":"Bad","targetKind":"basename","targetName":"a*.exe","scope":"instance","condition":"cpu","threshold":50,"durationS":5,"beforeS":30,"afterS":10,"cooldownMin":5}}),
            Reply {
                state: json!({}),
                snapshot: None
            },
            "watchCreate",
            "",
            "",
            None,
        )
        .err()
        .unwrap();
    assert_eq!(bad.code, "WATCH_INVALID");
    let mut guest = Channel::welcome()?;
    assert!(guest.query(&json!({"op":"watchList"}), true).is_err());
    let _ = std::fs::remove_file(dir.join("history.sqlite3"));
    let _ = std::fs::remove_dir(&dir);
    Ok(())
}

#[test]
fn watch_open_includes_ordinal_and_snapshot_id_for_coalesced_events() -> mnemis::library::Result<()>
{
    let dir = std::env::temp_dir().join(format!("mnemis-watch-open-{:032x}", uuid()?));
    let mut db = Library::open(&dir)?;
    db.set_watch_config(true, 0)?;
    let rule = db.create_watch_rule(&mnemis::watch::RuleDraft {
        title: "Coalesced".into(),
        enabled: true,
        target_kind: "basename".into(),
        target_name: "task".into(),
        target_session: String::new(),
        scope: "instance".into(),
        condition: "memory".into(),
        threshold: Some(50),
        duration_s: 5,
        before_s: 30,
        after_s: 10,
        cooldown_min: 5,
        notify: false,
    })?;
    let event = mnemis::watch::EventRow {
        rule_id: rule.id.clone(),
        rule_revision: rule.revision,
        rule_title: rule.title.clone(),
        metric: rule.condition.clone(),
        scope: rule.scope.clone(),
        threshold: rule.threshold,
        value: Some(70.0),
        onset_offset_us: Some(0),
        detection_offset_us: 1_000_000,
        last_seen_offset_us: None,
        first_missing_offset_us: None,
        shortened: false,
        coalesced: false,
        interrupted: false,
        truncated: false,
        target_name: Some(rule.target_name.clone()),
        target_key: None,
        notify: false,
    };
    let mut second = event.clone();
    second.rule_title = "Second coalesced rule".into();
    second.detection_offset_us = 3_000_000;
    second.coalesced = true;
    let saved = db.save_watch(&sample(), "Watch · Coalesced", &[event, second], false)?;
    let (tx, _rx) = mpsc::sync_channel(1);
    let mut c = Channel {
        report: None,
        tx,
        session: "test".into(),
        hwnd: 0,
        dir: dir.clone(),
        cache: None,
        previous: None,
        last_save: None,
        active: Arc::new(Mutex::new(true)),
        source: String::new(),
    };
    let opened = c.respond(&json!({}), blank(), "open", &saved.id, "", None)?;
    let events = opened["watchEvents"].as_array().unwrap();
    assert_eq!(events.len(), 2);
    assert_eq!(events[0]["ordinal"], 0);
    assert_eq!(events[1]["ordinal"], 1);
    assert_eq!(events[0]["snapshotId"], saved.id.as_str());
    assert_eq!(events[1]["snapshotId"], saved.id.as_str());
    assert_eq!(events[0]["detectionOffsetMs"], 1_000);
    assert_eq!(events[1]["detectionOffsetMs"], 3_000);
    assert_eq!(events[1]["ruleTitle"], "Second coalesced rule");
    assert_eq!(events[1]["coalesced"], true);
    assert!(events[1]["jumpFrom"].is_number() && events[1]["jumpTo"].is_number());
    drop(c);
    drop(db);
    fs::remove_file(dir.join("history.sqlite3"))?;
    fs::remove_dir(&dir)?;
    Ok(())
}

#[test]
fn reset_removes_only_app_records_and_settings() -> mnemis::library::Result<()> {
    let dir = std::env::temp_dir().join(format!("mnemis-reset-{:032x}", uuid()?));
    Settings::default().save(&dir)?;
    let mut snapshot = sample();
    snapshot.set_label((42, 7), Some("Test".into()))?;
    let mut db = Library::open(&dir)?;
    let saved = db.save(&snapshot, "Trial")?;
    db.annotate(&saved.id, "Trial", "", "Trial", "private")?;
    drop(db);
    fs::write(dir.join("unrelated"), b"keep")?;
    fs::write(dir.join("recorder.v1.tmp"), b"tmp")?;
    let stale = Settings::snapshot_ids(&dir)?;
    assert_eq!(stale, std::slice::from_ref(&saved.id));
    let second = Library::open(&dir)?.save(&sample(), "New")?;
    assert!(Settings::reset(&dir, &stale).is_err());
    Settings::read(&dir)?;
    let current = Settings::snapshot_ids(&dir)?;
    assert!(current.contains(&second.id) && current.contains(&saved.id));
    Settings::reset(&dir, &current)?;
    let db = Library::open(&dir)?;
    assert!(db.list()?.is_empty());
    assert!(db.note(&saved.id)?.is_empty());
    assert!(db.load(&saved.id).is_err());
    assert!(Settings::read(&dir).is_err());
    assert!(!dir.join("recorder.v1.tmp").exists());
    assert_eq!(fs::read(dir.join("unrelated"))?, b"keep");
    drop(db);
    fs::remove_file(dir.join("unrelated"))?;
    fs::remove_file(dir.join("history.sqlite3"))?;
    fs::remove_dir(dir)?;
    Ok(())
}
#[test]
#[ignore = "Synthetic demo bridge for the local frontend test"]
fn demo_bridge() -> mnemis::library::Result<()> {
    if std::env::var("MNEMIS_DEMO_TEST").as_deref() != Ok("1") {
        return Ok(());
    }
    use std::io::BufRead;
    let mut channel = Channel::welcome()?;
    for line in io::stdin().lock().lines() {
        let q: Value = serde_json::from_str(&line?)?;
        let reply = channel.query(&q, true)?;
        println!("MNEMIS_REPLY {reply}");
    }
    Ok(())
}
#[test]
fn structured_failure_codes_cover_disconnects_delays_and_stale_data() -> mnemis::library::Result<()>
{
    let (tx, _rx) = mpsc::sync_channel(1);
    let mut c = Channel {
        report: None,
        tx,
        session: "test".into(),
        hwnd: 1,
        dir: PathBuf::new(),
        cache: Some(sample()),
        previous: None,
        last_save: None,
        active: Arc::new(Mutex::new(true)),
        source: String::new(),
    };
    assert_eq!(
        c.query(&json!({"op":"status"}), false).err().unwrap().code,
        "RECORDER_CLOSED"
    );
    assert_eq!(
        c.query(&json!({"op":"unknown"}), false).err().unwrap().code,
        "INVALID_REQUEST"
    );
    let stale = c
        .respond(&json!({}), blank(), "inspect", "", "old", Some((0, 1)))
        .err()
        .unwrap();
    assert_eq!(stale.code, "STALE_VIEW");

    c.cache = None;
    c.source = "demo".into();
    let read_only = c
        .respond(&json!({}), blank(), "save", "demo", "", None)
        .err()
        .unwrap();
    assert_eq!(read_only.code, "DEMO_READ_ONLY");
    let reply = c
        .respond(&json!({}), blank(), "inspect", "demo", "", Some((0, 1)))
        .err();
    assert!(reply.is_some());
    let screen = blank();
    let (tx, _rx) = mpsc::sync_channel(0);
    let busy = Channel {
        report: None,
        tx,
        session: "busy".into(),
        hwnd: 0,
        dir: PathBuf::new(),
        cache: None,
        previous: None,
        last_save: None,
        active: Arc::new(Mutex::new(true)),
        source: String::new(),
    };
    let err = busy
        .control_with(Operation::Status, Duration::from_millis(50))
        .err()
        .unwrap();
    assert_eq!(err.code, "RECORDER_BUSY");
    let win = crate::window("Mnemis.FailureTest")?;
    let (tx, _rx) = mpsc::sync_channel(1);
    let silent = Channel {
        report: None,
        tx,
        session: "silent".into(),
        hwnd: win.0 as usize,
        dir: PathBuf::new(),
        cache: None,
        previous: None,
        last_save: None,
        active: Arc::new(Mutex::new(true)),
        source: String::new(),
    };
    let err = silent
        .control_with(Operation::Status, Duration::from_millis(60))
        .err()
        .unwrap();
    assert_eq!(err.code, "RECORDER_TIMEOUT");
    drop(win);
    drop(screen);
    let welcome = Channel::welcome()?;
    let mut input = Vec::new();
    wire::send(
        &mut input,
        &wire::packet(1, &welcome.session, json!({"op":"list"})),
        wire::REQUEST,
    )?;
    let mut output = Vec::new();
    assert!(welcome.serve(input.as_slice(), &mut output, true).is_err());
    let mut stream = output.as_slice();
    let hello = wire::receive(&mut stream, wire::RESPONSE)?;
    assert_eq!(hello["requestId"], 0);
    let reply = wire::receive(&mut stream, wire::RESPONSE)?;
    assert_eq!(reply["payload"]["code"], "WELCOME_REQUIRED");
    assert!(reply["payload"]["error"].is_string());
    Ok(())
}
#[test]
fn welcome_requires_explicit_consent_and_clean_exit() {
    for kind in [io::ErrorKind::BrokenPipe, io::ErrorKind::UnexpectedEof] {
        assert!(!welcome_result(Err(kind.into()), true).unwrap());
        assert!(welcome_result(Err(kind.into()), false).is_err());
    }
    assert!(welcome_result(Ok(true), false).is_err());
    assert!(!welcome_result(Ok(false), true).unwrap());
    assert!(welcome_result(Ok(true), true).unwrap());
}
#[test]
fn onboarding_only_allows_demo_until_explicit_consent() -> io::Result<()> {
    let mut c = Channel::welcome()?;
    for op in [
        "list", "delete", "pause", "label", "save", "annotate", "open", "shortcut", "duration",
    ] {
        assert!(
            c.query(&json!({"op":op,"source":"not-demo"}), true)
                .is_err()
        );
    }
    let demo = c
        .query(&json!({"op":"open","source":"demo"}), true)
        .unwrap();
    assert_eq!(demo["status"]["welcome"], true);
    assert_eq!(demo["view"]["to"], 60);
    for accepted in [false, true] {
        let c = Channel::welcome()?;
        let mut bytes = vec![];
        wire::send(
            &mut bytes,
            &wire::packet(1, &c.session, json!({"op":"consent","record":accepted})),
            wire::REQUEST,
        )?;
        assert_eq!(
            c.serve(bytes.as_slice(), io::sink(), true).unwrap_or(false),
            accepted
        );
    }
    Ok(())
}
#[test]
#[ignore = "Requires build.ps1 and Windows WebView2"]
fn reopen_real_window() -> mnemis::library::Result<()> {
    let ui = std::env::current_dir()?.join("target/release/mnemis-ui.exe");
    let id = uuid()?;
    let dir = std::env::temp_dir().join(format!("mnemis-window-{id:x}"));
    let win = window(&format!("Mnemis.WindowTest.{id:x}"))?;
    let mut app = App {
        reset_after_exit: None,
        desktop: None,
        recorder: Recorder::start(dir.clone(), false)?,
        dir,
        tray: Tray::new(win.0)?,
        settings: Settings::default(),
        restart: 0,
        exit_after_save: false,
        open_watch: false,
        launches: None,
    };
    let session = app.recorder.session();
    let cycles =
        std::env::var("MNEMIS_WINDOW_CYCLES").map_or(2, |value| value.parse::<usize>().unwrap());
    assert!((1..=20).contains(&cycles));
    for _ in 0..cycles {
        let start = app.recorder.frames();
        let mut desktop = Desktop::spawn(&app, ui.clone())?;
        for _ in 0..3 {
            let call = desktop.rx.recv_timeout(Duration::from_secs(15))?;
            assert_eq!(call.session, session);
            assert!(matches!(call.op, Operation::Preview));
            let reply = app.reply(call.op)?;
            if let Some(s) = &reply.snapshot {
                assert!(
                    s.view().ticks.back().unwrap().frame.seq < app.recorder.frames() as u64 + 10
                );
            }
            assert!(call.result.send(Ok(reply)).is_ok());
        }
        assert!(app.recorder.frames() > start);
        assert!(desktop.running());
        drop(desktop);
        assert_eq!(app.recorder.session(), session);
    }
    app.act(SAVE)?;
    let limit = Instant::now() + Duration::from_secs(8);
    while app.recorder.saving() {
        assert!(Instant::now() < limit);
        if let Some(result) = app.recorder.poll() {
            result?;
        }
        thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(app.recorder.completed(), 1);
    let dir = app.dir.clone();
    drop(app);
    let db = Library::open(&dir)?;
    let saved = db.list()?;
    assert_eq!(saved.len(), 1);
    db.load(&saved[0].id)?;
    drop(db);
    fs::remove_file(dir.join("history.sqlite3"))?;
    fs::remove_dir(dir)?;
    Ok(())
}
