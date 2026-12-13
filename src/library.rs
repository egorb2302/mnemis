#[cfg(test)]
mod tests;
use crate::{
    snapshot::{BUDGET, Snapshot},
    win::utc,
};
use rusqlite::{Connection, OpenFlags, OptionalExtension, TransactionBehavior, params};
use sha2::{Digest, Sha256};
use std::{
    io,
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
};
use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const QUOTA: u64 = 512 << 20;
const CHUNK: usize = 64 << 10;
const CORRUPT: &str = "Нарушена целостность снимка";
const VERSION: &str = "Неподдерживаемая версия библиотеки. Данные не изменены";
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
        let root = std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA недоступен")?;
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
            "PRAGMA foreign_keys=ON; PRAGMA synchronous=FULL; PRAGMA trusted_schema=OFF;",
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
            "CREATE TABLE IF NOT EXISTS incident_note(id TEXT PRIMARY KEY REFERENCES incident ON DELETE CASCADE,body TEXT NOT NULL,updated INTEGER NOT NULL);
            CREATE TABLE IF NOT EXISTS process_label(
            id TEXT NOT NULL REFERENCES incident ON DELETE CASCADE,
            pid INTEGER NOT NULL, born INTEGER NOT NULL, name TEXT NOT NULL,
            updated INTEGER NOT NULL, PRIMARY KEY(id,pid,born)) WITHOUT ROWID;",
        )?;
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
                return Err("Достигнут предел в 500 меток".into());
            }
        }
        tx.commit()?;
        s.set_label(key, value)?;
        Ok(())
    }
    pub fn save(&mut self, s: &Snapshot, title: &str) -> Result<Receipt> {
        self.store(s, title, available, QUOTA)
    }
    fn store(
        &mut self,
        s: &Snapshot,
        title: &str,
        space: fn(&Path) -> io::Result<u64>,
        quota: u64,
    ) -> Result<Receipt> {
        let title = title.trim();
        if title.is_empty() || title.chars().count() > 120 || title.chars().any(char::is_control) {
            return Err(
                "Название должно содержать от 1 до 120 символов без управляющих знаков".into(),
            );
        }
        let id = format!("{:032x}", s.id());
        let mut buf = Vec::new();
        s.encode(&mut buf)?;
        let bytes = buf.len() as u64;
        if buf.len() > BUDGET {
            return Err("Слишком большой снимок".into());
        }
        let digest = Sha256::digest(&buf);
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let used: u64 = tx.query_row("SELECT coalesce(sum(bytes),0) FROM incident", [], |r| {
            natural(r, 0)
        })?;
        let prior: Option<Vec<u8>> = tx
            .query_row("SELECT digest FROM incident WHERE id=?1", [&id], |r| {
                r.get(0)
            })
            .optional()?;
        let existing = prior.is_some();
        let mut total = used;
        if let Some(old) = prior {
            if old != digest.as_slice() {
                return Err("Конфликт идентификаторов".into());
            }
        } else {
            total = used
                .checked_add(bytes)
                .filter(|n| *n <= quota)
                .ok_or("Лимит библиотеки исчерпан. Сохранённые снимки оставлены на месте")?;
            if space(&self.dir)? < bytes * 2 + (4 << 20) {
                return Err("Недостаточно места для записи и журнала".into());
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
        ).optional()?.ok_or("Снимок не найден или недоступен")?;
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
            return Err(
                "Название должно содержать от 1 до 120 символов без управляющих знаков".into(),
            );
        }
        if note.chars().count() > 2000
            || note
                .chars()
                .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
        {
            return Err("Заметка должна содержать до 2 000 символов без управляющих знаков".into());
        }
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if tx.execute(
            "UPDATE metadata SET title=?1 WHERE id=?2 AND title=?3 AND coalesce((SELECT body FROM incident_note WHERE id=?2),'')=?4",
            params![title, id, old,original_note],
        )? != 1
        {
            return Err("Снимок изменён или удалён. Обнови список".into());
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
            return Err("Слишком длинный запрос".into());
        }
        let mut entries = self.list()?;
        let used = entries.iter().map(|e| e.bytes).sum();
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
            return Err("Список снимков изменился. Сброс отменён.".into());
        }
        tx.execute("DELETE FROM incident", [])?;
        tx.commit()?;
        Ok(())
    }
    pub fn delete_checked(&mut self, id: &str, title: &str, original_note: &str) -> Result<()> {
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if tx.execute("DELETE FROM incident WHERE id=?1 AND EXISTS(SELECT 1 FROM metadata WHERE id=?1 AND title=?2) AND coalesce((SELECT body FROM incident_note WHERE id=?1),'')=?3",params![id,title,original_note])?!=1{return Err("Снимок изменён или удалён. Обнови список".into())}
        tx.commit()?;
        Ok(())
    }
}
