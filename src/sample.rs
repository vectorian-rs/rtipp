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
    pub start: Option<u64>,
    pub name: String,
    pub status: String,
    pub cpu: Option<f32>,
    pub rss: Option<u64>,
    pub runtime: Option<u64>,
}

type Identity = (u32, u64, u64);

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
            .as_secs();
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
            // SAFETY: the two integer-only buffers match their sys/proc_info.h flavors and sizes.
            if unsafe { proc_pidinfo(pid, PROC_PIDTASKALLINFO, 0, &raw mut task as _, size) }
                == size
            {
                let mut row = Row::new(pid, &task.name, &task.comm, task.status);
                row.rss = Some(task.resident);
                if task.status == 2 && task.running == 0 {
                    row.status = "Sleeping".into();
                }
                if task.start != 0 {
                    row.start = Some(task.start);
                    row.runtime = now.checked_sub(task.start);
                    let key = (pid, task.start, task.micros);
                    let current = task.user + task.system;
                    row.cpu = usage(&self.ticks, key, current, elapsed);
                    ticks.insert(key, current);
                }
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
    fn new(pid: u32, name: &[u8], comm: &[u8], status: u32) -> Self {
        let bytes = if matches!(name.first(), None | Some(0)) {
            comm
        } else {
            name
        };
        let name = bytes.split(|&b| b == 0).next().unwrap();
        let status = match status {
            1 => "Starting",
            2 => "Runnable",
            3 => "Sleeping",
            4 => "Stopped",
            5 => "Zombie",
            _ => "—",
        };
        Self {
            pid,
            name: String::from_utf8_lossy(name).into_owned(),
            status: status.into(),
            start: None,
            runtime: None,
            rss: None,
            cpu: None,
        }
    }
}

fn pids() -> Result<Vec<u32>, String> {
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

const PROC_PIDTASKALLINFO: i32 = 2;
const PROC_PIDT_SHORTBSDINFO: i32 = 13;

// sysinfo's macOS process refresh reads KERN_PROCARGS2 even with cmd and environ disabled.
unsafe extern "C" {
    fn mach_absolute_time() -> u64;
    fn proc_listallpids(buffer: *mut u32, size: i32) -> i32;
    fn proc_pidinfo(
        pid: u32,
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
    misc: [u32; 6],
    start: u64,
    micros: u64,
    virtual_size: u64,
    resident: u64,
    user: u64,
    system: u64,
    thread_times: [u64; 2],
    counters: [i32; 10],
    running: i32,
    priority: i32,
}

#[repr(C)]
#[derive(Default)]
struct Short {
    ids: [u32; 3],
    status: u32,
    comm: [u8; 16],
    misc: [u32; 8],
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deltas_require_the_same_process() {
        let key = (42, 100, 8);
        let old = HashMap::from([(key, 10)]);
        assert_eq!(usage(&old, (43, 100, 8), 20, 5), None);
        assert_eq!(usage(&old, (42, 101, 8), 20, 5), None);
        assert_eq!(usage(&old, (42, 100, 9), 20, 5), None);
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
