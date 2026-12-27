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
    let run = |s: &mut Sampler, id, prefix: &str, expected: &[Identity], suffix: Option<&str>| {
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
