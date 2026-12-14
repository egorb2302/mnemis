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
