use std::{io, mem::size_of, time::Instant};
use windows_sys::Win32::{
    Foundation::*,
    System::{
        Com::CoCreateGuid, Diagnostics::ToolHelp::*, ProcessStatus::*,
        RemoteDesktop::ProcessIdToSessionId, SystemInformation::GetSystemTimeAsFileTime,
        Threading::*, Time::*,
    },
};

struct Owned(HANDLE);
impl Drop for Owned {
    fn drop(&mut self) {
        unsafe {
            if CloseHandle(self.0) == 0 {
                eprintln!("CloseHandle failed");
            }
        }
    }
}
fn ticks(t: FILETIME) -> u64 {
    (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64
}
pub fn utc() -> u64 {
    unsafe {
        let mut v = FILETIME::default();
        GetSystemTimeAsFileTime(&mut v);
        ticks(v)
    }
}
fn offset() -> Option<i32> {
    unsafe {
        let mut z = TIME_ZONE_INFORMATION::default();
        let b = match GetTimeZoneInformation(&mut z) {
            0 => 0,
            1 => z.StandardBias,
            2 => z.DaylightBias,
            _ => return None,
        };
        Some(-z.Bias - b)
    }
}
fn session(pid: u32) -> Option<u32> {
    unsafe {
        let mut id = 0;
        (ProcessIdToSessionId(pid, &mut id) != 0).then_some(id)
    }
}
pub fn process_session(pid: u32) -> Option<u32> {
    session(pid)
}
pub fn current_session() -> Option<u32> {
    session(std::process::id())
}
pub fn creation_time(pid: u32) -> Option<u64> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return None;
        }
        let h = Owned(h);
        times(h.0).map(|(born, _)| born)
    }
}
pub fn handles() -> Option<u32> {
    unsafe {
        let mut n = 0;
        (GetProcessHandleCount(GetCurrentProcess(), &mut n) != 0).then_some(n)
    }
}
pub fn uuid() -> io::Result<u128> {
    unsafe {
        let mut g = windows_sys::core::GUID::default();
        if CoCreateGuid(&mut g) < 0 {
            return Err(io::Error::other("GUID unavailable"));
        }
        Ok(std::mem::transmute::<windows_sys::core::GUID, u128>(g))
    }
}
fn times(h: HANDLE) -> Option<(u64, u64)> {
    unsafe {
        let [mut c, mut e, mut k, mut u] = [FILETIME::default(); 4];
        if GetProcessTimes(h, &mut c, &mut e, &mut k, &mut u) == 0 || ticks(c) == 0 || ticks(e) != 0
        {
            return None;
        }
        Some((ticks(c), ticks(k).checked_add(ticks(u))?))
    }
}
pub fn own() -> (u64, u64) {
    times(unsafe { GetCurrentProcess() }).unwrap()
}
#[derive(Default, Clone, Copy, Debug)]
pub struct Counters {
    pub at: u64,
    pub cpu: u64,
    pub mem: Option<[u64; 2]>,
    pub io: Option<[u64; 2]>,
}
#[derive(Default, Clone)]
pub struct Raw {
    pub pid: u32,
    pub parent: u32,
    pub name: String,
    pub sample: Option<(u64, Counters)>,
}
#[derive(Default, Clone)]
pub struct Frame {
    pub seq: u64,
    pub start: u64,
    pub end: u64,
    pub utc: u64,
    pub offset: Option<i32>,
    pub cores: u32,
    pub system: Option<[u64; 3]>,
    pub ram: Option<[u64; 4]>,
    pub rows: Vec<Raw>,
    pub incomplete: bool,
    pub session_errors: u32,
    pub open_us: u64,
}
pub fn pages(p: u64, size: u64) -> Option<u64> {
    p.checked_mul(size)
}
fn ram() -> Option<[u64; 4]> {
    unsafe {
        let mut p = PERFORMANCE_INFORMATION::default();
        if GetPerformanceInfo(&mut p, size_of::<PERFORMANCE_INFORMATION>() as u32) == 0 {
            return None;
        }
        let b = |x: usize| pages(x as u64, p.PageSize as u64);
        Some([
            b(p.PhysicalAvailable)?,
            b(p.PhysicalTotal)?,
            b(p.CommitTotal)?,
            b(p.CommitLimit)?,
        ])
    }
}
fn system() -> Option<[u64; 3]> {
    unsafe {
        let [mut i, mut k, mut u] = [FILETIME::default(); 3];
        (GetSystemTimes(&mut i, &mut k, &mut u) != 0).then(|| [ticks(k), ticks(u), ticks(i)])
    }
}
pub struct Source {
    pub clock: Instant,
    id: u32,
}
impl Source {
    pub fn new() -> io::Result<Self> {
        Ok(Self {
            clock: Instant::now(),
            id: session(std::process::id()).ok_or_else(io::Error::last_os_error)?,
        })
    }
    pub fn now(&self) -> u64 {
        self.clock.elapsed().as_micros() as u64
    }
    fn sample(&self, pid: u32, f: &mut Frame) -> Option<(u64, Counters)> {
        unsafe {
            let t = self.now();
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            f.open_us += self.now() - t;
            if h.is_null() {
                return None;
            }
            let h = Owned(h);
            let (born, cpu) = times(h.0)?;
            if born > f.utc {
                return None;
            }
            let at = self.now();
            let mut mem = PROCESS_MEMORY_COUNTERS_EX::default();
            let m = (GetProcessMemoryInfo(
                h.0,
                (&raw mut mem).cast(),
                size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
            ) != 0)
                .then_some([mem.PrivateUsage as u64, mem.WorkingSetSize as u64]);
            let mut io = IO_COUNTERS::default();
            let bytes = (GetProcessIoCounters(h.0, &mut io) != 0)
                .then_some([io.ReadTransferCount, io.WriteTransferCount]);
            Some((
                born,
                Counters {
                    at,
                    cpu,
                    mem: m,
                    io: bytes,
                },
            ))
        }
    }
    pub fn read(&self, seq: u64) -> Frame {
        unsafe {
            let mut f = Frame {
                seq,
                start: self.now(),
                utc: utc(),
                system: system(),
                ram: ram(),
                offset: offset(),
                cores: if GetActiveProcessorGroupCount() == 1 {
                    GetActiveProcessorCount(0)
                } else {
                    0
                },
                incomplete: true,
                ..Default::default()
            };
            let h = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if h != INVALID_HANDLE_VALUE {
                let h = Owned(h);
                let mut e = PROCESSENTRY32W {
                    dwSize: size_of::<PROCESSENTRY32W>() as u32,
                    ..Default::default()
                };
                let mut ok = Process32FirstW(h.0, &mut e);
                while ok != 0 {
                    let pid = e.th32ProcessID;
                    if pid != 0 {
                        match session(pid) {
                            None => f.session_errors += 1,
                            Some(s) if s == self.id => {
                                if f.rows.len() == 4096 {
                                    break;
                                }
                                let len = e
                                    .szExeFile
                                    .iter()
                                    .position(|x| *x == 0)
                                    .unwrap_or(e.szExeFile.len());
                                let name = String::from_utf16_lossy(&e.szExeFile[..len]);
                                let sample = self.sample(pid, &mut f);
                                f.rows.push(Raw {
                                    pid,
                                    parent: e.th32ParentProcessID,
                                    name,
                                    sample,
                                });
                            }
                            _ => {}
                        }
                    }
                    ok = Process32NextW(h.0, &mut e);
                }
                f.incomplete =
                    ok != 0 || GetLastError() != ERROR_NO_MORE_FILES || f.session_errors != 0;
            }
            f.end = self.now();
            f
        }
    }
}
