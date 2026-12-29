// Included inside the copied sampler so the replay exercises its actual process loop.
use std::hint::black_box;

fn fixture(changed: bool) -> (Vec<Kinfo>, Vec<Task>, Vec<String>) {
    let mut infos = Vec::new();
    let mut tasks = Vec::new();
    let mut expected = Vec::new();
    for i in 0..850 {
        // SAFETY: both diagnostic records contain only integers and byte arrays.
        let (mut info, mut task): (Kinfo, Task) = unsafe { std::mem::zeroed() };
        info.pid = i + 1;
        info.seconds = if changed && i % 20 == 0 { 2 } else { 1 };
        let bsd = &mut task.pbsd;
        bsd.pbi_pid = info.pid as u32;
        bsd.pbi_start_tvsec = info.seconds as u64;
        let name = match i % 20 {
            0 | 1 if changed => format!("New {i}").into_bytes(),
            2 => b"bad\xffname".to_vec(),
            3 => "12345678901234567890猫".as_bytes().to_vec(),
            4 => format!("Éditeur-{i}").into_bytes(),
            _ => format!("Worker {}", i * 271 % 853).into_bytes(),
        };
        assert!(name.len() + 1 < bsd.pbi_name.len());
        for (byte, slot) in name.iter().zip(&mut bsd.pbi_name) {
            *slot = *byte as i8;
        }
        expected.push(String::from_utf8_lossy(&name).into_owned());
        infos.push(info);
        tasks.push(task);
    }
    (infos, tasks, expected)
}

#[inline(never)]
fn consume(rows: &[Row], case: &str, pool: &str) {
    match case {
        "search" => {
            for row in rows {
                black_box(matches_search(row, black_box("worker 5"), None, pool));
            }
        }
        "sort" => {
            let mut order: Vec<_> = (0..rows.len()).collect();
            order.sort_unstable_by(|&a, &b| name_cmp(&rows[a], &rows[b], pool));
            black_box(order);
        }
        _ => (),
    }
    for row in rows.iter().take(19) {
        black_box(display(row, pool).into_owned());
    }
}

pub fn replay(case: &str, trace: bool) {
    let mut sampler = Sampler::new();
    let fixtures = [fixture(false), fixture(true)];
    let mut rows = Vec::new();
    for &index in &[0, 1, 0] {
        let (info, tasks, expected) = &fixtures[index];
        rows = sampler.process_rows(info, 5_000_000, 1, 3., Some(tasks));
        assert_eq!(rows.len(), expected.len());
        assert!(sampler.candidates.is_empty());
        for (i, (row, want)) in rows.iter().zip(expected).enumerate() {
            let pool = &sampler.pool;
            assert_eq!(display(row, pool), *want);
            for query in ["worker 5", "éditeur", "猫", "�"] {
                assert_eq!(
                    matches_search(row, query, None, pool),
                    want.to_lowercase().contains(query)
                );
            }
            assert_eq!(
                name_cmp(row, &rows[i / 2], pool),
                want.cmp(&expected[i / 2])
            );
        }
        if index == 1 {
            assert!(rows[0].cpu.is_none() && rows[1].cpu.is_some());
        }
    }
    let mut step = 0;
    let mut run = || {
        if case == "live" {
            let capture = sampler.capture(false, &[]).unwrap().0;
            consume(&capture.rows, case, &capture.pool);
            return capture.rows.len();
        }
        step += 1;
        let (info, tasks, _) = &fixtures[usize::from(case == "churn" && step % 2 == 1)];
        rows = sampler.process_rows(black_box(info), 5_000_000, 1, 3., Some(black_box(tasks)));
        consume(black_box(&rows), case, &sampler.pool);
        rows.len()
    };
    for _ in 0..3 {
        black_box(run());
        if case == "live" {
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    }
    if trace {
        loop {
            black_box(run());
        }
    }
    let n = if case == "live" { 1 } else { 120 };
    let before = crate::counts();
    let start = crate::cpu_ns();
    let mut units = 0;
    for _ in 0..n {
        units += run();
    }
    let elapsed = crate::cpu_ns() - start;
    let after = crate::counts();
    println!(
        "{} {} {} {} {} {} {} {} {}",
        size_of::<Row>(),
        size_of::<Previous>(),
        n,
        units,
        elapsed,
        after[0] - before[0],
        after[1] - before[1],
        after[2] - before[2],
        after[3] - before[3]
    );
}
