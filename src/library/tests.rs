use super::*;
use crate::{history::*, win::*};
struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("mnemis-test-{:032x}", uuid().unwrap()));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(self.0.join("history.sqlite3"));
        let _ = std::fs::remove_dir(&self.0);
    }
}
fn fixture() -> Snapshot {
    let mut h = History::new().unwrap();
    for i in 0..=20 {
        let at = i * 1_000_000;
        let rows = (1..=100)
            .map(|p| Raw {
                pid: p,
                parent: p - 1,
                name: "task.exe".into(),
                sample: Some((
                    p as u64,
                    Counters {
                        at,
                        cpu: at,
                        mem: Some([10, 20]),
                        io: Some([at, 0]),
                    },
                )),
            })
            .collect();
        h.push(
            Frame {
                seq: i,
                start: at,
                end: at + 10,
                utc: at * 10,
                cores: 4,
                system: Some([10 * i, 0, 5 * i]),
                rows,
                ..Default::default()
            },
            i == 10,
        );
    }
    h.recent(20_000_100).unwrap()
}
#[test]
fn automatic_retention_preserves_manual_and_kept() -> Result<()> {
    let dir = Temp::new();
    let mut db = Library::open(&dir.0)?;
    let manual = db.save(&fixture(), "Manual")?;
    let first = db.save_auto(&fixture(), 1)?;
    assert!(db.save_auto(&fixture(), 2).is_err());
    db.update_auto(&first.id, 4, true)?;
    assert_eq!(db.auto_info(&first.id)?, Some((5, true, false)));
    db.keep(&first.id)?;
    for _ in 0..21 {
        db.db.execute("DELETE FROM auto_rate", [])?;
        db.save_auto(&fixture(), 2)?;
    }
    assert_eq!(db.list()?.len(), 22);
    db.db.execute("UPDATE incident SET captured=1", [])?;
    db.db.execute("DELETE FROM auto_rate", [])?;
    db.save_auto(&fixture(), 1)?;
    assert_eq!(db.list()?.len(), 3);
    db.load(&manual.id)?;
    db.load(&first.id)?;
    Ok(())
}
#[test]
fn automatic_rate_limit_and_manual_protection() -> Result<()> {
    let dir = Temp::new();
    let mut db = Library::open(&dir.0)?;
    let snap = |id: u128| {
        let mut s = fixture();
        s.id = id;
        s
    };
    db.save_auto(&snap(100), 1)?;
    assert_eq!(
        db.save_auto(&snap(101), 1).unwrap_err().to_string(),
        "Automatic snapshot limit"
    );
    let manual = db.save(&snap(200), "Manual during limit")?;
    db.load(&manual.id)?;
    db.db.execute("DELETE FROM auto_rate", [])?;
    for i in 102..108 {
        db.save_auto(&snap(i), 1)?;
        db.db.execute(
            "UPDATE auto_rate SET stamp = stamp - ?1",
            [301i64 * 10_000_000],
        )?;
    }
    assert_eq!(
        db.save_auto(&snap(109), 1).unwrap_err().to_string(),
        "Automatic snapshot limit"
    );
    let manual = db.save(&snap(201), "Manual at hour quota")?;
    db.load(&manual.id)?;
    assert!(db.list()?.iter().any(|e| e.title == "Manual at hour quota"));
    let now = utc();
    db.db.execute("DELETE FROM auto_rate", [])?;
    db.db.execute(
        "INSERT INTO auto_rate VALUES (?1)",
        [i64::try_from(now - 301 * 10_000_000)?],
    )?;
    db.save_auto(&snap(110), 1)?;
    Ok(())
}
#[test]
fn automatic_retention_enforces_count_size_and_age() -> Result<()> {
    let dir = Temp::new();
    let mut db = Library::open(&dir.0)?;
    let now = utc();
    let tx = db
        .db
        .transaction_with_behavior(TransactionBehavior::Immediate)?;
    for i in 0..6u64 {
        let id = format!("{i:032x}");
        tx.execute(
            "INSERT INTO incident VALUES (?1,?2,0,1,0,?3,zeroblob(32),1)",
            params![
                id,
                i64::try_from(now - (10 - i) * 10_000_000)?,
                (40u64 << 20) as i64
            ],
        )?;
        tx.execute("INSERT INTO automatic(id,reasons) VALUES (?1,1)", [&id])?;
        tx.execute("INSERT INTO metadata VALUES (?1,?2)", [&id, "auto"])?;
    }
    reserve_auto(&tx, now, 10 << 20, 128 << 20)?;
    let (count, bytes): (u64, u64) = tx.query_row(
        "SELECT count(*), coalesce(sum(bytes),0) FROM incident JOIN automatic USING(id) WHERE kept=0",
        [],
        |r| Ok((natural(r, 0)?, natural(r, 1)?)),
    )?;
    assert!(count <= 3, "{count}");
    assert!(bytes <= (128 << 20) + (10 << 20), "{bytes}");
    tx.execute("DELETE FROM auto_rate", [])?;
    tx.execute("UPDATE incident SET captured=1", [])?;
    tx.commit()?;
    db.db.execute("DELETE FROM auto_rate", [])?;
    db.save_auto(
        &{
            let mut s = fixture();
            s.id = 999;
            s
        },
        1,
    )?;
    let remaining = db.list()?.len();
    assert_eq!(remaining, 1);
    Ok(())
}
#[test]
fn concurrent_writers_serialize_without_losing_snapshots() -> Result<()> {
    let dir = Temp::new();
    Library::open(&dir.0)?;
    let handles: Vec<_> = (0..4)
        .map(|i| {
            let path = dir.0.clone();
            std::thread::spawn(move || -> std::result::Result<(), String> {
                let mut db = Library::open(&path).map_err(|e| e.to_string())?;
                db.save(&fixture(), &format!("Concurrent {i}"))
                    .map_err(|e| e.to_string())?;
                Ok(())
            })
        })
        .collect();
    for handle in handles {
        handle.join().unwrap()?;
    }
    let db = Library::open(&dir.0)?;
    assert_eq!(db.list()?.len(), 4);
    for entry in db.list()? {
        db.load(&entry.id)?;
    }
    Ok(())
}
#[test]
fn annotations_survive_restart_and_search_uses_local_labels() -> Result<()> {
    let dir = Temp::new();
    let mut db = Library::open(&dir.0)?;
    let mut s = fixture();
    s.set_label((1, 1), Some("Build".into()))?;
    let id = db.save(&s, "Original")?.id;
    assert!(db.annotate(&id, "stale", "", "Test", "").is_err());
    assert!(
        db.annotate(&id, "Original", "", "New", &"a".repeat(2001))
            .is_err()
    );
    db.annotate(&id, "Original", "", "Project", "First\nrun")?;
    assert!(
        db.annotate(&id, "Project", "", "Project", "overwrite")
            .is_err()
    );
    assert!(db.delete_checked(&id, "Project", "").is_err());
    drop(db);
    let mut db = Library::open(&dir.0)?;
    for query in ["project", "BUILD", "run"] {
        let (items, used) = db.search(query)?;
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].bytes, used)
    }
    assert!(db.delete(&id, "Original").is_err());
    assert_eq!(db.note(&id)?, "First\nrun");
    db.delete(&id, "Project")?;
    assert!(db.note(&id)?.is_empty());
    Ok(())
}
#[test]
fn nested_labels_are_private_to_each_snapshot() -> Result<()> {
    let dir = Temp::new();
    let mut db = Library::open(&dir.0)?;
    let mut live = fixture();
    let mut original = Vec::new();
    live.encode(&mut original)?;
    let root = (1, 1);
    let child = (2, 2);
    let leaf = (3, 3);
    for bad in ["", "  ", "a\nb", &"a".repeat(65)] {
        assert!(live.set_label(root, Some(bad.into())).is_err());
    }
    live.set_label(root, Some("Terminal".into()))?;
    live.set_label(child, Some("Build".into()))?;
    let id = db.save(&live, "Demo")?.id;
    live.set_label(root, None)?;
    assert_eq!(live.view().label_root(leaf, u64::MAX), Some(child));
    drop(db);
    let mut db = Library::open(&dir.0)?;
    let mut saved = db.load(&id)?;
    let data = crate::view::render(&saved, None, "build", 0)?;
    assert_eq!(data["rows"][1]["chain"], serde_json::json!([2, 3]));
    assert_eq!(data["rows"][0]["manual"], true);
    assert_eq!(data["rows"][1]["manual"], false);
    db.edit_label(&mut saved, child, None)?;
    assert_eq!(db.load(&id)?.view().label_root(leaf, u64::MAX), Some(root));
    db.edit_label(&mut saved, root, Some("Other".into()))?;
    assert!(db.save(&live, "Demo")?.existing);
    let loaded = db.load(&id)?;
    assert_eq!(loaded.view().cards[&root].label.as_deref(), Some("Other"));
    let mut after = Vec::new();
    loaded.encode(&mut after)?;
    assert_eq!(original, after);
    db.delete(&id, "Demo")?;
    assert_eq!(
        db.db
            .query_row("SELECT count(*) FROM process_label", [], |r| r
                .get::<_, i64>(0))?,
        0
    );
    Ok(())
}
#[test]
fn roundtrip_and_lost_ack() -> Result<()> {
    let dir = Temp::new();
    let mut l = Library::open(&dir.0)?;
    let s = fixture();
    let first = l.save(&s, "Measurement")?;
    assert!(first.bytes > CHUNK as u64);
    drop(l);
    let mut l = Library::open(&dir.0)?;
    assert!(l.save(&s, "Measurement")?.existing);
    assert_eq!(l.list()?.len(), 1);
    let copy = l.load(&first.id)?;
    assert_eq!(copy.marker(), s.marker());
    assert_eq!(copy.view().gaps, 1);
    assert_eq!(copy.view().cards[&(2, 2)].parent, Some((1, 1)));
    assert_eq!(copy.measure().1[&(1, 1)].cpu.us, 19_000_000);
    assert_eq!(copy.measure().0.avg(), Some(50.));
    assert!(l.delete(&first.id, "other").is_err());
    l.delete(&first.id, "Measurement")?;
    for t in ["incident", "incident_chunk", "metadata"] {
        assert_eq!(
            l.db.query_row(&format!("SELECT count(*) FROM {t}"), [], |r| r
                .get::<_, i64>(0))?,
            0
        )
    }
    Ok(())
}
#[test]
fn interrupted_transaction_preserves_old_data() -> Result<()> {
    let dir = Temp::new();
    let mut l = Library::open(&dir.0)?;
    let old = l.save(&fixture(), "original")?;
    l.db.execute_batch("CREATE TEMP TRIGGER fail BEFORE INSERT ON incident_chunk WHEN NEW.ordinal=1 BEGIN SELECT RAISE(ABORT,'fault'); END;")?;
    assert!(l.save(&fixture(), "interrupted").is_err());
    drop(l);
    let l = Library::open(&dir.0)?;
    assert_eq!(l.list()?.len(), 1);
    l.load(&old.id)?;
    Ok(())
}
#[test]
fn quota_and_space() -> Result<()> {
    let dir = Temp::new();
    let mut l = Library::open(&dir.0)?;
    let s = fixture();
    assert!(l.store(&s, "test", |_| Ok(0), QUOTA, None).is_err());
    assert!(l.store(&s, "test", available, 1, None).is_err());
    assert!(l.list()?.is_empty());
    let mut buf = Vec::new();
    s.encode(&mut buf)?;
    assert!(
        l.store(&s, "test", available, buf.len() as u64, None)?
            .warning
    );
    assert!(
        l.store(&fixture(), "test", available, buf.len() as u64, None)
            .is_err()
    );
    assert_eq!(l.list()?.len(), 1);
    Ok(())
}
#[test]
fn corruption_and_schema() -> Result<()> {
    let dir = Temp::new();
    let mut l = Library::open(&dir.0)?;
    let item = l.save(&fixture(), "test")?;
    l.db.execute_batch("UPDATE incident_chunk SET data=zeroblob(length(data)) WHERE ordinal=0")?;
    assert!(l.load(&item.id).is_err());
    l.db.execute_batch("PRAGMA user_version=9")?;
    drop(l);
    assert!(Library::open(&dir.0).is_err());
    let path = dir.0.join("history.sqlite3");
    let db = Connection::open(path)?;
    assert_eq!(version(&db)?, 9);
    db.execute_batch("PRAGMA user_version=0")?;
    drop(db);
    assert!(Library::open(&dir.0).is_err());
    Ok(())
}
#[test]
fn reject_bad_sizes_and_truncation() -> Result<()> {
    let mut buf = vec![];
    fixture().encode(&mut buf)?;
    for n in [0, 8, 90, buf.len() - 1] {
        assert!(Snapshot::decode(&mut &buf[..n]).is_err())
    }
    buf[81..85].fill(255);
    assert!(Snapshot::decode(&mut buf.as_slice()).is_err());
    Ok(())
}

#[test]
fn watch_config_rules_validation_limits_and_version_defaults_off() -> Result<()> {
    let t = Temp::new();
    let mut db = Library::open(&t.0)?;
    assert_eq!(db.watch_config()?, (false, 0));
    assert!(db.watch_rules()?.is_empty());
    assert!(db.set_watch_config(true, 9).is_err());
    let rev = db.set_watch_config(true, 0)?;
    assert_eq!(rev, 1);
    assert_eq!(db.watch_config()?, (true, 1));
    assert!(db.set_watch_config(false, 0).is_err());
    let draft = RuleDraft {
        title: "Build watch".into(),
        enabled: false,
        target_kind: "basename".into(),
        target_name: "msbuild.exe".into(),
        target_session: String::new(),
        scope: "tree".into(),
        condition: "memory".into(),
        threshold: Some(4096),
        duration_s: 10,
        before_s: 30,
        after_s: 10,
        cooldown_min: 5,
        notify: false,
    };
    let mut rules = vec![];
    for _ in 0..20 {
        rules.push(db.create_watch_rule(&draft)?);
    }
    assert!(db.create_watch_rule(&draft).is_err());
    assert!(
        db.duplicate_watch_rule(&rules[0].id, rules[0].revision)
            .is_err()
    );
    let updated = db.update_watch_rule(
        &rules[0].id,
        rules[0].revision,
        &RuleDraft {
            title: "Edited".into(),
            ..draft.clone()
        },
    )?;
    assert_eq!(updated.revision, 2);
    assert!(db.update_watch_rule(&rules[0].id, 1, &draft).is_err());
    assert!(
        db.update_watch_rule(
            &rules[0].id,
            2,
            &RuleDraft {
                target_name: "C:\\evil.exe".into(),
                ..draft.clone()
            }
        )
        .is_err()
    );
    assert!(db.set_watch_rule_enabled(&rules[0].id, 1, true).is_err());
    let enabled = db.set_watch_rule_enabled(&rules[0].id, 2, true)?;
    assert!(enabled.enabled && enabled.revision == 3);
    db.delete_watch_rule(&rules[1].id, 1)?;
    let copy = db.duplicate_watch_rule(&rules[0].id, 3)?;
    assert!(!copy.enabled && copy.revision == 1 && copy.id != rules[0].id);
    assert!(copy.title.starts_with("Copy of "));
    assert!(db.delete_watch_rule(&rules[2].id, 9).is_err());
    // A stored unreadable/invalid rule is surfaced instead of silently re-enabled.
    db.db.execute(
        "UPDATE watch_rule SET target_name='bad*.exe' WHERE id=?1",
        [&rules[3].id],
    )?;
    assert!(db.watch_rules().is_err());
    drop(db);
    // Simulate reopening after a version change: global watch defaults off, rules still present.
    let db = Library::open(&t.0)?;
    let (enabled_before, rev_before) = db.watch_config()?;
    assert!(enabled_before && rev_before == 1);
    db.db
        .execute("UPDATE watch_config SET app_version='0.3.0' WHERE id=1", [])?;
    drop(db);
    let db = Library::open(&t.0)?;
    let (enabled_after, rev_after) = db.watch_config()?;
    assert!(!enabled_after);
    assert_eq!(rev_after, 2);
    Ok(())
}

fn watch_event_for(rule: &Rule) -> EventRow {
    EventRow {
        rule_id: rule.id.clone(),
        rule_revision: rule.revision,
        rule_title: rule.title.clone(),
        metric: rule.condition.clone(),
        scope: rule.scope.clone(),
        threshold: rule.threshold,
        value: Some(70.0),
        onset_offset_us: Some(3_000_000),
        detection_offset_us: 5_000_000,
        last_seen_offset_us: None,
        first_missing_offset_us: None,
        shortened: false,
        coalesced: false,
        interrupted: false,
        truncated: false,
        target_name: Some(rule.target_name.clone()),
        target_key: None,
        notify: rule.notify,
    }
}

#[test]
fn watch_save_validates_state_inside_transaction_before_quota_and_insert() -> Result<()> {
    let t = Temp::new();
    let mut db = Library::open(&t.0)?;
    let draft = RuleDraft {
        title: "Guarded".into(),
        enabled: true,
        target_kind: "basename".into(),
        target_name: "task.exe".into(),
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
    let rule = db.create_watch_rule(&draft)?;
    let snap = fixture().view().overview()?;
    let mut event = watch_event_for(&rule);
    // Global opt-in off: rejected before any quota or snapshot write.
    let err = db
        .save_watch(
            &snap,
            "Watch · Guarded",
            std::slice::from_ref(&event),
            false,
        )
        .unwrap_err()
        .to_string();
    assert!(err.starts_with("WATCH_CANCELLED"), "{err}");
    assert!(db.list()?.is_empty());
    let stamps: u64 = db
        .db
        .query_row("SELECT count(*) FROM auto_rate", [], |r| natural(r, 0))?;
    assert_eq!(stamps, 0);
    // Global enabled, rule disabled: rejected, still no quota consumption.
    let rev = db.set_watch_config(true, 0)?;
    let disabled = db.set_watch_rule_enabled(&rule.id, rule.revision, false)?;
    let err = db
        .save_watch(
            &snap,
            "Watch · Guarded",
            std::slice::from_ref(&event),
            false,
        )
        .unwrap_err()
        .to_string();
    assert!(err.starts_with("WATCH_CANCELLED"), "{err}");
    assert!(db.list()?.is_empty());
    let stamps: u64 = db
        .db
        .query_row("SELECT count(*) FROM auto_rate", [], |r| natural(r, 0))?;
    assert_eq!(stamps, 0);
    // Enabled again with a newer revision makes the old revision stale.
    let enabled = db.set_watch_rule_enabled(&rule.id, disabled.revision, true)?;
    let err = db
        .save_watch(
            &snap,
            "Watch · Guarded",
            std::slice::from_ref(&event),
            false,
        )
        .unwrap_err()
        .to_string();
    assert!(err.starts_with("WATCH_CANCELLED"), "{err}");
    event.rule_revision = enabled.revision;
    // An edited rule must not accept the old revision either.
    let edited = db.update_watch_rule(
        &rule.id,
        enabled.revision,
        &RuleDraft {
            title: "Guarded edit".into(),
            ..draft.clone()
        },
    )?;
    let err = db
        .save_watch(
            &snap,
            "Watch · Guarded",
            std::slice::from_ref(&event),
            false,
        )
        .unwrap_err()
        .to_string();
    assert!(err.starts_with("WATCH_CANCELLED"), "{err}");
    event.rule_revision = edited.revision;
    // Full shared automatic quota does not turn a stale/cancelled job into LIMIT.
    db.db.execute(
        "INSERT INTO auto_rate VALUES (?1)",
        [i64::try_from(crate::win::utc())?],
    )?;
    let err = db
        .save_watch_checked(
            &snap,
            "Watch · Guarded",
            std::slice::from_ref(&event),
            false,
            Some((7, &std::sync::atomic::AtomicU64::new(8))),
        )
        .unwrap_err()
        .to_string();
    assert!(err.starts_with("WATCH_CANCELLED"), "{err}");
    assert!(db.list()?.is_empty());
    let stamps: u64 = db
        .db
        .query_row("SELECT count(*) FROM auto_rate", [], |r| natural(r, 0))?;
    assert_eq!(stamps, 1, "quota row must be untouched by a cancelled job");
    // Matching generation/state succeeds after clearing the simulated rate limit.
    db.db.execute("DELETE FROM auto_rate", [])?;
    let current = std::sync::atomic::AtomicU64::new(7);
    let saved = db.save_watch_checked(
        &snap,
        "Watch · Guarded",
        std::slice::from_ref(&event),
        false,
        Some((7, &current)),
    )?;
    assert_eq!(db.auto_kind(&saved.id)?, Some("watch".into()));
    // A deleted rule rejects even with a matching generation token.
    let mut snap2 = fixture().view().overview()?;
    snap2.id = 4242;
    db.delete_watch_rule(&edited.id, edited.revision)?;
    let current = std::sync::atomic::AtomicU64::new(7);
    let err = db
        .save_watch_checked(
            &snap2,
            "Watch · Deleted rule",
            std::slice::from_ref(&event),
            false,
            Some((7, &current)),
        )
        .unwrap_err()
        .to_string();
    assert!(err.starts_with("WATCH_CANCELLED"), "{err}");
    // Global opt-out rejects even when a rule row exists and is unchanged.
    let rule2 = db.create_watch_rule(&RuleDraft {
        title: "Second".into(),
        ..draft.clone()
    })?;
    let event2 = watch_event_for(&rule2);
    db.set_watch_config(false, rev)?;
    let mut snap3 = fixture().view().overview()?;
    snap3.id = 4243;
    let err = db
        .save_watch(&snap3, "Watch · Off", std::slice::from_ref(&event2), false)
        .unwrap_err()
        .to_string();
    assert!(err.starts_with("WATCH_CANCELLED"), "{err}");
    let db_after = Library::open(&t.0)?;
    assert_eq!(db_after.list()?.len(), 1);
    Ok(())
}

#[test]
fn watch_cooldown_persists_remaining_and_loads_after_restart() -> Result<()> {
    const S: u64 = 1_000_000;
    let t = Temp::new();
    let mut db = Library::open(&t.0)?;
    let draft = RuleDraft {
        title: "Long cooldown".into(),
        enabled: true,
        target_kind: "basename".into(),
        target_name: "task.exe".into(),
        target_session: String::new(),
        scope: "instance".into(),
        condition: "cpu".into(),
        threshold: Some(50),
        duration_s: 5,
        before_s: 30,
        after_s: 10,
        cooldown_min: 60,
        notify: false,
    };
    let rule = db.create_watch_rule(&draft)?;
    db.set_watch_config(true, 0)?;
    let snap = fixture().view().overview()?;
    let event = watch_event_for(&rule);
    db.save_watch(
        &snap,
        "Watch · Long cooldown",
        std::slice::from_ref(&event),
        false,
    )?;
    let stored: (u64, u64) = db.db.query_row(
        "SELECT cooldown_until,last_detection FROM watch_rule WHERE id=?1",
        [&rule.id],
        |r| Ok((natural(r, 0)?, natural(r, 1)?)),
    )?;
    let now = crate::win::utc();
    assert!(stored.0 >= now + 59 * 60 * 10_000_000, "deadline persisted");
    let (_, _, rules, cooldowns) = db.watch_state_with_cooldowns(now)?;
    assert_eq!(rules.len(), 1);
    let remaining = cooldowns
        .iter()
        .find(|(id, _)| id == &rule.id)
        .map(|(_, v)| *v)
        .expect("persisted cooldown is loaded");
    assert!(
        remaining > 59 * 60 * S,
        "about 60 minutes remain: {remaining}"
    );
    assert!(
        remaining <= 60 * 60 * S,
        "not longer than configured: {remaining}"
    );
    // Simulate a recorder restart six minutes later: the shared five-minute
    // automatic limit has expired, while the 60-minute rule cooldown still has 54 min.
    let six_minutes = 6 * 60 * 10_000_000u64;
    db.db.execute(
        "UPDATE watch_rule SET cooldown_until=cooldown_until-?1 WHERE id=?2",
        params![i64::try_from(six_minutes)?, &rule.id],
    )?;
    db.db.execute(
        "INSERT INTO auto_rate VALUES (?1)",
        [i64::try_from(now.saturating_sub(six_minutes))?],
    )?;
    let (_, _, _, cooldowns) = db.watch_state_with_cooldowns(now)?;
    let remaining = cooldowns
        .iter()
        .find(|(id, _)| id == &rule.id)
        .map(|(_, v)| *v)
        .expect("cooldown still active at minute 6");
    let fifty_four = 54 * 60 * S;
    assert!(
        remaining <= fifty_four && remaining > fifty_four - 5 * S,
        "about 54 minutes remain at minute 6: {remaining}"
    );
    // Expired persisted deadlines are not loaded.
    db.db.execute(
        "UPDATE watch_rule SET cooldown_until=?1 WHERE id=?2",
        params![i64::try_from(now.saturating_sub(1))?, &rule.id],
    )?;
    let (_, _, _, expired) = db.watch_state_with_cooldowns(now)?;
    assert!(expired.iter().all(|(id, _)| id != &rule.id));
    // Edits and enable toggles clear the persisted deadline consistently.
    db.db.execute(
        "UPDATE watch_rule SET cooldown_until=?1 WHERE id=?2",
        params![i64::try_from(now + 10 * 60 * 10_000_000)?, &rule.id],
    )?;
    let edited = db.update_watch_rule(
        &rule.id,
        rule.revision,
        &RuleDraft {
            title: "Edited cooldown".into(),
            ..draft.clone()
        },
    )?;
    let until: u64 = db.db.query_row(
        "SELECT cooldown_until FROM watch_rule WHERE id=?1",
        [&rule.id],
        |r| natural(r, 0),
    )?;
    assert_eq!(until, 0);
    let (_, _, _, after_edit) = db.watch_state_with_cooldowns(now)?;
    assert!(after_edit.iter().all(|(id, _)| id != &rule.id));
    db.db.execute(
        "UPDATE watch_rule SET cooldown_until=?1 WHERE id=?2",
        params![i64::try_from(now + 10 * 60 * 10_000_000)?, &rule.id],
    )?;
    let toggled = db.set_watch_rule_enabled(&rule.id, edited.revision, false)?;
    let until: u64 = db.db.query_row(
        "SELECT cooldown_until FROM watch_rule WHERE id=?1",
        [&rule.id],
        |r| natural(r, 0),
    )?;
    assert_eq!(until, 0);
    db.set_watch_rule_enabled(&rule.id, toggled.revision, true)?;
    Ok(())
}

#[test]
fn watch_save_events_share_quota_cascade_and_reset() -> Result<()> {
    let t = Temp::new();
    let mut db = Library::open(&t.0)?;
    let draft = RuleDraft {
        title: "Disappearance".into(),
        enabled: true,
        target_kind: "basename".into(),
        target_name: "task.exe".into(),
        target_session: String::new(),
        scope: "instance".into(),
        condition: "disappear".into(),
        threshold: None,
        duration_s: 1,
        before_s: 30,
        after_s: 10,
        cooldown_min: 5,
        notify: true,
    };
    let rule = db.create_watch_rule(&draft)?;
    db.set_watch_config(true, 0)?;
    let snap = fixture().view().overview()?;
    assert!(snap.marker().is_none());
    let events = vec![EventRow {
        rule_id: rule.id.clone(),
        rule_revision: rule.revision,
        rule_title: "Disappearance".into(),
        metric: "disappear".into(),
        scope: "instance".into(),
        threshold: None,
        value: None,
        onset_offset_us: Some(3000),
        detection_offset_us: 5000,
        last_seen_offset_us: Some(3000),
        first_missing_offset_us: Some(4000),
        shortened: false,
        coalesced: false,
        interrupted: false,
        truncated: false,
        target_name: Some("task.exe".into()),
        target_key: Some("1-1".into()),
        notify: true,
    }];
    let saved = db.save_watch(&snap, "Watch · Disappearance", &events, false)?;
    assert_eq!(db.auto_kind(&saved.id)?, Some("watch".into()));
    assert_eq!(db.auto_info(&saved.id)?, Some((0, false, false)));
    let listed = db.watch_events(&saved.id)?;
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].detection_offset_us, 5000);
    assert_eq!(listed[0].last_seen_offset_us, Some(3000));
    assert_eq!(listed[0].first_missing_offset_us, Some(4000));
    assert!(listed[0].notify);
    let recent = db.list_watch_events(10)?;
    assert_eq!(recent[0]["snapshotId"], saved.id.as_str());
    assert_eq!(recent[0]["detectionOffsetMs"], 5);
    assert_eq!(recent[0]["ruleTitle"], "Disappearance");
    // Watch captures share the automatic cooldown table with machine captures.
    assert!(db.save_auto(&fixture(), 1).is_err());
    // After the cooldown is moved back, a machine capture is allowed and consumes the next slot.
    db.db
        .execute("UPDATE auto_rate SET stamp=stamp-4000000000", [])?;
    db.save_auto(&fixture(), 1)?;
    assert!(db.save_auto(&fixture(), 1).is_err());
    // Manual save still works while automatic quota is exhausted.
    let manual = db.save(&fixture(), "Manual during watch limit")?;
    assert!(manual.bytes > 0);
    // Keep moves the watch capture to the manual quota.
    db.keep(&saved.id)?;
    assert_eq!(db.auto_info(&saved.id)?, Some((0, false, true)));
    // Report v1 and card projection remain anonymous and omit watch marks.
    let s = db.load(&saved.id)?;
    let report = crate::report::Report::project(&s, s.bounds().0, s.bounds().1, 0)?;
    assert!(report.preview(0, 0)["marks"].as_array().unwrap().is_empty());
    let card = crate::analysis::card_projection(s.view(), None, None, false)?;
    assert!(!card.to_string().contains("Disappearance"));
    assert!(!card.to_string().contains("task.exe"));
    // Deleting the rule preserves history; deleting the snapshot cascades events.
    db.delete_watch_rule(&rule.id, rule.revision)?;
    assert_eq!(db.watch_events(&saved.id)?.len(), 1);
    let title = db
        .list()?
        .into_iter()
        .find(|e| e.id == saved.id)
        .unwrap()
        .title;
    db.delete_checked(&saved.id, &title, "")?;
    assert!(db.watch_events(&saved.id)?.is_empty());
    // Reset clears snapshots, rules and disables the global opt-in.
    let ids = db.snapshot_ids()?;
    db.clear_snapshots(&ids)?;
    assert!(db.watch_rules()?.is_empty());
    assert!(!db.watch_config()?.0);
    Ok(())
}

#[test]
fn migration_from_030_schema_adds_watch_tables_and_keeps_version_one() -> Result<()> {
    let t = Temp::new();
    let path = t.0.join("history.sqlite3");
    {
        let c = Connection::open(&path)?;
        c.execute_batch(
            "CREATE TABLE incident(id TEXT PRIMARY KEY, captured INTEGER NOT NULL, first INTEGER NOT NULL, last INTEGER NOT NULL, gaps INTEGER NOT NULL, bytes INTEGER NOT NULL, digest BLOB NOT NULL, version INTEGER NOT NULL);
             CREATE TABLE incident_chunk(id TEXT REFERENCES incident ON DELETE CASCADE, ordinal INTEGER NOT NULL, data BLOB NOT NULL, PRIMARY KEY(id,ordinal)) WITHOUT ROWID;
             CREATE TABLE metadata(id TEXT PRIMARY KEY REFERENCES incident ON DELETE CASCADE, title TEXT NOT NULL);
             CREATE TABLE automatic(id TEXT PRIMARY KEY REFERENCES incident ON DELETE CASCADE, reasons INTEGER NOT NULL, interrupted INTEGER NOT NULL DEFAULT 0, kept INTEGER NOT NULL DEFAULT 0);
             CREATE TABLE auto_rate(stamp INTEGER NOT NULL);
             CREATE TABLE incident_note(id TEXT PRIMARY KEY REFERENCES incident ON DELETE CASCADE, body TEXT NOT NULL, updated INTEGER NOT NULL);
             CREATE TABLE process_label(id TEXT NOT NULL REFERENCES incident ON DELETE CASCADE, pid INTEGER NOT NULL, born INTEGER NOT NULL, name TEXT NOT NULL, updated INTEGER NOT NULL, PRIMARY KEY(id,pid,born)) WITHOUT ROWID;
             INSERT INTO incident VALUES('id1',999999999999999999,0,1,0,1,x'00',1);
             INSERT INTO metadata VALUES('id1','Old snapshot');
             INSERT INTO automatic(id,reasons,interrupted,kept) VALUES('id1',1,0,0);
             PRAGMA user_version=1;",
        )?;
    }
    let db = Library::open(&t.0)?;
    assert_eq!(db.auto_kind("id1")?, Some("machine".into()));
    assert_eq!(db.watch_config()?, (false, 0));
    assert!(db.watch_rules()?.is_empty());
    assert_eq!(db.list()?.len(), 1);
    // Opening again is idempotent and keeps prior state.
    let rev = {
        let mut d = Library::open(&t.0)?;
        d.set_watch_config(true, 0)?
    };
    assert_eq!(rev, 1);
    let reopened = Library::open(&t.0)?;
    assert_eq!(reopened.watch_config()?, (true, 1));
    Ok(())
}
