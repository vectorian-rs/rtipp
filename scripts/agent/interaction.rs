use crate::{State, fixture::capture, view, work::cpu_ns};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};

pub static NO_HOVER: AtomicBool = AtomicBool::new(false);

pub static ROWS: AtomicUsize = AtomicUsize::new(0);
pub static Y: AtomicUsize = AtomicUsize::new(0);

pub fn state() -> State {
    let mut s = State::new();
    let mut c = capture(0, 0);
    for (i, row) in c.rows.iter_mut().enumerate() {
        if i % 4 != 3 {
            row.parent = 3000 + (i | 3) as u32;
        }
    }
    s.apply((0, Ok(c)));
    s.paused = true;
    s
}

pub fn run() {
    for case in [
        "idle",
        "repeat",
        "within",
        "between",
        "no-hover",
        "dashboard",
        "controls",
        "slow",
        "fast",
        "reverse",
        "jump",
        "edge",
        "selected",
        "tree",
        "combined",
    ] {
        NO_HOVER.store(case == "no-hover", Relaxed);
        let mut rt = rune::Runtime::new(
            state(),
            view::window,
            (1160., 740.),
            rune::Env::new(true, 2.),
        );
        rt.frame(0.);
        if case == "tree" {
            let e = rt
                .elements()
                .into_iter()
                .find(|e| e.key.as_deref() == Some("mode-Tree"))
                .unwrap();
            let [x, y, ..] = e.rect;
            rt.pointer_down(x + 5., y + 5.);
            rt.pointer_up(x + 5., y + 5.);
            rt.frame(0.);
            assert!(
                rt.elements()
                    .iter()
                    .any(|e| e.key.as_deref() == Some("branch-4999"))
            );
        }
        if case == "selected" {
            rt.update(|s, _| s.select(Some((4705, Some(1)))));
        }
        let start = if case == "edge" { 0 } else { 10000 };
        rt.update(|_, tx| tx.scroll_to_instant("processes", 0., start as f32));
        rt.pointer_move(500., 500.);
        for _ in 0..30 {
            rt.frame(1. / 120.);
        }
        assert_eq!(Y.load(Relaxed), start);
        let commits = rt.stats.commits;
        let remounts = rt.stats.remounts;
        let rebuilds = rt.stats.rebuilds;
        ROWS.store(0, Relaxed);
        let mut moved = 0;
        let mut cpu = Vec::new();
        for i in 0..120 {
            let before = cpu_ns();
            let y = Y.load(Relaxed);
            let step = (i % 5) as f32;
            match case {
                "idle" => (),
                "repeat" => rt.pointer_move(500., 500.),
                "within" => rt.pointer_move(500. + step, 500.),
                "between" | "no-hover" => rt.pointer_move(500., 500. + step * 34.),
                "dashboard" => rt.pointer_move(100. + step * 180., 110.),
                "controls" => rt.pointer_move(1080. + step * 15., 22.),
                "fast" => rt.wheel(500., 500., -180.),
                "reverse" => rt.wheel(500., 500., if i % 6 < 3 { -90. } else { 90. }),
                "jump" => {
                    rt.update_if(|_, tx| {
                        tx.scroll_to_instant("processes", 0., 10000. + step * 12000.);
                        false
                    });
                }
                "edge" => rt.wheel(500., 500., 8.),
                _ => {
                    if case == "combined" {
                        rt.pointer_move(500., 500. + step * 34.);
                    }
                    rt.wheel(500., 500., -8.);
                }
            }
            rt.frame(1. / 120.);
            cpu.push(cpu_ns() - before);
            moved += usize::from(y != Y.load(Relaxed));
        }
        cpu.sort_unstable();
        println!(
            "{case}: moved {moved}, builds {}, commits {}, remounts {}, rebuilds {}, thread us total {} p95 {} max {}",
            ROWS.load(Relaxed),
            rt.stats.commits - commits,
            rt.stats.remounts - remounts,
            rt.stats.rebuilds - rebuilds,
            cpu.iter().sum::<i64>() / 1000,
            cpu[113] / 1000,
            cpu[119] / 1000
        );
        assert!(rt.state.paused);
        assert_eq!(rt.stats.rebuilds, rebuilds);
        if matches!(
            case,
            "idle"
                | "repeat"
                | "within"
                | "between"
                | "no-hover"
                | "dashboard"
                | "controls"
                | "edge"
        ) {
            assert_eq!(
                (moved, ROWS.load(Relaxed), rt.stats.commits - commits),
                (0, 0, 0)
            );
        } else {
            assert!(moved >= 119 && ROWS.load(Relaxed) > 0);
        }
        if case == "selected" {
            assert_eq!(rt.state.selected, Some((4705, Some(1))));
        }
    }
}
