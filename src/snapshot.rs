use crate::{
    history::*,
    win::{Counters, uuid},
};
use std::{
    collections::{HashMap, VecDeque},
    io::{self, Error, ErrorKind},
};
pub const BUDGET: usize = 16 << 20;
pub struct Snapshot {
    pub(crate) id: u128,
    pub(crate) from: u64,
    pub(crate) to: u64,
    pub(crate) marker: Option<u64>,
    pub(crate) data: History,
}
fn invalid(reason: &str) -> Error {
    Error::new(ErrorKind::InvalidInput, reason.to_owned())
}
impl Snapshot {
    pub fn set_label(&mut self, key: Key, value: Option<String>) -> io::Result<()> {
        self.data.check_label(key, value.as_deref())?;
        self.data.cards.get_mut(&key).unwrap().label = value;
        Ok(())
    }
    pub fn id(&self) -> u128 {
        self.id
    }
    pub fn bounds(&self) -> (u64, u64) {
        (self.from, self.to)
    }
    pub fn marker(&self) -> Option<u64> {
        self.marker
    }
    pub fn view(&self) -> &History {
        &self.data
    }
    pub fn measure(&self) -> (Mean, HashMap<Key, Stats>) {
        let (a, b) = self.data.interval(self.from, self.to).unwrap();
        self.data.range(a.frame.start, b.frame.end)
    }
}
impl History {
    pub fn overview(&self) -> io::Result<Snapshot> {
        let first = self
            .ticks
            .front()
            .ok_or_else(|| invalid("История пока пустая"))?;
        let last = self.ticks.back().unwrap();
        Ok(Snapshot {
            id: uuid()?,
            from: first.frame.seq,
            to: last.frame.seq,
            marker: None,
            data: History {
                id: self.id,
                ticks: self.ticks.clone(),
                cards: self.cards.clone(),
                jumps: self.jumps,
                gaps: last.segment - first.segment,
                evicted: self.evicted,
                pressure: self.pressure,
                size: self.size,
            },
        })
    }
    pub fn interval(&self, from: u64, to: u64) -> io::Result<(&Tick, &Tick)> {
        if from > to {
            return Err(invalid("Границы интервала перепутаны"));
        }
        let at = |s| {
            self.ticks
                .iter()
                .find(|t| t.frame.seq == s)
                .map(AsRef::as_ref)
                .ok_or_else(|| invalid("Граница отсутствует в истории"))
        };
        Ok((at(from)?, at(to)?))
    }
    pub fn recent(&self, marker: u64) -> io::Result<Snapshot> {
        self.recent_for(marker, 120)
    }
    pub fn recent_for(&self, marker: u64, seconds: u64) -> io::Result<Snapshot> {
        if !matches!(seconds, 30 | 60 | 120) {
            return Err(invalid("Допустимая длительность 30, 60 или 120 секунд"));
        }
        let mut eligible = self.ticks.iter().filter(|t| {
            t.frame.end <= marker && t.frame.start >= marker.saturating_sub(seconds * 1_000_000)
        });
        let first = eligible
            .next()
            .ok_or_else(|| invalid("Нет завершённых замеров за последние 120 секунд"))?;
        let last = eligible.next_back().unwrap_or(first);
        self.freeze(first.frame.seq, last.frame.seq, Some(marker))
    }
    pub fn freeze(&self, from: u64, to: u64, marker: Option<u64>) -> io::Result<Snapshot> {
        let (a, b) = self.interval(from, to)?;
        if marker.is_some_and(|m| m < b.frame.end || m.saturating_sub(a.frame.start) > 120_000_000)
        {
            return Err(invalid("Метка вне допустимого диапазона"));
        }
        let mut size = 0usize;
        let mut cards = HashMap::new();
        let mut ticks: VecDeque<std::sync::Arc<Tick>> = VecDeque::new();
        let limit = || invalid("Снимок превышает 16 МиБ. Выбери меньший интервал");
        let mut jumps = 0;
        for t in &self.ticks {
            let s = t.frame.seq;
            let visible = (from..=to).contains(&s);
            let guard = (s.checked_add(1) == Some(from) && t.segment == a.segment)
                || (marker.is_none() && to.checked_add(1) == Some(s) && t.segment == b.segment);
            if !visible && !guard {
                continue;
            }
            size += size_of::<Tick>()
                + t.rows.len() * size_of::<(Key, Counters)>()
                + t.unknown.len() * 4;
            if size > BUDGET {
                return Err(limit());
            }
            let mut copy = t.clone();
            if guard {
                let copy = std::sync::Arc::make_mut(&mut copy);
                let edge = if s < from { a } else { b };
                let keys: std::collections::HashSet<_> = edge.rows.iter().map(|r| r.0).collect();
                copy.rows.retain(|r| keys.contains(&r.0));
                copy.unknown.clear();
                for (_, v) in &mut copy.rows {
                    v.mem = None
                }
                copy.frame.ram = None;
            }
            if visible {
                if let Some(prev) = ticks.back() {
                    let p: &Tick = prev;
                    if p.frame.seq >= from
                        && (t.frame.utc as i128
                            - p.frame.utc as i128
                            - 10 * (t.frame.start as i128 - p.frame.start as i128))
                            .abs()
                            > 10_000_000
                    {
                        jumps += 1
                    }
                }
                for &(k, v) in &t.rows {
                    let mut next = Some(k);
                    for depth in 0..64 {
                        let Some(key) = next else { break };
                        if cards.contains_key(&key) {
                            break;
                        }
                        let source = self
                            .cards
                            .get(&key)
                            .ok_or_else(|| invalid("Нет карточки процесса"))?;
                        size +=
                            320 + source.name.len() + source.label.as_ref().map_or(0, String::len);
                        if size > BUDGET {
                            return Err(limit());
                        }
                        let mut c = source.clone();
                        c.last = 0;
                        c.absent = c.absent.filter(|t| *t <= b.frame.end);
                        c.parent = source.parent_at(b.frame.end);
                        if depth == 63 && c.parent.is_some() {
                            c.truncated = true;
                            c.parent = None
                        }
                        if c.parent.is_none() {
                            c.linked_at = None
                        }
                        next = c.parent;
                        cards.insert(key, c);
                    }
                    cards.get_mut(&k).unwrap().last = v.at;
                }
            }
            ticks.push_back(copy);
        }
        let data = History {
            id: self.id,
            ticks,
            cards,
            jumps,
            gaps: b.segment - a.segment,
            evicted: 0,
            pressure: false,
            size,
        };
        Ok(Snapshot {
            id: uuid()?,
            from,
            to,
            marker,
            data,
        })
    }
}
