use crate::{
    history::*,
    snapshot::{BUDGET, Snapshot},
    win::{Counters, Frame},
};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    io::{self, Read, Write},
};
fn bad() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "Snapshot is corrupt or the version is unsupported",
    )
}
trait Field: Sized {
    fn put(&self, w: &mut impl Write) -> io::Result<()>;
    fn get(r: &mut impl Read) -> io::Result<Self>;
}
macro_rules! number {
    ($t:ty) => {
        impl Field for $t {
            fn put(&self, w: &mut impl Write) -> io::Result<()> {
                w.write_all(&self.to_le_bytes())
            }
            fn get(r: &mut impl Read) -> io::Result<Self> {
                let mut a = [0; size_of::<Self>()];
                r.read_exact(&mut a)?;
                Ok(Self::from_le_bytes(a))
            }
        }
    };
}
number!(u8);
number!(u32);
number!(i32);
number!(u64);
number!(u128);
impl<T: Field> Field for Option<T> {
    fn put(&self, w: &mut impl Write) -> io::Result<()> {
        (self.is_some() as u8).put(w)?;
        if let Some(v) = self {
            v.put(w)?
        }
        Ok(())
    }
    fn get(r: &mut impl Read) -> io::Result<Self> {
        match u8::get(r)? {
            0 => Ok(None),
            1 => Ok(Some(T::get(r)?)),
            _ => Err(bad()),
        }
    }
}
impl<const N: usize> Field for [u64; N] {
    fn put(&self, w: &mut impl Write) -> io::Result<()> {
        for v in self {
            v.put(w)?
        }
        Ok(())
    }
    fn get(r: &mut impl Read) -> io::Result<Self> {
        let mut a = [0; N];
        for v in &mut a {
            *v = u64::get(r)?
        }
        Ok(a)
    }
}
fn count(r: &mut impl Read, max: usize) -> io::Result<usize> {
    let n = u32::get(r)? as usize;
    if n > max {
        return Err(bad());
    }
    Ok(n)
}
fn flag(r: &mut impl Read) -> io::Result<bool> {
    match u8::get(r)? {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(bad()),
    }
}
const MAGIC: &[u8; 8] = b"MNEMIS\0\x01";
impl Snapshot {
    pub(crate) fn encode(&self, w: &mut impl Write) -> io::Result<()> {
        macro_rules! fields {($($x:expr),+)=>{$(($x).put(w)?;)+}}
        w.write_all(MAGIC)?;
        let h = &self.data;
        fields!(
            self.id,
            h.id,
            self.from,
            self.to,
            self.marker,
            h.gaps,
            h.jumps,
            h.cards.len() as u32
        );
        let mut keys: Vec<_> = h.cards.keys().copied().collect();
        keys.sort_unstable_by_key(|k| (k.1, k.0));
        let mut ids = HashMap::new();
        for (i, k) in keys.iter().enumerate() {
            let c = &h.cards[k];
            fields!(k.0, k.1, c.name.len() as u32);
            w.write_all(c.name.as_bytes())?;
            let parent = c
                .parent
                .map(|p| ids.get(&p).copied().ok_or_else(bad))
                .transpose()?;
            fields!(parent, c.linked_at, c.last, c.absent, c.truncated as u8);
            ids.insert(*k, i as u32);
        }
        (h.ticks.len() as u32).put(w)?;
        for t in &h.ticks {
            let f = &t.frame;
            fields!(
                t.segment,
                f.seq,
                f.start,
                f.end,
                f.utc,
                f.offset,
                f.cores,
                f.system,
                f.ram,
                f.incomplete as u8,
                f.session_errors,
                f.open_us,
                t.unknown.len() as u32
            );
            for pid in &t.unknown {
                pid.put(w)?
            }
            (t.rows.len() as u32).put(w)?;
            for (k, v) in &t.rows {
                fields!(ids.get(k).ok_or_else(bad)?, v.at, v.cpu, v.mem, v.io);
            }
        }
        Ok(())
    }
    pub(crate) fn decode(r: &mut impl Read) -> io::Result<Self> {
        let mut magic = [0; 8];
        r.read_exact(&mut magic)?;
        if &magic != MAGIC {
            return Err(bad());
        }
        let id = u128::get(r)?;
        let session = u128::get(r)?;
        let from = u64::get(r)?;
        let to = u64::get(r)?;
        let marker = Option::<u64>::get(r)?;
        let gaps = u64::get(r)?;
        let jumps = u64::get(r)?;
        let mut size = 0;
        let mut charge = |n: usize| {
            size += n;
            if size > BUDGET { Err(bad()) } else { Ok(()) }
        };
        let mut cards = HashMap::new();
        let mut keys: Vec<Key> = vec![];
        for _ in 0..count(r, BUDGET / 320)? {
            let key = (u32::get(r)?, u64::get(r)?);
            let len = count(r, 1024)?;
            charge(320 + len)?;
            let mut bytes = vec![0; len];
            r.read_exact(&mut bytes)?;
            let name = String::from_utf8(bytes).map_err(|_| bad())?;
            let parent = Option::<u32>::get(r)?
                .map(|i| keys.get(i as usize).copied().ok_or_else(bad))
                .transpose()?;
            let c = Card {
                label: None,
                name,
                parent,
                linked_at: Option::get(r)?,
                last: u64::get(r)?,
                absent: Option::get(r)?,
                truncated: flag(r)?,
            };
            if parent.is_some_and(|p| p.1 >= key.1 || p.0 == key.0)
                || parent.is_some() != c.linked_at.is_some()
                || cards.insert(key, c).is_some()
            {
                return Err(bad());
            }
            keys.push(key);
        }
        let mut ticks: VecDeque<std::sync::Arc<Tick>> = VecDeque::new();
        for _ in 0..count(r, 1202)? {
            let segment = u64::get(r)?;
            let frame = Frame {
                seq: u64::get(r)?,
                start: u64::get(r)?,
                end: u64::get(r)?,
                utc: u64::get(r)?,
                offset: Option::get(r)?,
                cores: u32::get(r)?,
                system: Option::get(r)?,
                ram: Option::get(r)?,
                incomplete: flag(r)?,
                session_errors: u32::get(r)?,
                open_us: u64::get(r)?,
                rows: vec![],
            };
            if frame.end < frame.start
                || ticks.back().is_some_and(|p| {
                    p.frame.seq >= frame.seq || p.frame.end > frame.start || p.segment > segment
                })
            {
                return Err(bad());
            }
            let n = count(r, 4096)?;
            charge(size_of::<Tick>() + n * 4)?;
            let mut unknown = Vec::with_capacity(n);
            for _ in 0..n {
                unknown.push(u32::get(r)?)
            }
            let n = count(r, 4096 - n)?;
            charge(n * size_of::<(Key, Counters)>())?;
            let mut rows = Vec::with_capacity(n);
            let mut seen = HashSet::new();
            for _ in 0..n {
                let key = *keys.get(u32::get(r)? as usize).ok_or_else(bad)?;
                let v = Counters {
                    at: u64::get(r)?,
                    cpu: u64::get(r)?,
                    mem: Option::get(r)?,
                    io: Option::get(r)?,
                };
                if !(frame.start..=frame.end).contains(&v.at) || !seen.insert(key.0) {
                    return Err(bad());
                }
                rows.push((key, v))
            }
            ticks.push_back(std::sync::Arc::new(Tick {
                frame,
                segment,
                rows,
                unknown,
            }));
        }
        let data = History {
            id: session,
            ticks,
            cards,
            jumps,
            gaps,
            evicted: 0,
            pressure: false,
            size,
        };
        let (a, b) = data.interval(from, to)?;
        if b.segment - a.segment != gaps
            || marker.is_some_and(|m| m < b.frame.end || m - a.frame.start > 120_000_000)
            || r.read(&mut [0])? != 0
        {
            return Err(bad());
        }
        Ok(Self {
            id,
            from,
            to,
            marker,
            data,
        })
    }
}
