#[cfg(test)]
mod tests;
use crate::{
    snapshot::{BUDGET, Snapshot},
    watch::{EventRow, Rule, RuleDraft, WATCH_VERSION, validate_rule, validate_rule_fields},
    win::utc,
};
use rusqlite::{Connection, OpenFlags, OptionalExtension, TransactionBehavior, params};
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    io,
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};
use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
pub type LoadedWatchState = (bool, u64, Vec<Rule>, Vec<(String, u64)>);
const QUOTA: u64 = 512 << 20;
const CHUNK: usize = 64 << 10;
const CORRUPT: &str = "Snapshot integrity check failed";
const VERSION: &str = "Unsupported library version. Data unchanged";
pub struct Library {
    db: Connection,
    dir: PathBuf,
}
pub struct Entry {
    pub id: String,
    pub title: String,
    pub captured: u64,
    pub local_time: String,
    pub from: u64,
    pub to: u64,
    pub bytes: u64,
    pub gaps: u64,
}
#[derive(Debug)]
pub struct Receipt {
    pub id: String,
    pub bytes: u64,
    pub warning: bool,
    pub existing: bool,
}
fn available(dir: &Path) -> io::Result<u64> {
    let path: Vec<_> = dir.as_os_str().encode_wide().chain([0]).collect();
    let mut free = 0;
    if unsafe {
        GetDiskFreeSpaceExW(
            path.as_ptr(),
            &mut free,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(free)
}
fn natural(row: &rusqlite::Row<'_>, index: usize) -> rusqlite::Result<u64> {
    let v: i64 = row.get(index)?;
    v.try_into()
        .map_err(|_| rusqlite::Error::IntegralValueOutOfRange(index, v))
}
fn optional_natural(row: &rusqlite::Row<'_>, index: usize) -> rusqlite::Result<Option<u64>> {
    let v: Option<i64> = row.get(index)?;
    v.map(|n| {
        n.try_into()
            .map_err(|_| rusqlite::Error::IntegralValueOutOfRange(index, n))
    })
    .transpose()
}
fn manual_size(db: &Connection) -> Result<u64> {
    Ok(db.query_row("SELECT coalesce(sum(bytes),0) FROM incident WHERE id NOT IN (SELECT id FROM automatic WHERE kept=0)",[],|r|natural(r,0))?)
}
fn reserve_auto(db: &Connection, now: u64, bytes: u64, quota: u64) -> Result<()> {
    let sec = 10_000_000;
    db.execute(
        "DELETE FROM auto_rate WHERE stamp<=?1",
        [i64::try_from(now.saturating_sub(3600 * sec))?],
    )?;
    let (n, last): (u64, u64) = db.query_row(
        "SELECT count(*),coalesce(max(stamp),0) FROM auto_rate",
        [],
        |r| Ok((natural(r, 0)?, natural(r, 1)?)),
    )?;
    if n >= 6 || (n > 0 && now.saturating_sub(last) < 300 * sec) {
        return Err("Automatic snapshot limit".into());
    }
    db.execute("INSERT INTO auto_rate VALUES(?1)", [i64::try_from(now)?])?;
    let mut query=db.prepare("SELECT id,bytes,captured FROM incident JOIN automatic USING(id) WHERE kept=0 ORDER BY captured DESC,id DESC")?;
    let mut size = bytes;
    let mut expired = false;
    for (i, row) in query
        .query_map([], |r| {
            Ok((r.get::<_, String>(0)?, natural(r, 1)?, natural(r, 2)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?
        .into_iter()
        .enumerate()
    {
        let (id, len, at) = row;
        size = size.saturating_add(len);
        expired |= i >= 19 || size > quota || now.saturating_sub(at) >= 7 * 86400 * sec;
        if expired {
            db.execute("DELETE FROM incident WHERE id=?1", [id])?;
        }
    }
    Ok(())
}
fn validate_watch_transaction(
    tx: &Connection,
    events: &[EventRow],
    generation: Option<(u64, &AtomicU64)>,
) -> Result<()> {
    let enabled: i64 = tx.query_row("SELECT enabled FROM watch_config WHERE id=1", [], |r| {
        r.get(0)
    })?;
    if enabled == 0 {
        return Err("WATCH_CANCELLED · Process Watch is off".into());
    }
    if let Some((expected, current)) = generation
        && current.load(Ordering::SeqCst) != expected
    {
        return Err("WATCH_CANCELLED · Watch configuration changed".into());
    }
    let mut checked = HashSet::new();
    for e in events {
        if !checked.insert(e.rule_id.as_str()) {
            continue;
        }
        let rule: Option<(i64, u64)> = tx
            .query_row(
                "SELECT enabled,revision FROM watch_rule WHERE id=?1",
                [&e.rule_id],
                |r| Ok((r.get(0)?, natural(r, 1)?)),
            )
            .optional()?;
        match rule {
            Some((enabled, revision)) if enabled != 0 && revision == e.rule_revision => {}
            _ => {
                return Err("WATCH_CANCELLED · Watch rule is no longer active".into());
            }
        }
    }
    Ok(())
}
fn snapshot_ids(db: &Connection) -> Result<Vec<String>> {
    let mut statement = db.prepare("SELECT id FROM incident ORDER BY id")?;
    Ok(statement
        .query_map([], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}
fn version(db: &Connection) -> Result<i32> {
    Ok(db.query_row("PRAGMA user_version", [], |r| r.get(0))?)
}
impl Library {
    pub fn local() -> Result<Self> {
        let root = std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA unavailable")?;
        Self::open(Path::new(&root).join("Mnemis"))
    }
    pub fn open(dir: impl AsRef<Path>) -> Result<Self> {
        let dir = dir.as_ref().to_owned();
        std::fs::create_dir_all(&dir)?;
        let path = dir.join("history.sqlite3");
        if path.try_exists()? && path.metadata()?.len() != 0 {
            let read = Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
            let v = version(&read)?;
            if v != 1 {
                return Err(VERSION.into());
            }
        }
        let mut db = Connection::open(&path)?;
        db.execute_batch(
            "PRAGMA foreign_keys=ON; PRAGMA synchronous=FULL; PRAGMA trusted_schema=OFF; PRAGMA busy_timeout=3000;",
        )?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        match version(&tx)?{
0 if tx.query_row("SELECT count(*) FROM sqlite_master",[],|r|r.get::<_,i64>(0))?==0=>tx.execute_batch("
CREATE TABLE incident(id TEXT PRIMARY KEY, captured INTEGER NOT NULL, first INTEGER NOT NULL, last INTEGER NOT NULL, gaps INTEGER NOT NULL, bytes INTEGER NOT NULL, digest BLOB NOT NULL, version INTEGER NOT NULL);
CREATE INDEX recent ON incident(captured DESC);
CREATE TABLE incident_chunk(id TEXT REFERENCES incident ON DELETE CASCADE, ordinal INTEGER NOT NULL, data BLOB NOT NULL, PRIMARY KEY(id,ordinal)) WITHOUT ROWID;
CREATE TABLE metadata(id TEXT PRIMARY KEY REFERENCES incident ON DELETE CASCADE, title TEXT NOT NULL);
PRAGMA user_version=1;")?,
1=>(),
_=>return Err(VERSION.into())}
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS automatic(id TEXT PRIMARY KEY REFERENCES incident ON DELETE CASCADE, reasons INTEGER NOT NULL, interrupted INTEGER NOT NULL DEFAULT 0, kept INTEGER NOT NULL DEFAULT 0);
            CREATE TABLE IF NOT EXISTS auto_rate(stamp INTEGER NOT NULL);
            CREATE TABLE IF NOT EXISTS incident_note(id TEXT PRIMARY KEY REFERENCES incident ON DELETE CASCADE,body TEXT NOT NULL,updated INTEGER NOT NULL);
            CREATE TABLE IF NOT EXISTS process_label(
            id TEXT NOT NULL REFERENCES incident ON DELETE CASCADE,
            pid INTEGER NOT NULL, born INTEGER NOT NULL, name TEXT NOT NULL,
            updated INTEGER NOT NULL, PRIMARY KEY(id,pid,born)) WITHOUT ROWID;",
        )?;
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS watch_config(
               id INTEGER PRIMARY KEY CHECK(id=1),
               enabled INTEGER NOT NULL DEFAULT 0,
               schema INTEGER NOT NULL DEFAULT 1,
               revision INTEGER NOT NULL DEFAULT 0,
               app_version TEXT NOT NULL DEFAULT ''
             );
             CREATE TABLE IF NOT EXISTS watch_rule(
               id TEXT PRIMARY KEY,
               revision INTEGER NOT NULL,
               version INTEGER NOT NULL,
               title TEXT NOT NULL,
               enabled INTEGER NOT NULL DEFAULT 0,
               target_kind TEXT NOT NULL,
               target_name TEXT NOT NULL,
               target_session TEXT NOT NULL DEFAULT '',
               scope TEXT NOT NULL,
               condition TEXT NOT NULL,
               threshold INTEGER,
               duration_s INTEGER NOT NULL,
               before_s INTEGER NOT NULL,
               after_s INTEGER NOT NULL,
               cooldown_min INTEGER NOT NULL,
               notify INTEGER NOT NULL DEFAULT 0,
               created INTEGER NOT NULL,
               updated INTEGER NOT NULL,
               cooldown_until INTEGER NOT NULL DEFAULT 0,
               last_detection INTEGER,
               last_status TEXT,
               last_reason TEXT,
               last_value REAL
             );
             CREATE TABLE IF NOT EXISTS watch_event(
               snapshot_id TEXT NOT NULL REFERENCES incident(id) ON DELETE CASCADE,
               ordinal INTEGER NOT NULL,
               rule_id TEXT NOT NULL,
               rule_revision INTEGER NOT NULL,
               rule_title TEXT NOT NULL,
               metric TEXT NOT NULL,
               scope TEXT NOT NULL,
               threshold INTEGER,
               value REAL,
               onset_offset_us INTEGER,
               detection_offset_us INTEGER NOT NULL,
               last_seen_offset_us INTEGER,
               first_missing_offset_us INTEGER,
               shortened INTEGER NOT NULL DEFAULT 0,
               coalesced INTEGER NOT NULL DEFAULT 0,
               interrupted INTEGER NOT NULL DEFAULT 0,
               truncated INTEGER NOT NULL DEFAULT 0,
               target_name TEXT,
               target_key TEXT,
               notify INTEGER NOT NULL DEFAULT 0,
               PRIMARY KEY(snapshot_id,ordinal)
             ) WITHOUT ROWID;",
        )?;
        let has_kind = {
            let mut stmt = tx.prepare("PRAGMA table_info(automatic)")?;
            let rows = stmt.query_map([], |r| r.get::<_, String>(1))?;
            let mut found = false;
            for name in rows {
                if name? == "kind" {
                    found = true;
                    break;
                }
            }
            found
        };
        if !has_kind {
            tx.execute(
                "ALTER TABLE automatic ADD COLUMN kind TEXT NOT NULL DEFAULT 'machine'",
                [],
            )?;
        }
        let version_label = env!("CARGO_PKG_VERSION");
        let existing_watch: Option<String> = tx
            .query_row("SELECT app_version FROM watch_config WHERE id=1", [], |r| {
                r.get(0)
            })
            .optional()?;
        match existing_watch {
            None => {
                tx.execute(
                    "INSERT INTO watch_config(id,enabled,schema,revision,app_version) VALUES(1,0,1,0,?1)",
                    [version_label],
                )?;
            }
            Some(v) if v != version_label => {
                // Default off on upgrade/version change; stale rules never reactivate silently.
                tx.execute(
                    "UPDATE watch_config SET enabled=0, app_version=?1, revision=revision+1 WHERE id=1",
                    [version_label],
                )?;
            }
            Some(_) => {}
        }
        tx.execute("DELETE FROM incident WHERE captured<=?1 AND id IN (SELECT id FROM automatic WHERE kept=0)",[i64::try_from(utc().saturating_sub(7*86400*10_000_000))?])?;
        tx.commit()?;
        Ok(Self { db, dir })
    }
    pub fn edit_label(
        &mut self,
        s: &mut Snapshot,
        key: crate::history::Key,
        value: Option<String>,
    ) -> Result<()> {
        s.data.check_label(key, value.as_deref())?;
        let id = format!("{:032x}", s.id());
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.query_row("SELECT 1 FROM incident WHERE id=?1", [&id], |_| Ok(()))?;
        tx.execute(
            "DELETE FROM process_label WHERE id=?1 AND pid=?2 AND born=?3",
            params![id, key.0, i64::try_from(key.1)?],
        )?;
        if let Some(name) = &value {
            tx.execute(
                "INSERT INTO process_label VALUES (?1,?2,?3,?4,?5)",
                params![
                    id,
                    key.0,
                    i64::try_from(key.1)?,
                    name,
                    i64::try_from(utc())?
                ],
            )?;
            if tx.query_row(
                "SELECT count(*) FROM process_label WHERE id=?1",
                [&id],
                |r| r.get::<_, i64>(0),
            )? > 500
            {
                return Err("Limit of 500 labels reached".into());
            }
        }
        tx.commit()?;
        s.set_label(key, value)?;
        Ok(())
    }
    pub fn save(&mut self, s: &Snapshot, title: &str) -> Result<Receipt> {
        self.store_with(s, title, available, QUOTA, None, &[], false, None)
    }
    pub fn save_auto(&mut self, s: &Snapshot, reasons: u8) -> Result<Receipt> {
        self.store_with(
            s,
            &format!("Automatic · {}", crate::automatic::names(reasons)),
            available,
            128 << 20,
            Some((reasons, "machine")),
            &[],
            false,
            None,
        )
    }
    pub fn save_watch(
        &mut self,
        s: &Snapshot,
        title: &str,
        events: &[EventRow],
        interrupted: bool,
    ) -> Result<Receipt> {
        self.save_watch_checked(s, title, events, interrupted, None)
    }
    /// Worker-entry variant: validates the persisted watch state and the in-memory
    /// configuration generation inside the write transaction, before quota or inserts.
    pub fn save_watch_checked(
        &mut self,
        s: &Snapshot,
        title: &str,
        events: &[EventRow],
        interrupted: bool,
        generation: Option<(u64, &AtomicU64)>,
    ) -> Result<Receipt> {
        if events.is_empty() || events.len() > 128 {
            return Err("Watch event list is empty or too large".into());
        }
        if s.marker().is_some() {
            return Err("Watch snapshot must not carry a legacy capture marker".into());
        }
        for e in events {
            if e.rule_title.chars().count() > 64
                || e.rule_title.trim().is_empty()
                || e.rule_title.chars().any(char::is_control)
                || e.metric.len() > 32
                || e.scope.len() > 32
                || e.detection_offset_us > 120_000_000
                || e.onset_offset_us.is_some_and(|v| v > 120_000_000)
            {
                return Err("WATCH_INVALID · Invalid watch event metadata".into());
            }
        }
        self.store_with(
            s,
            title,
            available,
            128 << 20,
            Some((0, "watch")),
            events,
            interrupted,
            generation,
        )
    }
    pub fn auto_kind(&self, id: &str) -> Result<Option<String>> {
        Ok(self
            .db
            .query_row("SELECT kind FROM automatic WHERE id=?1", [id], |r| r.get(0))
            .optional()?)
    }
    pub fn watch_config(&self) -> Result<(bool, u64)> {
        let (enabled, revision): (i64, u64) = self.db.query_row(
            "SELECT enabled,revision FROM watch_config WHERE id=1",
            [],
            |r| Ok((r.get(0)?, natural(r, 1)?)),
        )?;
        Ok((enabled != 0, revision))
    }
    pub fn set_watch_config(&mut self, enabled: bool, expected_revision: u64) -> Result<u64> {
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let changed = tx.execute(
            "UPDATE watch_config SET enabled=?1,revision=revision+1 WHERE id=1 AND revision=?2",
            params![enabled as i64, i64::try_from(expected_revision)?],
        )?;
        if changed != 1 {
            return Err("Watch configuration changed. Refresh the list".into());
        }
        let revision: u64 =
            tx.query_row("SELECT revision FROM watch_config WHERE id=1", [], |r| {
                natural(r, 0)
            })?;
        tx.commit()?;
        Ok(revision)
    }
    fn rule_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Rule> {
        let threshold: Option<i64> = row.get(10)?;
        Ok(Rule {
            id: row.get(0)?,
            revision: natural(row, 1)?,
            version: row.get::<_, u32>(2)?,
            title: row.get(3)?,
            enabled: row.get::<_, i64>(4)? != 0,
            target_kind: row.get(5)?,
            target_name: row.get(6)?,
            target_session: row.get(7)?,
            scope: row.get(8)?,
            condition: row.get(9)?,
            threshold: threshold.map(u64::try_from).transpose().map_err(|_| {
                rusqlite::Error::IntegralValueOutOfRange(10, threshold.unwrap_or(0))
            })?,
            duration_s: natural(row, 11)?,
            before_s: natural(row, 12)?,
            after_s: natural(row, 13)?,
            cooldown_min: natural(row, 14)?,
            notify: row.get::<_, i64>(15)? != 0,
        })
    }
    const RULE_COLUMNS: &'static str = "id,revision,version,title,enabled,target_kind,target_name,target_session,scope,condition,threshold,duration_s,before_s,after_s,cooldown_min,notify";
    pub fn watch_rules(&self) -> Result<Vec<Rule>> {
        let mut stmt = self.db.prepare(&format!(
            "SELECT {} FROM watch_rule ORDER BY created,id",
            Self::RULE_COLUMNS
        ))?;
        let rules = stmt
            .query_map([], Self::rule_from_row)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        if rules.len() > crate::watch::MAX_RULES {
            return Err("WATCH_INVALID · More than 20 watch rules are stored".into());
        }
        for rule in &rules {
            validate_rule(rule).map_err(|e| e.to_string())?;
        }
        Ok(rules)
    }
    pub fn watch_state(&self) -> Result<(bool, u64, Vec<Rule>)> {
        let (enabled, revision) = self.watch_config()?;
        Ok((enabled, revision, self.watch_rules()?))
    }
    /// Persisted watch state plus remaining per-rule cooldowns converted from the
    /// stored UTC deadline onto the caller's process clock (microseconds).
    pub fn watch_state_with_cooldowns(&self, now_utc: u64) -> Result<LoadedWatchState> {
        let (enabled, revision) = self.watch_config()?;
        let rules = self.watch_rules()?;
        let mut stmt = self.db.prepare(
            "SELECT id,cooldown_until FROM watch_rule WHERE cooldown_until>?1 ORDER BY id",
        )?;
        let rows = stmt
            .query_map([i64::try_from(now_utc)?], |r| {
                Ok((r.get::<_, String>(0)?, natural(r, 1)?))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let cooldowns = rows
            .into_iter()
            .filter_map(|(id, until)| {
                let remaining_ticks = until.saturating_sub(now_utc);
                (remaining_ticks > 0).then(|| (id, remaining_ticks.saturating_add(9) / 10))
            })
            .collect();
        Ok((enabled, revision, rules, cooldowns))
    }
    fn insert_rule(&mut self, draft: &RuleDraft) -> Result<Rule> {
        validate_rule_fields(draft).map_err(|e| e.to_string())?;
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let count: u64 = tx.query_row("SELECT count(*) FROM watch_rule", [], |r| natural(r, 0))?;
        if count as usize >= crate::watch::MAX_RULES {
            return Err("Watch rule limit of 20 reached".into());
        }
        let id = format!("{:032x}", crate::win::uuid()?);
        let now = utc();
        tx.execute(
            "INSERT INTO watch_rule(id,revision,version,title,enabled,target_kind,target_name,target_session,scope,condition,threshold,duration_s,before_s,after_s,cooldown_min,notify,created,updated) VALUES (?1,1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?16)",
            params![
                id,
                WATCH_VERSION,
                draft.title,
                draft.enabled as i64,
                draft.target_kind,
                draft.target_name,
                draft.target_session,
                draft.scope,
                draft.condition,
                draft.threshold.map(i64::try_from).transpose()?,
                i64::try_from(draft.duration_s)?,
                i64::try_from(draft.before_s)?,
                i64::try_from(draft.after_s)?,
                i64::try_from(draft.cooldown_min)?,
                draft.notify as i64,
                i64::try_from(now)?,
            ],
        )?;
        tx.commit()?;
        Ok(Rule {
            id,
            revision: 1,
            version: WATCH_VERSION,
            title: draft.title.clone(),
            enabled: draft.enabled,
            target_kind: draft.target_kind.clone(),
            target_name: draft.target_name.clone(),
            target_session: draft.target_session.clone(),
            scope: draft.scope.clone(),
            condition: draft.condition.clone(),
            threshold: draft.threshold,
            duration_s: draft.duration_s,
            before_s: draft.before_s,
            after_s: draft.after_s,
            cooldown_min: draft.cooldown_min,
            notify: draft.notify,
        })
    }
    pub fn create_watch_rule(&mut self, draft: &RuleDraft) -> Result<Rule> {
        self.insert_rule(draft)
    }
    pub fn update_watch_rule(
        &mut self,
        id: &str,
        expected_revision: u64,
        draft: &RuleDraft,
    ) -> Result<Rule> {
        validate_rule_fields(draft).map_err(|e| e.to_string())?;
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let revision = expected_revision.saturating_add(1);
        let changed = tx.execute(
            "UPDATE watch_rule SET revision=?2,title=?3,enabled=?4,target_kind=?5,target_name=?6,target_session=?7,scope=?8,condition=?9,threshold=?10,duration_s=?11,before_s=?12,after_s=?13,cooldown_min=?14,notify=?15,updated=?16,cooldown_until=0,last_status=NULL,last_reason=NULL,last_value=NULL WHERE id=?1 AND revision=?17",
            params![
                id,
                i64::try_from(revision)?,
                draft.title,
                draft.enabled as i64,
                draft.target_kind,
                draft.target_name,
                draft.target_session,
                draft.scope,
                draft.condition,
                draft.threshold.map(i64::try_from).transpose()?,
                i64::try_from(draft.duration_s)?,
                i64::try_from(draft.before_s)?,
                i64::try_from(draft.after_s)?,
                i64::try_from(draft.cooldown_min)?,
                draft.notify as i64,
                i64::try_from(utc())?,
                i64::try_from(expected_revision)?,
            ],
        )?;
        if changed != 1 {
            return Err("Watch rule changed or deleted. Refresh the list".into());
        }
        tx.commit()?;
        Ok(Rule {
            id: id.to_owned(),
            revision,
            version: WATCH_VERSION,
            title: draft.title.clone(),
            enabled: draft.enabled,
            target_kind: draft.target_kind.clone(),
            target_name: draft.target_name.clone(),
            target_session: draft.target_session.clone(),
            scope: draft.scope.clone(),
            condition: draft.condition.clone(),
            threshold: draft.threshold,
            duration_s: draft.duration_s,
            before_s: draft.before_s,
            after_s: draft.after_s,
            cooldown_min: draft.cooldown_min,
            notify: draft.notify,
        })
    }
    pub fn set_watch_rule_enabled(
        &mut self,
        id: &str,
        expected_revision: u64,
        enabled: bool,
    ) -> Result<Rule> {
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let revision = expected_revision.saturating_add(1);
        let changed = tx.execute(
            "UPDATE watch_rule SET enabled=?3,revision=?2,updated=?4,cooldown_until=0,last_status=NULL,last_reason=NULL,last_value=NULL WHERE id=?1 AND revision=?5",
            params![
                id,
                i64::try_from(revision)?,
                enabled as i64,
                i64::try_from(utc())?,
                i64::try_from(expected_revision)?,
            ],
        )?;
        if changed != 1 {
            return Err("Watch rule changed or deleted. Refresh the list".into());
        }
        let rule = tx.query_row(
            &format!("SELECT {} FROM watch_rule WHERE id=?1", Self::RULE_COLUMNS),
            [id],
            Self::rule_from_row,
        )?;
        validate_rule(&rule).map_err(|e| e.to_string())?;
        tx.commit()?;
        Ok(rule)
    }
    pub fn delete_watch_rule(&mut self, id: &str, expected_revision: u64) -> Result<()> {
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let changed = tx.execute(
            "DELETE FROM watch_rule WHERE id=?1 AND revision=?2",
            params![id, i64::try_from(expected_revision)?],
        )?;
        if changed != 1 {
            return Err("Watch rule changed or deleted. Refresh the list".into());
        }
        tx.commit()?;
        Ok(())
    }
    pub fn duplicate_watch_rule(&mut self, id: &str, expected_revision: u64) -> Result<Rule> {
        let source = self
            .db
            .query_row(
                &format!("SELECT {} FROM watch_rule WHERE id=?1", Self::RULE_COLUMNS),
                [id],
                Self::rule_from_row,
            )
            .optional()?
            .ok_or("Watch rule changed or deleted. Refresh the list")?;
        validate_rule(&source).map_err(|e| e.to_string())?;
        if source.revision != expected_revision {
            return Err("Watch rule changed or deleted. Refresh the list".into());
        }
        let draft = source.disabled_copy();
        self.insert_rule(&draft)
    }
    pub fn watch_events(&self, id: &str) -> Result<Vec<EventRow>> {
        Ok(self
            .watch_events_with_ordinal(id)?
            .into_iter()
            .map(|(_, event)| event)
            .collect())
    }
    pub fn watch_events_with_ordinal(&self, id: &str) -> Result<Vec<(u64, EventRow)>> {
        let mut stmt = self.db.prepare(
            "SELECT ordinal,rule_id,rule_revision,rule_title,metric,scope,threshold,value,onset_offset_us,detection_offset_us,last_seen_offset_us,first_missing_offset_us,shortened,coalesced,interrupted,truncated,target_name,target_key,notify FROM watch_event WHERE snapshot_id=?1 ORDER BY ordinal",
        )?;
        let rows = stmt
            .query_map([id], |r| {
                Ok((
                    natural(r, 0)?,
                    r.get::<_, String>(1)?,
                    natural(r, 2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, Option<i64>>(6)?,
                    r.get::<_, Option<f64>>(7)?,
                    optional_natural(r, 8)?,
                    natural(r, 9)?,
                    optional_natural(r, 10)?,
                    optional_natural(r, 11)?,
                    r.get::<_, i64>(12)? != 0,
                    r.get::<_, i64>(13)? != 0,
                    r.get::<_, i64>(14)? != 0,
                    r.get::<_, i64>(15)? != 0,
                    r.get::<_, Option<String>>(16)?,
                    r.get::<_, Option<String>>(17)?,
                    r.get::<_, i64>(18)? != 0,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows
            .into_iter()
            .map(
                |(
                    ordinal,
                    rule_id,
                    rule_revision,
                    rule_title,
                    metric,
                    scope,
                    threshold,
                    value,
                    onset,
                    detection,
                    last_seen,
                    first_missing,
                    shortened,
                    coalesced,
                    interrupted,
                    truncated,
                    target_name,
                    target_key,
                    notify,
                )| {
                    (
                        ordinal,
                        EventRow {
                            rule_id,
                            rule_revision,
                            rule_title,
                            metric,
                            scope,
                            threshold: threshold.and_then(|v| u64::try_from(v).ok()),
                            value,
                            onset_offset_us: onset,
                            detection_offset_us: detection,
                            last_seen_offset_us: last_seen,
                            first_missing_offset_us: first_missing,
                            shortened,
                            coalesced,
                            interrupted,
                            truncated,
                            target_name,
                            target_key,
                            notify,
                        },
                    )
                },
            )
            .collect())
    }
    pub fn list_watch_events(&self, limit: usize) -> Result<Vec<serde_json::Value>> {
        let limit = limit.min(200) as i64;
        let mut stmt = self.db.prepare(
            "SELECT e.snapshot_id,e.ordinal,e.rule_id,e.rule_revision,e.rule_title,e.metric,e.scope,e.threshold,e.value,e.onset_offset_us,e.detection_offset_us,e.last_seen_offset_us,e.first_missing_offset_us,e.shortened,e.coalesced,e.interrupted,e.truncated,e.target_name,e.target_key,i.captured,datetime(i.captured/10000000-11644473600,'unixepoch','localtime'),m.title
             FROM watch_event e JOIN incident i ON i.id=e.snapshot_id JOIN metadata m ON m.id=e.snapshot_id
             ORDER BY i.captured DESC,e.ordinal ASC LIMIT ?1",
        )?;
        let rows = stmt
            .query_map([limit], |r| {
                Ok(serde_json::json!({
                    "snapshotId": r.get::<_, String>(0)?,
                    "ordinal": r.get::<_, i64>(1)?,
                    "ruleId": r.get::<_, String>(2)?,
                    "ruleRevision": natural(r, 3)?,
                    "ruleTitle": r.get::<_, String>(4)?,
                    "metric": r.get::<_, String>(5)?,
                    "scope": r.get::<_, String>(6)?,
                    "threshold": r.get::<_, Option<i64>>(7)?,
                    "value": r.get::<_, Option<f64>>(8)?,
                    "onsetOffsetMs": optional_natural(r, 9)?.map(|v| v / 1000),
                    "detectionOffsetMs": natural(r, 10)? / 1000,
                    "lastSeenOffsetMs": optional_natural(r, 11)?.map(|v| v / 1000),
                    "firstMissingOffsetMs": optional_natural(r, 12)?.map(|v| v / 1000),
                    "shortened": r.get::<_, i64>(13)? != 0,
                    "coalesced": r.get::<_, i64>(14)? != 0,
                    "interrupted": r.get::<_, i64>(15)? != 0,
                    "truncated": r.get::<_, i64>(16)? != 0,
                    "targetName": r.get::<_, Option<String>>(17)?,
                    "targetKey": r.get::<_, Option<String>>(18)?,
                    "captured": natural(r, 19)?,
                    "time": r.get::<_, String>(20)?,
                    "title": r.get::<_, String>(21)?,
                }))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }
    pub fn update_auto(&self, id: &str, reasons: u8, interrupted: bool) -> Result<()> {
        self.db.execute("UPDATE automatic SET reasons=reasons | ?2, interrupted=max(interrupted,?3) WHERE id=?1",params![id,reasons,interrupted])?;
        Ok(())
    }
    pub fn auto_info(&self, id: &str) -> Result<Option<(u8, bool, bool)>> {
        Ok(self
            .db
            .query_row(
                "SELECT reasons,interrupted,kept FROM automatic WHERE id=?1",
                [id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?)
    }
    pub fn keep(&mut self, id: &str) -> Result<()> {
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if tx.execute("UPDATE automatic SET kept=1 WHERE id=?1 AND kept=0", [id])? != 1 {
            return Err("Automatic snapshot unavailable".into());
        }
        if manual_size(&tx)? > QUOTA {
            return Err("No room in the manual library".into());
        }
        tx.commit()?;
        Ok(())
    }
    #[cfg(test)]
    fn store(
        &mut self,
        s: &Snapshot,
        title: &str,
        space: fn(&Path) -> io::Result<u64>,
        quota: u64,
        auto: Option<u8>,
    ) -> Result<Receipt> {
        self.store_with(
            s,
            title,
            space,
            quota,
            auto.map(|reasons| (reasons, "machine")),
            &[],
            false,
            None,
        )
    }
    #[allow(clippy::too_many_arguments)]
    fn store_with(
        &mut self,
        s: &Snapshot,
        title: &str,
        space: fn(&Path) -> io::Result<u64>,
        quota: u64,
        auto: Option<(u8, &str)>,
        watch_events: &[EventRow],
        interrupted: bool,
        watch_generation: Option<(u64, &AtomicU64)>,
    ) -> Result<Receipt> {
        let title = title.trim();
        if title.is_empty() || title.chars().count() > 120 || title.chars().any(char::is_control) {
            return Err("Title must contain 1 to 120 characters without control characters".into());
        }
        let id = format!("{:032x}", s.id());
        let mut buf = Vec::new();
        s.encode(&mut buf)?;
        let bytes = buf.len() as u64;
        if buf.len() > BUDGET {
            return Err("Snapshot too large".into());
        }
        let digest = Sha256::digest(&buf);
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if auto.is_some_and(|(_, kind)| kind == "watch") {
            validate_watch_transaction(&tx, watch_events, watch_generation)?;
        }
        let used = if auto.is_some() { 0 } else { manual_size(&tx)? };
        let prior: Option<Vec<u8>> = tx
            .query_row("SELECT digest FROM incident WHERE id=?1", [&id], |r| {
                r.get(0)
            })
            .optional()?;
        let existing = prior.is_some();
        let mut total = used;
        if let Some(old) = prior {
            if old != digest.as_slice() {
                return Err("Identifier conflict".into());
            }
        } else {
            if auto.is_some() {
                reserve_auto(&tx, utc(), bytes, quota)?;
            }
            total = used
                .checked_add(bytes)
                .filter(|n| *n <= quota)
                .ok_or("Library limit reached. Saved snapshots left in place")?;
            if space(&self.dir)? < bytes * 2 + (4 << 20) {
                return Err("Not enough space for the snapshot and journal".into());
            }
            tx.execute(
                "INSERT INTO incident VALUES (?1,?2,?3,?4,?5,?6,?7,1)",
                params![
                    id,
                    i64::try_from(utc())?,
                    i64::try_from(s.from)?,
                    i64::try_from(s.to)?,
                    i64::try_from(s.data.gaps)?,
                    i64::try_from(bytes)?,
                    digest.as_slice()
                ],
            )?;
            if let Some((reasons, kind)) = auto {
                tx.execute(
                    "INSERT INTO automatic(id,reasons,interrupted,kept,kind) VALUES (?1,?2,?3,0,?4)",
                    params![id, reasons, interrupted as i64, kind],
                )?;
            }
            tx.execute("INSERT INTO metadata VALUES (?1,?2)", params![id, title])?;
            let mut labels = tx.prepare("INSERT INTO process_label VALUES (?1,?2,?3,?4,?5)")?;
            let now = utc();
            for (key, c) in &s.data.cards {
                if let Some(name) = &c.label {
                    labels.execute(params![
                        id,
                        key.0,
                        i64::try_from(key.1)?,
                        name,
                        i64::try_from(now)?
                    ])?;
                }
            }
            let mut insert = tx.prepare("INSERT INTO incident_chunk VALUES (?1,?2,?3)")?;
            for (n, part) in buf.chunks(CHUNK).enumerate() {
                insert.execute(params![id, n as i64, part])?;
            }
            drop(insert);
            drop(labels);
            if !watch_events.is_empty() {
                let mut insert_event = tx.prepare(
                    "INSERT INTO watch_event(snapshot_id,ordinal,rule_id,rule_revision,rule_title,metric,scope,threshold,value,onset_offset_us,detection_offset_us,last_seen_offset_us,first_missing_offset_us,shortened,coalesced,interrupted,truncated,target_name,target_key,notify) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20)",
                )?;
                for (ordinal, e) in watch_events.iter().enumerate() {
                    insert_event.execute(params![
                        id,
                        ordinal as i64,
                        e.rule_id,
                        i64::try_from(e.rule_revision)?,
                        e.rule_title,
                        e.metric,
                        e.scope,
                        e.threshold.map(i64::try_from).transpose()?,
                        e.value,
                        e.onset_offset_us.map(i64::try_from).transpose()?,
                        i64::try_from(e.detection_offset_us)?,
                        e.last_seen_offset_us.map(i64::try_from).transpose()?,
                        e.first_missing_offset_us.map(i64::try_from).transpose()?,
                        e.shortened as i64,
                        e.coalesced as i64,
                        (e.interrupted || interrupted) as i64,
                        e.truncated as i64,
                        e.target_name,
                        e.target_key,
                        e.notify as i64,
                    ])?;
                }
                drop(insert_event);
                for e in watch_events {
                    let rule: Option<(u64, u64)> = tx
                        .query_row(
                            "SELECT revision,cooldown_min FROM watch_rule WHERE id=?1",
                            [&e.rule_id],
                            |r| Ok((natural(r, 0)?, natural(r, 1)?)),
                        )
                        .optional()?;
                    if let Some((revision, cooldown_min)) = rule
                        && revision == e.rule_revision
                    {
                        let until = utc().saturating_add(cooldown_min * 60 * 10_000_000);
                        tx.execute(
                            "UPDATE watch_rule SET cooldown_until=max(cooldown_until,?1),last_detection=?2,last_status='saved',last_reason='',last_value=?3 WHERE id=?4 AND revision=?5",
                            params![
                                i64::try_from(until)?,
                                i64::try_from(utc())?,
                                e.value,
                                e.rule_id,
                                i64::try_from(e.rule_revision)?,
                            ],
                        )?;
                    }
                }
            }
        }
        tx.commit()?;
        drop(buf);
        self.load(&id)?;
        Ok(Receipt {
            id,
            bytes,
            existing,
            warning: total >= quota * 4 / 5,
        })
    }
    pub fn load(&self, id: &str) -> Result<Snapshot> {
        let tx = self.db.unchecked_transaction()?;
        let (n,digest,version,from,to,gaps):(u64,Vec<u8>,u32,u64,u64,u64)=tx.query_row(
            "SELECT bytes,digest,version,first,last,gaps FROM incident WHERE id=?1 AND length(digest)=32",
            [id],|r|Ok((natural(r,0)?,r.get(1)?,r.get(2)?,natural(r,3)?,natural(r,4)?,natural(r,5)?))
        ).optional()?.ok_or("Snapshot not found or unavailable")?;
        let n = usize::try_from(n)?;
        if version != 1 {
            return Err(VERSION.into());
        }
        if !(1..=BUDGET).contains(&n) {
            return Err(CORRUPT.into());
        }
        let mut buf = Vec::with_capacity(n);
        {
            let mut q =
                tx.prepare("SELECT ordinal,data FROM incident_chunk WHERE id=?1 ORDER BY ordinal")?;
            let mut rows = q.query([id])?;
            let mut index = 0;
            while let Some(r) = rows.next()? {
                let block = r.get_ref(1)?.as_blob()?;
                if natural(r, 0)? != index
                    || block.is_empty()
                    || block.len() != CHUNK.min(n - buf.len())
                {
                    return Err(CORRUPT.into());
                }
                buf.extend_from_slice(block);
                index += 1;
            }
        }
        if buf.len() != n || Sha256::digest(&buf).as_slice() != digest {
            return Err(CORRUPT.into());
        }
        let mut s = Snapshot::decode(&mut buf.as_slice())?;
        if format!("{:032x}", s.id()) != id || s.bounds() != (from, to) || s.data.gaps != gaps {
            return Err(CORRUPT.into());
        }
        {
            let mut labels = tx.prepare(
                "SELECT pid,born,substr(name,1,65) FROM process_label WHERE id=?1 LIMIT 501",
            )?;
            let mut rows = labels.query([id])?;
            while let Some(row) = rows.next()? {
                s.set_label((row.get(0)?, natural(row, 1)?), Some(row.get(2)?))?;
            }
        }
        tx.commit()?;
        Ok(s)
    }
    pub fn note(&self, id: &str) -> Result<String> {
        Ok(self
            .db
            .query_row("SELECT body FROM incident_note WHERE id=?1", [id], |r| {
                r.get(0)
            })
            .optional()?
            .unwrap_or_default())
    }
    pub fn annotate(
        &mut self,
        id: &str,
        old: &str,
        original_note: &str,
        title: &str,
        note: &str,
    ) -> Result<()> {
        let title = title.trim();
        if title.is_empty() || title.chars().count() > 120 || title.chars().any(char::is_control) {
            return Err("Title must contain 1 to 120 characters without control characters".into());
        }
        if note.chars().count() > 2000
            || note
                .chars()
                .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
        {
            return Err(
                "Note must contain up to 2,000 characters without control characters".into(),
            );
        }
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if tx.execute(
            "UPDATE metadata SET title=?1 WHERE id=?2 AND title=?3 AND coalesce((SELECT body FROM incident_note WHERE id=?2),'')=?4",
            params![title, id, old,original_note],
        )? != 1
        {
            return Err("Snapshot changed or deleted. Refresh the list".into());
        }
        tx.execute(
            "INSERT OR REPLACE INTO incident_note VALUES (?1,?2,?3)",
            params![id, note, i64::try_from(utc())?],
        )?;
        tx.commit()?;
        Ok(())
    }
    pub fn search(&self, query: &str) -> Result<(Vec<Entry>, u64)> {
        if query.len() > 512 {
            return Err("Query too long".into());
        }
        let mut entries = self.list()?;
        let used = manual_size(&self.db)?;
        let needle = query.trim().to_lowercase();
        if !needle.is_empty() {
            let mut ids = std::collections::HashSet::<String>::new();
            let mut stmt = self.db.prepare(
                "SELECT id,name FROM process_label UNION ALL SELECT id,body FROM incident_note",
            )?;
            let mut rows = stmt.query([])?;
            while let Some(row) = rows.next()? {
                if row.get::<_, String>(1)?.to_lowercase().contains(&needle) {
                    ids.insert(row.get(0)?);
                }
            }
            entries.retain(|e| ids.contains(&e.id) || e.title.to_lowercase().contains(&needle));
        }
        Ok((entries, used))
    }
    pub fn list(&self) -> Result<Vec<Entry>> {
        let mut q=self.db.prepare("SELECT id,title,captured,first,last,bytes,gaps,datetime(captured/10000000-11644473600,'unixepoch','localtime') FROM incident JOIN metadata USING(id) ORDER BY captured DESC")?;
        Ok(q.query_map([], |r| {
            Ok(Entry {
                id: r.get(0)?,
                title: r.get(1)?,
                captured: natural(r, 2)?,
                local_time: r.get(7)?,
                from: natural(r, 3)?,
                to: natural(r, 4)?,
                bytes: natural(r, 5)?,
                gaps: natural(r, 6)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
    }
    pub fn delete(&mut self, id: &str, title: &str) -> Result<()> {
        let note = self.note(id)?;
        self.delete_checked(id, title, &note)
    }
    pub fn snapshot_ids(&self) -> Result<Vec<String>> {
        snapshot_ids(&self.db)
    }
    pub fn clear_snapshots(&mut self, expected: &[String]) -> Result<()> {
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if snapshot_ids(&tx)? != expected {
            return Err("Snapshot list changed. Reset canceled.".into());
        }
        tx.execute("DELETE FROM incident", [])?;
        tx.execute("DELETE FROM auto_rate", [])?;
        tx.execute("DELETE FROM watch_rule", [])?;
        tx.execute(
            "UPDATE watch_config SET enabled=0,revision=revision+1,app_version=?1 WHERE id=1",
            [env!("CARGO_PKG_VERSION")],
        )?;
        tx.commit()?;
        Ok(())
    }
    pub fn delete_checked(&mut self, id: &str, title: &str, original_note: &str) -> Result<()> {
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if tx.execute("DELETE FROM incident WHERE id=?1 AND EXISTS(SELECT 1 FROM metadata WHERE id=?1 AND title=?2) AND coalesce((SELECT body FROM incident_note WHERE id=?1),'')=?3",params![id,title,original_note])?!=1{return Err("Snapshot changed or deleted. Refresh the list".into())}
        tx.commit()?;
        Ok(())
    }
}
