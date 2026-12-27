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
mod tests;
