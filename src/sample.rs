use std::collections::HashMap;
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use sysinfo::{MINIMUM_CPU_UPDATE_INTERVAL, MemoryRefreshKind, System};

pub struct Capture {
    pub at: SystemTime,
    pub cpu: Option<f32>,
    pub used: u64,
    pub total: u64,
    pub rows: Vec<Row>,
}

pub struct Row {
    pub pid: u32,
    pub start: Option<u64>, // Unix microseconds, also used for selection identity.
    pub name: String,
    pub status: String,
    pub cpu: Option<f32>,
    pub rss: Option<u64>,
    pub runtime: Option<u64>,
}

type Identity = (u32, u64);

pub struct Sampler {
    system: System,
    last: Option<Instant>,
    ticks: HashMap<Identity, u64>,
    clock: u64,
}

impl Sampler {
    pub fn new() -> Self {
        Self {
            system: System::new(),
            last: None,
            ticks: HashMap::new(),
            clock: 0,
        }
    }

    pub fn capture(&mut self) -> Result<Capture, String> {
        let pids = pids()?;
        self.system
            .refresh_memory_specifics(MemoryRefreshKind::nothing().with_ram());
        let total = self.system.total_memory();
        let used = self.system.used_memory();
        if used == 0 || used > total {
            return Err("Cannot read system memory".into());
        }
        let ready = self
            .last
            .is_some_and(|last| last.elapsed() > MINIMUM_CPU_UPDATE_INTERVAL);
        self.system.refresh_cpu_usage();
        self.last = Some(Instant::now());
        let cpu = ready
            .then(|| self.system.global_cpu_usage())
            .filter(|v| (0.0..=100.0).contains(v));
        let at = SystemTime::now();
        let now = at
            .duration_since(UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_micros() as u64;
        // Task times and mach_absolute_time are both in Mach ticks, not nanoseconds.
        let clock = unsafe { mach_absolute_time() };
        let elapsed = if ready {
            clock.saturating_sub(self.clock)
        } else {
            0
        };
        self.clock = clock;
        let mut ticks = HashMap::with_capacity(pids.len());
        let mut rows = Vec::with_capacity(pids.len());
        for pid in pids {
            let mut task = Task::default();
            let size = size_of::<Task>() as i32;
            // SAFETY: integer-only buffers match the SDK layouts and byte counts below.
            if unsafe { proc_pidinfo(pid, PROC_PIDTASKALLINFO, 0, &raw mut task as _, size) }
                == size
            {
                let mut row = Row::new(pid, &task.name, &task.comm, task.status);
                row.rss = Some(task.resident);
                if let Some(start) = row.set_start(task.start, task.micros, now) {
                    let key = (row.pid, start);
                    // pti_total already includes live threads.
                    let current = task.user + task.system;
                    row.cpu = usage(&self.ticks, key, current, elapsed);
                    ticks.insert(key, current);
                }
                rows.push(row);
                continue;
            }
            // KERN_PROC_PID exposes BSD start time even when task access is denied.
            let mut mib = [CTL_KERN, KERN_PROC, KERN_PROC_PID, pid];
            let mut info: Kinfo = unsafe { std::mem::zeroed() };
            let mut len = size_of::<Kinfo>();
            if unsafe {
                sysctl(
                    mib.as_mut_ptr(),
                    4,
                    &raw mut info,
                    &mut len,
                    std::ptr::null_mut(),
                    0,
                )
            } == 0
                && len == size_of::<Kinfo>()
                && info.pid == pid
            {
                let mut row = Row::new(pid, &[], &info.comm, info.status as u32);
                row.set_start(info.seconds as u64, info.micros as u64, now);
                rows.push(row);
                continue;
            }
            let mut short = Short::default();
            let size = size_of::<Short>() as i32;
            if unsafe { proc_pidinfo(pid, PROC_PIDT_SHORTBSDINFO, 0, &raw mut short as _, size) }
                == size
            {
                rows.push(Row::new(pid, &[], &short.comm, short.status));
            }
        }
        self.ticks = ticks;
        if rows.is_empty() {
            return Err("Cannot read processes".into());
        }
        Ok(Capture {
            at,
            cpu,
            used,
            total,
            rows,
        })
    }
}

fn usage(
    previous: &HashMap<Identity, u64>,
    key: Identity,
    current: u64,
    elapsed: u64,
) -> Option<f32> {
    let delta = current.checked_sub(*previous.get(&key)?)?;
    (elapsed != 0).then(|| (100.0 * delta as f64 / elapsed as f64) as f32)
}

impl Row {
    fn set_start(&mut self, seconds: u64, micros: u64, now: u64) -> Option<u64> {
        if seconds == 0 || micros >= 1_000_000 {
            return None;
        }
        let start = seconds.checked_mul(1_000_000)?.checked_add(micros)?;
        self.start = Some(start);
        self.runtime = now.checked_sub(start).map(|us| us / 1_000_000);
        self.start
    }

    fn new(pid: i32, name: &[u8], comm: &[u8], status: u32) -> Self {
        let bytes = if matches!(name.first(), None | Some(0)) {
            comm
        } else {
            name
        };
        let name = bytes.split(|&b| b == 0).next().unwrap();
        let status = match status {
            1 => "Starting",
            // SRUN does not guarantee execution, nor does zero running threads prove sleep.
            2 => "Runnable",
            3 => "Sleeping",
            4 => "Stopped",
            5 => "Zombie",
            _ => "—",
        };
        Self {
            pid: pid as u32,
            name: String::from_utf8_lossy(name).into_owned(),
            status: status.into(),
            start: None,
            runtime: None,
            rss: None,
            cpu: None,
        }
    }
}

fn pids() -> Result<Vec<i32>, String> {
    // SAFETY: null requests a count; the second call is bounded by the allocated byte size.
    let count = unsafe { proc_listallpids(std::ptr::null_mut(), 0) };
    if count <= 0 {
        return Err("Cannot count processes".into());
    }
    let mut ids = vec![0; count as usize + 64];
    let bytes = size_of_val(ids.as_slice()) as i32;
    let n = unsafe { proc_listallpids(ids.as_mut_ptr(), bytes) };
    if n <= 0 || n as usize >= ids.len() {
        return Err("Cannot list processes".into());
    }
    ids.truncate(n as usize);
    Ok(ids)
}

const CTL_KERN: i32 = 1;
const KERN_PROC: i32 = 14;
const KERN_PROC_PID: i32 = 1;
const PROC_PIDTASKALLINFO: i32 = 2;
const PROC_PIDT_SHORTBSDINFO: i32 = 13;

// sysinfo's macOS process refresh reads KERN_PROCARGS2 even with cmd and environ disabled.
unsafe extern "C" {
    fn mach_absolute_time() -> u64;
    fn sysctl(
        mib: *mut i32,
        count: u32,
        old: *mut Kinfo,
        len: *mut usize,
        new: *mut std::ffi::c_void,
        size: usize,
    ) -> i32;
    fn proc_listallpids(buffer: *mut i32, size: i32) -> i32;
    fn proc_pidinfo(
        pid: i32,
        flavor: i32,
        arg: u64,
        buffer: *mut std::ffi::c_void,
        size: i32,
    ) -> i32;
}

#[repr(C)]
#[derive(Default)]
struct Task {
    flags: u32,
    status: u32,
    ids: [u32; 10],
    comm: [u8; 16],
    name: [u8; 32],
    misc: [u32; 5],
    nice: i32,
    start: u64,
    micros: u64,
    virtual_size: u64,
    resident: u64,
    user: u64,
    system: u64,
    thread_times: [u64; 2],
    counters: [i32; 12],
}

#[repr(C)]
#[derive(Default)]
struct Short {
    ids: [u32; 3],
    status: u32,
    comm: [u8; 16],
    misc: [u32; 8],
}

// arm64 sys/sysctl.h kinfo_proc: only these extern_proc fields are needed.
#[repr(C)]
struct Kinfo {
    seconds: i64,
    micros: i32,
    reserved: [u8; 24],
    status: i8,
    pid: i32,
    unused: [u8; 199],
    comm: [u8; 17],
    tail: [u8; 388],
}

const _: () = {
    use std::mem::offset_of;
    assert!(size_of::<Task>() == 232 && offset_of!(Task, resident) == 144);
    assert!(size_of::<Short>() == 64 && offset_of!(Short, comm) == 16);
    assert!(size_of::<Kinfo>() == 648 && offset_of!(Kinfo, status) == 36);
    assert!(offset_of!(Kinfo, pid) == 40 && offset_of!(Kinfo, comm) == 243);
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deltas_require_the_same_process() {
        let key = (42, 100_000_008);
        let old = HashMap::from([(key, 10)]);
        assert_eq!(usage(&old, (43, key.1), 20, 5), None);
        assert_eq!(usage(&old, (42, key.1 + 1), 20, 5), None);
        assert_eq!(usage(&old, key, 10, 5), Some(0.0));
        assert_eq!(usage(&old, key, 20, 5), Some(200.0));
        assert_eq!(usage(&old, key, 9, 5), None);
        assert_eq!(usage(&old, key, 20, 0), None);
    }

    #[test]
    fn restricted_process() {
        let row = Row::new(42, &[], b"example\0", 4);
        assert_eq!(row.name, "example");
        assert_eq!(row.status, "Stopped");
        assert!(row.start.is_none() && row.runtime.is_none());
        assert!(row.cpu.is_none() && row.rss.is_none());
    }

    #[test]
    fn bsd_only() {
        let mut row = Row::new(42, &[], b"example", 2);
        assert_eq!(row.status, "Runnable");
        assert_eq!(row.set_start(0, 0, 1), None);
        assert_eq!(row.set_start(1, 999_999, 2_000_000), Some(1_999_999));
        assert_eq!(row.runtime, Some(0));
        assert!(row.cpu.is_none() && row.rss.is_none());
        row.set_start(2, 1, 2_000_000);
        assert_eq!(row.runtime, None);
    }

    fn own(c: &Capture) -> &Row {
        c.rows.iter().find(|r| r.pid == std::process::id()).unwrap()
    }

    #[test]
    fn live() {
        let mut sampler = Sampler::new();
        let first = sampler.capture().unwrap();
        assert!(first.cpu.is_none() && first.rows.iter().all(|r| r.cpu.is_none()));
        assert!(first.used > 0 && first.used <= first.total);
        let row = own(&first);
        assert!(row.start.is_some() && row.runtime.is_some() && row.rss.is_some_and(|v| v > 0));
        assert!(!row.name.is_empty() && !row.status.is_empty());
        std::thread::sleep(MINIMUM_CPU_UPDATE_INTERVAL * 2);
        let next = sampler.capture().unwrap();
        assert!(next.at >= first.at && next.cpu.is_some());
        let row = own(&next);
        assert!(row.cpu.is_some_and(|v| v >= 0.0 && v.is_finite()));
        let resumed = Sampler::new().capture().unwrap();
        assert!(resumed.cpu.is_none() && resumed.rows.iter().all(|r| r.cpu.is_none()));
    }
}
