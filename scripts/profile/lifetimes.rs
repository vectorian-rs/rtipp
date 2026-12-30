//! Single-thread replay in a disposable copy. No sampler, window or live process data.
#![allow(dead_code)]
const TRACK: bool = true;
mod fixture;
mod operations;
mod sample;
use sample::{Capture, Row};
use std::hint::black_box;
use std::time::{Duration, Instant};

fn owned(c: &Capture) -> usize {
    c.rows.capacity() * size_of::<Row>() + c.rows.iter().map(|r| r.name.capacity()).sum::<usize>()
}

fn replay(tick: u32, report: bool) {
    let before = operations::counts();
    let mut previous = before;
    let mut live = 0;
    let mut check = |phase: &str, objects: u64, expected: usize| {
        black_box(expected);
        let now = operations::counts();
        let [alloc, realloc, free, requested, released] =
            std::array::from_fn(|i| now[i] - previous[i]);
        let outstanding = (now[3] - before[3])
            .checked_sub(now[4] - before[4])
            .unwrap();
        if TRACK {
            live = (live + alloc).checked_sub(free).unwrap();
            assert_eq!(outstanding, expected as u64, "{phase}");
            assert_eq!(live, objects, "{phase}");
            if report {
                println!("{phase} {alloc} {realloc} {free} {requested} {released} {outstanding}");
            }
        }
        previous = operations::counts();
    };
    let mut capture = black_box(fixture::capture(tick, 0));
    check("create", 2001, owned(&capture));
    capture.rows.reserve_exact(2000);
    check("grow", 2001, owned(&capture));
    capture.rows.truncate(100);
    capture.rows.shrink_to_fit();
    check("shrink", 101, owned(&capture));
    capture = black_box(fixture::capture(tick + 1, 1));
    check("replace", 2001, owned(&capture));
    let retained = capture.rows.pop().unwrap().name;
    drop(capture);
    check("evict", 1, retained.capacity());
    drop(black_box(retained));
    check("release", 0, 0);
}

fn main() {
    let minutes: u32 = std::env::args().nth(1).unwrap().parse().unwrap();
    println!("ready");
    for i in 0..20 {
        replay(i, false);
    }
    replay(20, true);
    let start = Instant::now();
    for i in 0..100 {
        replay(i, false);
    }
    println!("batch {}", start.elapsed().as_nanos());
    if minutes == 0 {
        return;
    }
    let start = Instant::now();
    for i in 0..=minutes * 20 {
        std::thread::sleep(Duration::from_secs(3 * i as u64).saturating_sub(start.elapsed()));
        assert!(
            start.elapsed().as_secs() < 3 * (i as u64 + 1),
            "Missed replay"
        );
        replay(i, false);
        if i % 20 == 0 {
            println!("minute {} {}", i / 20, start.elapsed().as_millis());
            assert!(std::io::stdin().read_line(&mut String::new()).unwrap() > 0);
        }
    }
}
