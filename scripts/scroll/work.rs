//! Fixed work, no native window, sampler, animation timer or display deadline.
use crate::probe::{ROWS, Y};
use crate::{Capture, Row, State, view};
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, UNIX_EPOCH};

fn cpu_ns() -> i64 {
    let mut t = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: the OS writes one timespec to the supplied pointer.
    assert_eq!(
        unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut t) },
        0
    );
    t.tv_sec * 1_000_000_000 + t.tv_nsec
}

fn capture(tick: u32, shift: u32) -> Capture {
    let rows = (0..2000)
        .map(|i| Row {
            pid: 3000 + i,
            start: Some(1),
            name: format!("Worker {i}"),
            cpu: Some(((i + shift) % 2000) as f32 / 20.),
            rss: Some((i + tick) as u64 * 1024 * 1024),
            status: "Running",
            ..Default::default()
        })
        .collect();
    Capture {
        at: UNIX_EPOCH + Duration::from_secs(tick as u64 * 3),
        cpu: Some((tick % 100) as f32),
        used: 1 << 30,
        total: 4 << 30,
        rows,
        overview: Default::default(),
    }
}

pub fn run() {
    for mode in ["scroll", "values", "reorder"] {
        let mut s = State::new();
        s.apply((0, Ok(capture(0, 0))));
        let mut rt = rune::Runtime::new(s, view::window, (1160., 740.), rune::Env::new(true, 2.));
        rt.frame(0.);
        rt.update(|_, tx| tx.scroll_to_instant("processes", 0., 10000.));
        for _ in 0..30 {
            rt.frame(1. / 120.);
        }
        let start = Y.load(Relaxed);
        assert_eq!(start, 10000);
        let commits = rt.stats.commits;
        let layouts = rt.stats.relayouts;
        ROWS.store(0, Relaxed);
        let mut cpu = Vec::new();
        let steps = if mode == "scroll" { 360 } else { 32 };
        for i in 1..=steps {
            let next =
                (mode != "scroll").then(|| capture(i, if mode == "reorder" { i * 17 } else { 0 }));
            let before = cpu_ns();
            if let Some(c) = next {
                rt.update(|s, _| {
                    s.apply((0, Ok(c)));
                });
            } else {
                rt.wheel(500., 500., -8.);
            }
            rt.frame(1. / 120.);
            cpu.push(cpu_ns() - before);
        }
        let end = Y.load(Relaxed);
        assert_eq!(end - start, if mode == "scroll" { 2880 } else { 0 });
        let first = rt.state.order[0];
        assert_eq!(
            first,
            if mode == "reorder" {
                1999 - 32 * 17
            } else {
                1999
            }
        );
        assert!(ROWS.load(Relaxed) > 0 && rt.stats.commits > commits);
        cpu.sort_unstable();
        println!(
            "{mode} {steps} steps: {} pt, {} builds, {} commits, {} relayouts, {} nodes, {} thread us total, {} us p95",
            end.abs_diff(start),
            ROWS.load(Relaxed),
            rt.stats.commits - commits,
            rt.stats.relayouts - layouts,
            rt.stats.layout_nodes,
            cpu.iter().sum::<i64>() / 1000,
            cpu[(cpu.len() * 95).div_ceil(100) - 1] / 1000
        );
    }
}
