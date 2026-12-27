use libc::proc_taskallinfo as Task;
use std::collections::HashMap;
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use sysinfo::{MINIMUM_CPU_UPDATE_INTERVAL, MemoryRefreshKind, System};

mod gpu;
mod registry;
mod topology;
pub use topology::Core;

pub struct Capture {
    pub at: SystemTime,
    pub cpu: Option<f32>,
    pub used: u64,
    pub total: u64,
    pub rows: Vec<Row>,
    pub overview: Overview,
}

#[derive(Default)]
pub struct Overview {
    pub gpu: gpu::Reading,
    pub cores: Vec<Option<f32>>,
    pub topology: &'static [Core],
    pub free: u64,
    pub available: u64,
    pub storage: Option<(u64, u64)>, // Startup volume capacity and available bytes.
    pub uptime: u64,
    pub load: Option<[f64; 3]>,
    pub rates: Option<(f64, f64)>, // Received and sent bytes per second.
}

fn storage() -> Option<(u64, u64)> {
    let mut fs = std::mem::MaybeUninit::uninit();
    // SAFETY: statfs initializes the supplied output on success.
    let fs = unsafe {
        if libc::statfs(c"/System/Volumes/Data".as_ptr(), fs.as_mut_ptr()) != 0 {
            return None;
        }
        fs.assume_init()
    };
    let block = u64::from(fs.f_bsize);
    let total = fs.f_blocks.checked_mul(block)?;
    let available = fs.f_bavail.checked_mul(block)?;
    (total > 0 && available <= total).then_some((total, available))
}

#[derive(Default)]
pub struct Row {
    pub pid: u32,
    pub parent: u32,
    pub uid: u32,
    pub start: Option<u64>, // Unix microseconds, also used for selection identity.
    pub name: String,
    pub status: &'static str,
    pub cpu: Option<f32>,
    pub cpu_time: Option<u64>, // Cumulative user + system nanoseconds.
    pub threads: Option<u32>,
    pub disk: Option<(u64, u64)>, // Task-attributed disk bytes read and written.
    pub disk_rates: Option<(f64, f64)>, // Read and written bytes per second.
    pub rss: Option<u64>,
    pub runtime: Option<u64>,
}

struct Previous {
    ticks: u64,
    disk: Option<(u64, u64)>,
}

pub type Identity = (u32, u64);

pub type Paths = HashMap<Identity, String>;

pub fn executables(ids: &[Identity]) -> Paths {
    let mut paths = Paths::new();
    let mut path = [0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
    for &(pid, start) in ids {
        // SAFETY: proc_pidpath writes at most the supplied buffer size.
        let n =
            unsafe { libc::proc_pidpath(pid as i32, path.as_mut_ptr().cast(), path.len() as u32) };
        if n > 0
            && let Some(bytes) = path.get(..n as usize)
        {
            paths.insert((pid, start), String::from_utf8_lossy(bytes).into_owned());
        }
    }
    if paths.is_empty() {
        return paths;
    }
    // Verify identities after lookup, in one snapshot even for the full column.
    let (kind, pid) = if let [id] = ids {
        (libc::KERN_PROC_PID, id.0 as i32)
    } else {
        (libc::KERN_PROC_ALL, 0)
    };
    // SAFETY: both queries return arm64 kinfo_proc records.
    let infos = unsafe { records::<Kinfo>(&mut [libc::CTL_KERN, libc::KERN_PROC, kind, pid]) };
    infos
        .unwrap_or_default()
        .into_iter()
        .filter_map(|info| {
            let start = (info.seconds as u64)
                .checked_mul(1_000_000)?
                .checked_add(info.micros as u64)?;
            paths.remove_entry(&(info.pid as u32, start))
        })
        .collect()
}

pub fn identities(c: &Capture) -> Vec<Identity> {
    c.rows.iter().filter_map(Row::identity).collect()
}

type Prefix = [u8; 32];
type Candidates = HashMap<Identity, (usize, Prefix)>;

fn before_nul(bytes: &[u8]) -> &[u8] {
    bytes.split(|&b| b == 0).next().unwrap()
}

struct CachedName {
    prefix: Prefix,
    name: Option<Box<str>>,
    checked: Instant,
}

pub struct Sampler {
    candidates: Candidates,
    names: HashMap<Identity, CachedName>,
    system: System,
    topology: &'static [Core],
    gpu: Option<gpu::Device>,
    network: Option<Counters>,
    pub(super) last: Option<Instant>,
    previous: HashMap<Identity, Previous>,
    clock: u64,
    timebase: Option<(u32, u32)>,
}

impl Sampler {
    pub fn new() -> Self {
        Self {
            candidates: Candidates::new(),
            names: HashMap::new(),
            system: System::new(),
            topology: topology::cores(),
            gpu: gpu::Device::open(),
            network: None,
            last: None,
            previous: HashMap::new(),
            clock: 0,
            timebase: timebase(),
        }
    }

    pub fn capture(
        &mut self,
        all: bool,
        selected: &[Identity],
    ) -> Result<(Capture, Paths), String> {
        // SAFETY: KERN_PROC_ALL returns an array of arm64 kinfo_proc records.
        let processes = unsafe {
            records::<Kinfo>(&mut [libc::CTL_KERN, libc::KERN_PROC, libc::KERN_PROC_ALL, 0])
        }
        .ok_or("Cannot list processes")?;
        self.system
            .refresh_memory_specifics(MemoryRefreshKind::nothing().with_ram());
        let total = self.system.total_memory();
        let used = self.system.used_memory();
        if used == 0 || used > total {
            return Err("Cannot read system memory".into());
        }
        self.system.refresh_cpu_usage();
        let network = counters();
        let instant = Instant::now();
        let interval = self.last.replace(instant).map(|last| instant - last);
        let ready = interval.is_some_and(|d| d > MINIMUM_CPU_UPDATE_INTERVAL);
        let rates = interval
            .and_then(|d| rates(self.network.as_ref()?, network.as_ref()?, d.as_secs_f64()));
        self.network = network;
        let mut load = [0.0; 3];
        // SAFETY: the buffer holds exactly the three requested load averages.
        let loaded = unsafe { libc::getloadavg(load.as_mut_ptr(), 3) } == 3;
        let overview = Overview {
            gpu: self.gpu.as_ref().map(gpu::Device::read).unwrap_or_default(),
            topology: if self.topology.len() == self.system.cpus().len() {
                self.topology
            } else {
                &[]
            },
            cores: self
                .system
                .cpus()
                .iter()
                .map(|core| {
                    ready
                        .then(|| core.cpu_usage())
                        .filter(|v| (0.0..=100.0).contains(v))
                })
                .collect(),
            free: self.system.free_memory(),
            available: self.system.available_memory(),
            storage: storage(),
            uptime: System::uptime(),
            load: loaded.then_some(load),
            rates,
        };
        let cpu = ready
            .then(|| self.system.global_cpu_usage())
            .filter(|v| (0.0..=100.0).contains(v));
        let at = SystemTime::now();
        let now = at
            .duration_since(UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_micros() as u64;
        // Task times and mach_absolute_time are both in Mach ticks, not nanoseconds.
        #[allow(deprecated)]
        let clock = unsafe { libc::mach_absolute_time() };
        let elapsed = if ready {
            clock.saturating_sub(self.clock)
        } else {
            0
        };
        self.clock = clock;
        let rows = self.process_rows(
            &processes,
            now,
            elapsed,
            interval.unwrap_or_default().as_secs_f64(),
        );
        if rows.is_empty() {
            return Err("Cannot read processes".into());
        }
        let mut capture = Capture {
            at,
            overview,
            cpu,
            used,
            total,
            rows,
        };
        let paths = self.resolve_names(&mut capture, all, selected, executables);
        Ok((capture, paths))
    }

    fn process_rows(
        &mut self,
        processes: &[Kinfo],
        now: u64,
        elapsed: u64,
        seconds: f64,
    ) -> Vec<Row> {
        let mut next = HashMap::with_capacity(processes.len());
        let mut rows = Vec::with_capacity(processes.len());
        for info in processes {
            let pid = info.pid;
            // Bracket the extra read with the BSD snapshot and the existing task lookup.
            let disk = disk_bytes(pid);
            let mut row;
            if let Some(task) = task_info(pid) {
                let bsd = task.pbsd;
                row = Row::new(pid, bsd.pbi_ppid, bsd.pbi_uid, bsd.pbi_status);
                if let Some((key, ticks)) = row.read_task(&task, now, self.timebase) {
                    let old = self.previous.get(&key);
                    row.cpu = usage(old, ticks, elapsed);
                    let disk = disk.filter(|_| info.matches(&bsd));
                    row.disk = disk;
                    row.disk_rates = disk_rates(old, disk, seconds);
                    next.insert(key, Previous { ticks, disk });
                }
                row.set_name(
                    &bsd.pbi_name.map(|b| b as u8),
                    &bsd.pbi_comm.map(|b| b as u8),
                    &mut self.candidates,
                    rows.len(),
                );
            } else {
                // The BSD snapshot still provides a start time when task access is denied.
                row = Row::new(pid, info.parent, info.uid, info.status as u32);
                row.set_start(info.seconds as u64, info.micros as u64, now);
                row.set_name(&[], &info.comm, &mut self.candidates, rows.len());
            }
            rows.push(row);
        }
        self.previous = next;
        rows
    }

    fn resolve_names(
        &mut self,
        capture: &mut Capture,
        all: bool,
        selected: &[Identity],
        lookup: impl FnOnce(&[Identity]) -> Paths,
    ) -> Paths {
        let now = Instant::now();
        let candidates = &mut self.candidates;
        // shortcut: recheck same-prefix execs and failures after 30s, sooner for displayed paths.
        self.names.retain(|id, cached| {
            !all && !selected.contains(id)
                && now.duration_since(cached.checked).as_secs() < 30
                && candidates
                    .get(id)
                    .is_some_and(|(_, prefix)| *prefix == cached.prefix)
        });
        let ids = if all {
            identities(capture)
        } else {
            let mut ids = selected.to_vec();
            ids.extend(
                candidates
                    .keys()
                    .filter(|id| !self.names.contains_key(id) && !selected.contains(id)),
            );
            ids
        };
        let mut paths = lookup(&ids);
        for (id, (index, prefix)) in candidates.drain() {
            let raw = before_nul(&prefix);
            let cached = self.names.entry(id).or_insert_with(|| {
                let name = paths.get(&id).and_then(|path| longer_basename(path, raw));
                CachedName {
                    prefix,
                    name,
                    checked: now,
                }
            });
            capture.rows[index].name = match &cached.name {
                Some(name) => name.to_string(),
                None => String::from_utf8_lossy(raw).into_owned(),
            };
        }
        if all {
            paths
        } else {
            selected
                .iter()
                .filter_map(|id| paths.remove_entry(id))
                .collect()
        }
    }
}

fn longer_basename(path: &str, prefix: &[u8]) -> Option<Box<str>> {
    let file = path.rsplit('/').next()?;
    // A lossy path cannot prove that the original bytes match.
    (file.len() > prefix.len()
        && file.as_bytes().starts_with(prefix)
        && !file.contains(char::REPLACEMENT_CHARACTER))
    .then(|| file.into())
}

#[allow(deprecated)]
fn timebase() -> Option<(u32, u32)> {
    let mut base = libc::mach_timebase_info { numer: 0, denom: 0 };
    // SAFETY: the SDK writes one timebase record.
    let result = unsafe { libc::mach_timebase_info(&mut base) };
    (result == 0 && base.numer != 0 && base.denom != 0).then_some((base.numer, base.denom))
}

fn disk_bytes(pid: i32) -> Option<(u64, u64)> {
    let mut usage = std::mem::MaybeUninit::<libc::rusage_info_v2>::uninit();
    // SAFETY: V2 writes one matching record on success, despite the opaque pointer type.
    let usage = unsafe {
        if libc::proc_pid_rusage(pid, libc::RUSAGE_INFO_V2, usage.as_mut_ptr().cast()) != 0 {
            return None;
        }
        usage.assume_init()
    };
    Some((usage.ri_diskio_bytesread, usage.ri_diskio_byteswritten))
}

fn disk_rates(
    previous: Option<&Previous>,
    current: Option<(u64, u64)>,
    seconds: f64,
) -> Option<(f64, f64)> {
    let old = previous?.disk?;
    let new = current?;
    if seconds <= 0.0 || !seconds.is_finite() {
        return None;
    }
    Some((
        new.0.checked_sub(old.0)? as f64 / seconds,
        new.1.checked_sub(old.1)? as f64 / seconds,
    ))
}

fn usage(previous: Option<&Previous>, current: u64, elapsed: u64) -> Option<f32> {
    let delta = current.checked_sub(previous?.ticks)?;
    (elapsed != 0).then(|| (100.0 * delta as f64 / elapsed as f64) as f32)
}

impl Row {
    fn read_task(
        &mut self,
        task: &Task,
        now: u64,
        timebase: Option<(u32, u32)>,
    ) -> Option<(Identity, u64)> {
        let info = &task.ptinfo;
        self.rss = Some(info.pti_resident_size);
        let start = self.set_start(task.pbsd.pbi_start_tvsec, task.pbsd.pbi_start_tvusec, now)?;
        self.threads = info.pti_threadnum.try_into().ok();
        // pti_total already includes live threads.
        let ticks = info.pti_total_user.checked_add(info.pti_total_system)?;
        self.cpu_time = timebase.and_then(|(numer, denom)| {
            let ns = u128::from(ticks) * u128::from(numer) / u128::from(denom);
            ns.try_into().ok()
        });
        Some(((self.pid, start), ticks))
    }

    fn identity(&self) -> Option<Identity> {
        Some((self.pid, self.start?))
    }

    fn set_start(&mut self, seconds: u64, micros: u64, now: u64) -> Option<u64> {
        if seconds == 0 || micros >= 1_000_000 {
            return None;
        }
        let start = seconds.checked_mul(1_000_000)?.checked_add(micros)?;
        self.start = Some(start);
        self.runtime = now.checked_sub(start).map(|us| us / 1_000_000);
        self.start
    }

    fn set_name(&mut self, name: &[u8], comm: &[u8], candidates: &mut Candidates, index: usize) {
        let bytes = if matches!(name.first(), None | Some(0)) {
            comm
        } else {
            name
        };
        let raw = before_nul(bytes);
        if !raw.is_empty()
            && raw.len() + 1 >= bytes.len()
            && let Some(id) = self.identity()
        {
            // Allocate the final display name only after verified basename recovery.
            let mut prefix = Prefix::default();
            prefix[..raw.len()].copy_from_slice(raw);
            candidates.insert(id, (index, prefix));
        } else {
            self.name = String::from_utf8_lossy(raw).into_owned();
        }
    }

    fn new(pid: i32, parent: u32, uid: u32, status: u32) -> Self {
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
            parent,
            uid,
            status,
            ..Self::default()
        }
    }
}

// SAFETY: the MIB must return an array of plain integer records of type T.
unsafe fn records<T>(mib: &mut [i32]) -> Option<Vec<T>> {
    let mut bytes = 0;
    let mut read = |out, len| unsafe {
        libc::sysctl(
            mib.as_mut_ptr(),
            mib.len() as u32,
            out,
            len,
            std::ptr::null_mut(),
            0,
        )
    };
    if read(std::ptr::null_mut(), &mut bytes) != 0 {
        return None;
    }
    // Leave room for new processes or interfaces between the two calls.
    let mut buffer = Vec::<T>::with_capacity(bytes / size_of::<T>() + 64);
    let capacity = buffer.capacity() * size_of::<T>();
    bytes = capacity;
    if read(buffer.as_mut_ptr().cast(), &mut bytes) != 0
        || bytes > capacity
        || !bytes.is_multiple_of(size_of::<T>())
    {
        return None;
    }
    unsafe { buffer.set_len(bytes / size_of::<T>()) };
    Some(buffer)
}

type Counters = HashMap<[i8; libc::IFNAMSIZ], (u64, u64)>;

fn counters() -> Option<Counters> {
    let mut mib = [
        libc::CTL_NET,
        libc::PF_LINK,
        libc::NETLINK_GENERIC,
        libc::IFMIB_IFALLDATA,
        0,
        libc::IFDATA_GENERAL,
    ];
    // SAFETY: IFMIB_IFALLDATA with IFDATA_GENERAL returns ifmibdata records.
    let interfaces = unsafe { records::<libc::ifmibdata>(&mut mib) }?;
    Some(
        interfaces
            .iter()
            .filter(|i| i.ifmd_name.starts_with(&[b'e' as i8, b'n' as i8]))
            .map(|i| {
                (
                    i.ifmd_name,
                    (i.ifmd_data.ifi_ibytes, i.ifmd_data.ifi_obytes),
                )
            })
            .collect(),
    )
}

fn rates(old: &Counters, new: &Counters, seconds: f64) -> Option<(f64, f64)> {
    if new.is_empty() || new.len() != old.len() || seconds <= 0.0 || !seconds.is_finite() {
        return None;
    }
    let (mut rx, mut tx) = (0.0, 0.0);
    for (name, &(received, sent)) in new {
        let &(prev_rx, prev_tx) = old.get(name)?;
        rx += received.checked_sub(prev_rx)? as f64;
        tx += sent.checked_sub(prev_tx)? as f64;
    }
    Some((rx / seconds, tx / seconds))
}

// sysinfo's macOS process refresh reads KERN_PROCARGS2 even with cmd and environ disabled.
fn task_info(pid: i32) -> Option<Task> {
    let mut task = std::mem::MaybeUninit::<Task>::uninit();
    let size = size_of::<Task>() as i32;
    // SAFETY: require a complete SDK record before reading any fields.
    unsafe {
        let n = libc::proc_pidinfo(
            pid,
            libc::PROC_PIDTASKALLINFO,
            0,
            task.as_mut_ptr().cast(),
            size,
        );
        (n == size).then(|| task.assume_init())
    }
}

// arm64 sys/sysctl.h kinfo_proc: only the required extern_proc and eproc fields.
#[repr(C)]
struct Kinfo {
    seconds: i64,
    micros: i32,
    reserved: [u8; 24],
    status: i8,
    pid: i32,
    unused: [u8; 199],
    comm: [u8; 17],
    to_uid: [u8; 160],
    uid: u32,
    to_parent: [u8; 136],
    parent: u32,
    tail: [u8; 84],
}

impl Kinfo {
    fn matches(&self, bsd: &libc::proc_bsdinfo) -> bool {
        self.pid as u32 == bsd.pbi_pid
            && self.seconds as u64 == bsd.pbi_start_tvsec
            && self.micros as u64 == bsd.pbi_start_tvusec
    }
}

const _: () = {
    use std::mem::offset_of;
    assert!(offset_of!(Task, pbsd.pbi_uid) == 20 && offset_of!(Kinfo, uid) == 420);
    assert!(offset_of!(Task, pbsd.pbi_ppid) == 16 && offset_of!(Kinfo, parent) == 560);
    assert!(size_of::<Task>() == 232 && offset_of!(Task, ptinfo.pti_resident_size) == 144);
    assert!(offset_of!(Task, ptinfo.pti_total_user) == 152);
    assert!(offset_of!(Task, ptinfo.pti_total_system) == 160);
    assert!(offset_of!(Task, ptinfo.pti_threadnum) == 220);
    assert!(size_of::<libc::ifmibdata>() == 180);
    assert!(size_of::<Kinfo>() == 648 && offset_of!(Kinfo, status) == 36);
    assert!(offset_of!(Kinfo, pid) == 40 && offset_of!(Kinfo, comm) == 243);
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn task_time_includes_live_threads_once() {
        // SAFETY: both SDK records contain only integers and arrays of integers.
        let mut task: Task = unsafe { std::mem::zeroed() };
        let read = |task: &Task, base| {
            let mut row = Row::default();
            row.read_task(task, 5_000_000, base);
            (row.cpu_time, row.threads)
        };
        let base = Some((125, 3));
        assert_eq!(read(&task, base), (None, None));
        task.pbsd.pbi_start_tvsec = 1;
        assert_eq!(read(&task, base), (Some(0), Some(0)));
        task.ptinfo.pti_total_user = 5;
        task.ptinfo.pti_total_system = 2;
        task.ptinfo.pti_threads_user = 4;
        task.ptinfo.pti_threadnum = 3;
        assert_eq!(read(&task, base), (Some(291), Some(3)));
        assert_eq!(read(&task, None), (None, Some(3)));
        task.ptinfo.pti_threadnum = -1;
        task.ptinfo.pti_total_user = u64::MAX;
        assert_eq!(read(&task, base), (None, None));
        task.ptinfo.pti_total_system = 0;
        assert_eq!(read(&task, base), (None, None));
    }

    #[test]
    fn deltas_require_the_same_process() {
        let key = (42, 100_000_008);
        let old = HashMap::from([(
            key,
            Previous {
                ticks: 10,
                disk: None,
            },
        )]);
        assert_eq!(usage(old.get(&(43, key.1)), 20, 5), None);
        assert_eq!(usage(old.get(&(42, key.1 + 1)), 20, 5), None);
        assert_eq!(usage(old.get(&key), 10, 5), Some(0.0));
        assert_eq!(usage(old.get(&key), 20, 5), Some(200.0));
        assert_eq!(usage(old.get(&key), 9, 5), None);
        assert_eq!(usage(old.get(&key), 20, 0), None);
        let mut sampler = Sampler::new();
        sampler.previous = old;
        sampler.process_rows(&[], 0, 0, 3.0);
        assert!(sampler.previous.is_empty());
    }

    #[test]
    fn disk_identity_brackets_the_extra_read() {
        // SAFETY: both records contain only integers and arrays of integers.
        let (mut info, mut bsd): (Kinfo, libc::proc_bsdinfo) = unsafe { std::mem::zeroed() };
        info.pid = 42;
        info.seconds = 123;
        bsd.pbi_pid = 42;
        bsd.pbi_start_tvsec = 123;
        assert!(info.matches(&bsd));
        bsd.pbi_start_tvusec = 1;
        assert!(!info.matches(&bsd));
        bsd.pbi_start_tvusec = 0;
        bsd.pbi_pid = 43;
        assert!(!info.matches(&bsd));
    }

    #[test]
    fn disk_deltas_require_consecutive_readable_counters() {
        let mut old = Previous {
            ticks: 0,
            disk: Some((10, 20)),
        };
        let current = Some((40, 80));
        for seconds in [3.0, 5.0, 10.0, 3.75] {
            assert_eq!(
                disk_rates(Some(&old), current, seconds),
                Some((30.0 / seconds, 60.0 / seconds))
            );
        }
        assert_eq!(disk_rates(Some(&old), old.disk, 3.0), Some((0.0, 0.0)));
        for seconds in [0.0, -1.0, f64::INFINITY, f64::NAN] {
            assert_eq!(disk_rates(Some(&old), current, seconds), None);
        }
        for missing in [None, Some((9, 80)), Some((40, 19))] {
            assert_eq!(disk_rates(Some(&old), missing, 3.0), None);
        }
        assert_eq!(disk_rates(None, current, 3.0), None);
        old.disk = None;
        assert_eq!(disk_rates(Some(&old), current, 3.0), None);
    }

    #[test]
    fn network_deltas_require_matching_counters() {
        let a = [1; libc::IFNAMSIZ];
        let b = [2; libc::IFNAMSIZ];
        let old = Counters::from([(a, (100, 25)), (b, (1, 0))]);
        let new = Counters::from([(a, (110, 30)), (b, (3, 5))]);
        assert_eq!(rates(&old, &new, 2.0), Some((6.0, 5.0)));
        assert_eq!(rates(&new, &new, 1.0), Some((0.0, 0.0)));
        assert_eq!(rates(&new, &old, 1.0), None);
        assert_eq!(rates(&Counters::new(), &new, 1.0), None);
        let replaced = Counters::from([(a, (110, 30)), ([3; libc::IFNAMSIZ], (3, 5))]);
        assert_eq!(rates(&old, &replaced, 3.0), None);
        for seconds in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert_eq!(rates(&old, &new, seconds), None);
        }
        for seconds in [3.0, 5.0, 10.0] {
            assert_eq!(
                rates(&old, &new, seconds),
                Some((12.0 / seconds, 10.0 / seconds))
            );
        }
    }

    #[test]
    fn restricted_process() {
        let mut row = Row::new(42, 1, 501, 4);
        row.set_name(&[], b"example\0", &mut Candidates::new(), 0);
        assert_eq!(row.name, "example");
        assert_eq!(row.status, "Stopped");
        assert!(row.cpu_time.is_none() && row.threads.is_none());
        assert!(row.disk.is_none() && row.disk_rates.is_none());
        assert!(row.start.is_none() && row.runtime.is_none());
        assert!(row.cpu.is_none() && row.rss.is_none());
    }

    #[test]
    fn bsd_only() {
        let mut row = Row::new(42, 1, 501, 2);
        assert_eq!(row.status, "Runnable");
        assert_eq!(row.set_start(0, 0, 1), None);
        assert_eq!(row.set_start(1, 999_999, 2_000_000), Some(1_999_999));
        assert_eq!(row.runtime, Some(0));
        assert!(row.cpu.is_none() && row.rss.is_none());
        row.set_start(2, 1, 2_000_000);
        assert_eq!(row.runtime, None);
    }

    #[test]
    fn raw_boundaries_are_candidates_not_proof() {
        let prefix = |name: &[u8], comm: &[u8]| {
            let mut row = Row::new(1, 0, 0, 2);
            row.start = Some(1);
            let mut candidates = Candidates::new();
            row.set_name(name, comm, &mut candidates, 0);
            candidates.remove(&(1, 1)).map(|(_, raw)| raw)
        };
        assert_eq!(prefix(b"ordinary\0\0", &[b'x'; 16]), None);
        assert_eq!(prefix(&[], &[0; 17]), None);
        assert_eq!(prefix(&[b'x'; 32], &[]), Some([b'x'; 32]));
        for size in [16, 17, 32] {
            let mut buf = vec![b'a'; size];
            buf[size - 2] = b' ';
            buf[size - 1] = 0;
            let raw = if size == 32 {
                prefix(&buf, &[])
            } else {
                prefix(&[0; 32], &buf)
            }
            .unwrap();
            let raw = before_nul(&raw);
            assert_eq!(raw, &buf[..size - 1]);
            let name = std::str::from_utf8(raw).unwrap();
            assert_eq!(longer_basename(name, raw), None);
            assert_eq!(
                longer_basename("/Example/unrelated-longer-registered-name", raw),
                None
            );
            let full = format!("{name}worker");
            assert_eq!(
                longer_basename(&format!("/Example/{full}"), raw),
                Some(full.into())
            );
        }
        let mut buf = [b'a'; 32];
        buf[30..].copy_from_slice(&[0xc3, 0]);
        let raw = prefix(&buf, &[]).unwrap();
        let raw = before_nul(&raw);
        let full = format!("{}é", "a".repeat(30));
        assert_eq!(longer_basename(&full, raw), Some(full.into()));
        assert_eq!(longer_basename(&format!("{}猫", "a".repeat(30)), raw), None);
        assert_eq!(longer_basename("abc�", b"abc"), None);
    }

    const PREFIX: &str = "example-process-with-a-long-id-";

    fn fixture(s: &mut Sampler, ids: &[Identity], prefix: &str) -> Capture {
        let mut rows = Vec::new();
        let buf = format!("{prefix}\0");
        assert_eq!(buf.len(), 32);
        for &(pid, start) in ids {
            let mut row = Row::new(pid as i32, 1, 501, 2);
            row.start = Some(start);
            row.set_name(buf.as_bytes(), &[], &mut s.candidates, rows.len());
            rows.push(row);
        }
        Capture {
            at: UNIX_EPOCH,
            cpu: None,
            used: 0,
            total: 0,
            rows,
            overview: Overview::default(),
        }
    }

    #[test]
    fn missing_start_excludes_even_boundary_names() {
        let mut row = Row::new(42, 1, 501, 2);
        let mut candidates = Candidates::new();
        row.set_name(PREFIX.as_bytes(), &[], &mut candidates, 0);
        assert!(candidates.is_empty());
        assert_eq!(row.name, PREFIX);
    }

    #[test]
    fn unresolved_split_utf8_keeps_the_reported_name() {
        let mut sampler = Sampler::new();
        let mut capture = fixture(&mut sampler, &[], PREFIX);
        let mut row = Row::new(42, 1, 501, 2);
        row.start = Some(1);
        let mut raw = [b'x'; 32];
        raw[31] = 0xc3;
        row.set_name(&raw, &[], &mut sampler.candidates, 0);
        assert_eq!(row.name.capacity(), 0);
        capture.rows.push(row);
        sampler.resolve_names(&mut capture, false, &[], |_| Paths::new());
        assert_eq!(capture.rows[0].name, String::from_utf8_lossy(&raw));
    }

    #[test]
    fn suffixes_drive_search_and_order_without_exposing_paths() {
        let ids = [(42, 1), (43, 2)];
        let mut sampler = Sampler::new();
        let mut c = fixture(&mut sampler, &ids, PREFIX);
        let paths = sampler.resolve_names(&mut c, false, &[], |batch| {
            assert_eq!(batch.len(), 2);
            Paths::from([
                (ids[0], format!("/Example/{PREFIX}Zulu")),
                (ids[1], format!("/Example/{PREFIX}Alpha")),
            ])
        });
        assert!(paths.is_empty());
        let mut state = crate::State::new();
        state.column = crate::Column::Name;
        state.descending = false;
        state.apply((0, Ok(c)));
        assert_eq!(state.order, [1, 0]);
        state.query.replace_text("ZULU");
        state.reorder();
        assert_eq!(state.order, [0]);
    }

    #[test]
    fn cache_tracks_identity_prefix_and_expiry() {
        let mut sampler = Sampler::new();
        let id = (42, 1);
        let run =
            |s: &mut Sampler, id, prefix: &str, expected: &[Identity], suffix: Option<&str>| {
                let mut c = fixture(s, &[id], prefix);
                let capacity = s.candidates.capacity();
                s.resolve_names(&mut c, false, &[], |batch| {
                    assert_eq!(batch, expected);
                    suffix
                        .map(|x| Paths::from([(id, format!("/Example/{prefix}{x}"))]))
                        .unwrap_or_default()
                });
                assert!(s.candidates.is_empty());
                assert_eq!(s.candidates.capacity(), capacity);
                c.rows.remove(0).name
            };
        let full = format!("{PREFIX}one");
        assert_eq!(run(&mut sampler, id, PREFIX, &[id], Some("one")), full);
        assert_eq!(run(&mut sampler, id, PREFIX, &[], None), full);
        sampler.names.get_mut(&id).unwrap().checked -= std::time::Duration::from_secs(31);
        assert_eq!(
            run(&mut sampler, id, PREFIX, &[id], Some("two")),
            format!("{PREFIX}two")
        );
        let other = "b".repeat(31);
        assert_eq!(run(&mut sampler, id, &other, &[id], None), other);
        assert_eq!(run(&mut sampler, id, &other, &[], None), other);
        let reused = (42, 2);
        assert_eq!(run(&mut sampler, reused, &other, &[reused], None), other);
        assert!(!sampler.names.contains_key(&id));
        let mut c = fixture(&mut sampler, &[], PREFIX);
        sampler.resolve_names(&mut c, false, &[], executables);
        assert!(sampler.names.is_empty());
    }

    #[test]
    fn displayed_paths_refresh_names_in_one_batch() {
        let ids = [(42, 1), (43, 2)];
        let mut sampler = Sampler::new();
        for all in [false, true] {
            let mut c = fixture(&mut sampler, &ids, PREFIX);
            let suffix = if all { "new" } else { "old" };
            let paths = sampler.resolve_names(&mut c, all, &ids[..1], |batch| {
                assert_eq!(batch.len(), 2);
                batch
                    .iter()
                    .map(|&id| (id, format!("/Example/{PREFIX}{suffix}")))
                    .collect()
            });
            assert!(paths.contains_key(&ids[0]));
            assert_eq!(paths.contains_key(&ids[1]), all);
            assert!(c.rows.iter().all(|r| r.name.ends_with(suffix)));
        }
    }

    fn own(c: &Capture) -> &Row {
        c.rows.iter().find(|r| r.pid == std::process::id()).unwrap()
    }

    #[test]
    fn live() {
        let mut sampler = Sampler::new();
        let (first, paths) = sampler.capture(false, &[]).unwrap();
        assert!(paths.is_empty());
        assert!(first.cpu.is_none() && first.rows.iter().all(|r| r.cpu.is_none()));
        assert!(first.used > 0 && first.used <= first.total);
        assert!(first.overview.cores.iter().all(Option::is_none));
        assert!(first.overview.rates.is_none());
        let row = own(&first);
        assert!(row.start.is_some() && row.runtime.is_some() && row.rss.is_some_and(|v| v > 0));
        assert!(row.disk.is_some() && row.disk_rates.is_none());
        assert!(row.cpu_time.is_some() && row.threads.is_some_and(|n| n > 0));
        assert!(!row.name.is_empty() && !row.status.is_empty());
        assert_eq!(row.uid, unsafe { libc::geteuid() });
        assert_eq!(row.parent, unsafe { libc::getppid() } as u32);
        let start = row.start.unwrap();
        assert!(
            executables(&[(row.pid, start)])
                .get(&(row.pid, start))
                .is_some_and(|p| std::path::Path::new(&p).is_absolute())
        );
        assert_eq!(
            executables(&[(row.pid, start), (row.pid, start + 1)]).len(),
            1
        );
        std::thread::sleep(MINIMUM_CPU_UPDATE_INTERVAL * 2);
        let (next, paths) = sampler.capture(true, &[]).unwrap();
        assert!(paths.contains_key(&(row.pid, start)));
        assert!(next.at >= first.at && next.cpu.is_some());
        assert!(next.overview.cores.iter().any(Option::is_some));
        assert!(
            next.overview
                .rates
                .is_none_or(|(rx, tx)| rx.is_finite() && tx.is_finite())
        );
        let row = own(&next);
        assert!(row.cpu.is_some_and(|v| v >= 0.0 && v.is_finite()));
        assert!(row.disk_rates.is_some());
        assert!(row.cpu_time >= own(&first).cpu_time);
        let (resumed, _) = Sampler::new().capture(false, &[]).unwrap();
        assert!(
            resumed.overview.rates.is_none() && resumed.rows.iter().all(|r| r.disk_rates.is_none())
        );
        assert!(resumed.cpu.is_none() && resumed.rows.iter().all(|r| r.cpu.is_none()));
    }
}
