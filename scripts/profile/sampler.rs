//! Compiled only in a diagnostic copy, without a window or Rune lifecycle.
#![allow(dead_code)]
mod sample;
use std::time::{Duration, Instant};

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

fn main() {
    let rounds: usize = std::env::args().nth(1).unwrap().parse().unwrap();
    let mut sampler = sample::Sampler::new();
    let mut next = Instant::now();
    let mut measure = |mode| {
        std::thread::sleep(next.saturating_duration_since(Instant::now()));
        next += Duration::from_secs(1);
        let start = cpu_ns();
        drop(std::hint::black_box(
            sampler.capture(false, &[], mode).unwrap(),
        ));
        let ns = cpu_ns() - start;
        assert!(Instant::now() < next, "Missed sampling deadline");
        ns
    };
    if rounds == 0 {
        loop {
            measure(0);
        }
    }
    // Back-to-back process scans favor the second scan. Keep one read per tick.
    for order in [
        [0, 1, 2],
        [2, 1, 0],
        [1, 2, 0],
        [0, 2, 1],
        [2, 0, 1],
        [1, 0, 2],
    ] {
        let mut rows = vec![[0; 3]; rounds / 6];
        for mode in order {
            measure(mode); // Re-establish counter baselines after each switch.
            for row in &mut rows {
                row[mode] = measure(mode);
            }
        }
        for row in rows {
            println!("{row:?}");
        }
    }
}
