use crate::{
    history::{cpu, machine, pct, span},
    snapshot::Snapshot,
    win::uuid,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    io::{self, Read, Write},
    path::Path,
};
const MAX: usize = 32 << 20;
const SAFE: u64 = (1 << 53) - 1;
type N = Option<u64>;
type Row = (u64, N, N, N, N, N);
type Sample = (u64, u64, N, N, N, Vec<Row>);
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Process {
    id: u64,
    #[serde(deserialize_with = "Deserialize::deserialize")]
    parent_id: N,
    relation: String,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Report {
    format: String,
    version: u64,
    duration_ms: u64,
    processes: Vec<Process>,
    samples: Vec<Sample>,
    gaps: Vec<(u64, u64, String)>,
    marks: Vec<(u64, String)>,
}
fn bad() -> io::Error {
    io::Error::other("REPORT_INVALID · Invalid report format")
}
fn big() -> io::Error {
    io::Error::other("REPORT_TOO_LARGE · Report limit exceeded. Choose a shorter interval")
}
fn check(ok: bool) -> io::Result<()> {
    if ok { Ok(()) } else { Err(bad()) }
}
fn bp(v: Option<f64>) -> N {
    v.map(|p| (100. * p).round() as u64)
}
fn rounded(v: u64, unit: u64) -> u64 {
    v.saturating_add(unit / 2) / unit
}
fn preflight(buf: &[u8]) -> io::Result<usize> {
    if buf.len() > MAX {
        return Err(big());
    }
    let (mut depth, mut quoted, mut escape, mut rows, mut tuples, mut objects) =
        (0usize, false, false, 0, 0, 0);
    for &c in buf {
        if quoted {
            if escape {
                escape = false
            } else if c == b'\\' {
                escape = true
            } else if c == b'"' {
                quoted = false
            }
        } else if c == b'"' {
            quoted = true
        } else if c == b'[' || c == b'{' {
            depth += 1;
            if depth > 8 {
                return Err(big());
            }
            if depth == 5 && c == b'[' {
                rows += 1
            }
            if depth == 3 {
                if c == b'[' { tuples += 1 } else { objects += 1 }
            }
            if rows > 500000 || tuples > 3500 || objects > 10000 {
                return Err(big());
            }
        } else if c == b']' || c == b'}' {
            depth = depth.checked_sub(1).ok_or_else(bad)?;
        }
    }
    check(
        depth == 0
            && !quoted
            && buf.iter().copied().find(|c| !c.is_ascii_whitespace()) == Some(b'{'),
    )?;
    Ok(objects)
}
impl Report {
    pub fn parse(buf: &[u8]) -> io::Result<Self> {
        let objects = preflight(buf)?;
        let report: Self = serde_json::from_slice(buf).map_err(|_| bad())?;
        check(objects == report.processes.len())?;
        report.validate()?;
        Ok(report)
    }
    pub fn read(path: &Path) -> io::Result<Self> {
        let f =
            std::fs::File::open(path).map_err(|_| io::Error::other("Failed to open the report"))?;
        if !f.metadata()?.is_file() {
            return Err(bad());
        }
        let mut bytes = Vec::new();
        f.take(MAX as u64 + 1).read_to_end(&mut bytes)?;
        Self::parse(&bytes)
    }
    pub fn encode(&self) -> io::Result<Vec<u8>> {
        self.validate()?;
        let buf = serde_json::to_vec(self)?;
        if buf.len() > MAX {
            return Err(big());
        }
        Ok(buf)
    }
    pub fn save(&self, path: &Path) -> io::Result<()> {
        let bytes = self.encode()?;
        let mut file = std::fs::File::create_new(path)
            .map_err(|_| io::Error::other("Failed to create the report. Choose a new file name"))?;
        if file
            .write_all(&bytes)
            .and_then(|_| file.sync_all())
            .is_err()
        {
            drop(file);
            let _ = std::fs::remove_file(path);
            return Err(io::Error::other("Failed to write the report"));
        }
        Ok(())
    }
    fn validate(&self) -> io::Result<()> {
        check(self.format == "mnemis-report")?;
        if self.version > 1 {
            return Err(io::Error::other(
                "REPORT_NEWER · A newer Mnemis version is required",
            ));
        }
        check(
            self.version == 1
                && (1..=1200000).contains(&self.duration_ms)
                && !self.samples.is_empty(),
        )?;
        if self.samples.len() > 1500
            || self.gaps.len() > 1500
            || self.marks.len() > 500
            || self.processes.len() > 10000
        {
            return Err(big());
        }
        let mut parents = HashMap::new();
        for p in &self.processes {
            check(p.id > 0 && p.id <= SAFE && parents.insert(p.id, p.parent_id).is_none())?;
            check(matches!(
                (p.relation.as_str(), p.parent_id),
                ("root" | "unknown", None) | ("observed", Some(_))
            ))?;
        }
        let mut done = HashSet::new();
        for &id in parents.keys() {
            let mut current = Some(id);
            let mut path = HashSet::new();
            while let Some(k) = current {
                if done.contains(&k) {
                    break;
                }
                check(path.insert(k))?;
                current = *parents.get(&k).ok_or_else(bad)?;
            }
            done.extend(path);
        }
        let mut intervals = vec![];
        let mut count = 0;
        for (a, b, c, ram, k, rows) in &self.samples {
            check(c.unwrap_or(0) <= 10000 && k.unwrap_or(0) <= 10000 && ram.unwrap_or(0) <= SAFE)?;
            intervals.push((*a, *b));
            count += rows.len();
            if count > 500000 {
                return Err(big());
            }
            let mut seen = HashSet::new();
            for &(id, c, p, w, r, s) in rows {
                check(
                    parents.contains_key(&id)
                        && seen.insert(id)
                        && c.unwrap_or(0) <= 10000
                        && [p, w, r, s].into_iter().flatten().all(|n| n <= SAFE),
                )?;
            }
        }
        for (a, b, why) in &self.gaps {
            check(matches!(
                why.as_str(),
                "pause" | "sleep" | "missed" | "unavailable"
            ))?;
            intervals.push((*a, *b));
        }
        check(
            self.samples.windows(2).all(|p| p[0].0 < p[1].0)
                && self.gaps.windows(2).all(|p| p[0].0 < p[1].0),
        )?;
        intervals.sort_unstable();
        let mut end = 0;
        for (a, b) in intervals {
            check(a == end && a < b && b <= self.duration_ms)?;
            end = b
        }
        check(end == self.duration_ms)?;
        for (t, kind) in &self.marks {
            check(*t <= end && matches!(kind.as_str(), "manual" | "cpu" | "memory" | "commit"))?;
        }
        Ok(())
    }
    pub fn project(s: &Snapshot, from: u64, to: u64, automatic: u8) -> io::Result<Self> {
        check(from >= s.bounds().0 && to <= s.bounds().1 && from < to)?;
        let h = s.view();
        let (first, last) = h.interval(from, to)?;
        let zero = first.frame.start;
        let ms = |t: u64| rounded(t.saturating_sub(zero), 1000);
        let mut output = Self {
            format: "mnemis-report".into(),
            version: 1,
            duration_ms: ms(last.frame.start),
            processes: vec![],
            samples: vec![],
            gaps: vec![],
            marks: vec![],
        };
        let mut ids = HashMap::new();
        let mut used = HashSet::new();
        let mut previous = first;
        let mut count = 0;
        for t in h
            .ticks
            .iter()
            .filter(|t| t.frame.seq > from && t.frame.seq <= to)
        {
            let a = &previous.frame;
            let b = &t.frame;
            let (left, right) = (ms(a.start), ms(b.start));
            if previous.segment != t.segment {
                output.gaps.push((left, right, "missed".into()));
                previous = t;
                continue;
            }
            let old: HashMap<_, _> = previous.rows.iter().copied().collect();
            let same = a.cores == b.cores && b.cores > 0;
            let system = a
                .system
                .zip(b.system)
                .filter(|_| same)
                .and_then(|(x, y)| machine(x, y));
            let mut rows = vec![];
            for &(key, v) in &t.rows {
                count += 1;
                if count > 500000 {
                    return Err(big());
                }
                if !ids.contains_key(&key) {
                    if ids.len() >= 10000 {
                        return Err(big());
                    }
                    let mut id = uuid()? as u32 as u64;
                    while id == 0 || !used.insert(id) {
                        id = uuid()? as u32 as u64
                    }
                    ids.insert(key, id);
                }
                let old = old.get(&key).filter(|u| span(u.at, v.at).is_some());
                let cpu = old.filter(|_| same).and_then(|u| cpu(*u, v, b.cores));
                let mem = |i: usize| v.mem.map(|m| rounded(m[i], 1 << 20));
                let io = |i: usize| {
                    old.and_then(|u| v.io?[i].checked_sub(u.io?[i]))
                        .map(|n| rounded(n, 1024))
                };
                rows.push((ids[&key], bp(cpu), mem(0), mem(1), io(0), io(1)));
            }
            rows.sort_unstable_by_key(|r| r.0);
            output.samples.push((
                left,
                right,
                bp(system),
                b.ram.map(|m| rounded(m[0], 1 << 20)),
                bp(b.ram.and_then(|m| pct(m[2], m[3]))),
                rows,
            ));
            previous = t;
        }
        for (key, id) in &ids {
            let parent_id = h
                .cards
                .get(key)
                .and_then(|c| c.parent_at(last.frame.end))
                .and_then(|p| ids.get(&p))
                .copied();
            output.processes.push(Process {
                id: *id,
                parent_id,
                relation: if parent_id.is_some() {
                    "observed"
                } else {
                    "unknown"
                }
                .into(),
            });
        }
        output.processes.sort_unstable_by_key(|p| p.id);
        if to == s.bounds().1
            && let Some(marker) = s.marker()
        {
            let mark = ms(marker);
            if mark > output.duration_ms {
                output
                    .gaps
                    .push((output.duration_ms, mark, "unavailable".into()));
                output.duration_ms = mark;
            }
            for (flag, kind) in [(0, "manual"), (1, "cpu"), (2, "memory"), (4, "commit")] {
                if automatic == flag || automatic & flag != 0 {
                    output.marks.push((output.duration_ms, kind.into()));
                }
            }
        }
        output.validate()?;
        Ok(output)
    }
    pub fn preview(&self, index: usize, page: usize) -> Value {
        let index = index.min(self.samples.len() - 1);
        let s = &self.samples[index];
        let page = page.min(s.5.len().saturating_sub(1) / 100);
        let parents: HashMap<_, _> = self.processes.iter().map(|p| (p.id, p)).collect();
        let rows: Vec<_> =
            s.5.iter()
                .skip(page * 100)
                .take(100)
                .map(|row| json!([parents[&row.0], row]))
                .collect();
        let points: Vec<_> = self
            .samples
            .iter()
            .map(|s| (s.0, s.1, s.2, s.3, s.4))
            .collect();
        json!({"duration":self.duration_ms,"processes":self.processes.len(),"gaps":self.gaps,"marks":self.marks,"points":points,"rows":rows,"page":page,"count":s.5.len(),"index":index})
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    const GOOD: &str = r#"{"format":"mnemis-report","version":1,"durationMs":2000,"processes":[{"id":1,"parentId":null,"relation":"root"}],"samples":[[0,1000,2500,4096,5000,[[1,1250,512,256,1024,0]]],[1000,2000,7500,3900,5300,[[1,5000,610,320,2048,0]]]],"gaps":[],"marks":[[2000,"manual"]]}"#;
    #[test]
    fn strict_contract() {
        let r = Report::parse(GOOD.as_bytes()).unwrap();
        assert_eq!(r.preview(1, 0)["rows"][0][1][2], 610);
        let mut reversed: Value = serde_json::from_str(GOOD).unwrap();
        reversed["samples"].as_array_mut().unwrap().reverse();
        assert!(Report::parse(&serde_json::to_vec(&reversed).unwrap()).is_err());
        for (before, after) in [
            (
                r#"{"id":1,"parentId":null,"relation":"root"}"#,
                r#"[1,null,"root"]"#,
            ),
            ("\"version\":1", "\"version\":1,\"version\":1"),
            ("\"version\":1", "\"version\":2"),
            ("\"id\":1", "\"id\":1,\"name\":\"private\""),
            ("null,\"relation\":\"root\"", "1,\"relation\":\"observed\""),
            ("null,\"relation\":\"root\"", "2,\"relation\":\"observed\""),
            ("2500", "10001"),
            ("2500", "-1"),
            ("2500", "1.2"),
            ("2500", "NaN"),
            ("4096", "9007199254740992"),
            ("[1000,2000", "[900,2000"),
            ("1024,0", "1024,0,1"),
            ("1024,0]", "1024,0],[1,null,null,null,null,null]"),
            ("[1,1250", "[2,1250"),
            ("manual", "private"),
            ("[]", "[[10,100,\"pause\"]]"),
            ("[2000,", "[2001,"),
            ("null", "[[[[[[[[[0]]]]]]]]]"),
        ] {
            assert!(
                Report::parse(GOOD.replace(before, after).as_bytes()).is_err(),
                "{after}"
            )
        }
        assert!(Report::parse(&[]).is_err());
        assert!(Report::parse(&vec![0; MAX + 1]).is_err());
    }
    #[test]
    fn projection_uses_relative_time_new_aliases_and_nulls() {
        use crate::{
            history::History,
            win::{Counters, Frame, Raw},
        };
        let mut h = History::new().unwrap();
        for i in 0..=4 {
            let at = 100_000_000 + i * 1_000_000;
            h.push(
                Frame {
                    seq: i,
                    start: at,
                    end: at + 10,
                    utc: 133800000000000000 + i * 10_000_000,
                    cores: 4,
                    rows: vec![Raw {
                        pid: 12345,
                        parent: 0,
                        name: "private-path.exe".into(),
                        sample: Some((
                            8564927,
                            Counters {
                                at,
                                cpu: at,
                                mem: None,
                                io: None,
                            },
                        )),
                    }],
                    ..Default::default()
                },
                i == 3,
            );
        }
        let mut s = h.freeze(0, 4, Some(104_010_000)).unwrap();
        s.set_label((12345, 8564927), Some("private-label".into()))
            .unwrap();
        let a = Report::project(&s, 1, 4, 1).unwrap();
        let b = Report::project(&s, 1, 4, 1).unwrap();
        assert_ne!(a.processes[0].id, b.processes[0].id);
        assert_eq!(a.samples[0].0, 0);
        assert_eq!(a.samples[0].5[0].2, None);
        assert_eq!(a.samples[0].5[0].4, None);
        assert_eq!(a.gaps[0].0, 1000);
        assert_eq!(a.marks[0], (3010, "cpu".into()));
        assert!(Report::project(&s, 0, 2, 1).unwrap().marks.is_empty());
        let bytes = a.encode().unwrap();
        assert!(!String::from_utf8_lossy(&bytes).contains("private"));
        Report::parse(&bytes).unwrap();
    }
}
