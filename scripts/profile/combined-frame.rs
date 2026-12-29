// Included in the refresh probe to reuse its thread clock and allocator counters.
thread_local! { pub static BUILT: Cell<usize> = const { Cell::new(0) }; }

pub fn replay() {
    let mut source = sample::Replay::new();
    let mut rt = rune::Runtime::new(
        State::new(),
        view::window,
        (1160., 740.),
        rune::Env::new(true, 2.),
    );
    rt.frame(0.);
    let trace = std::env::var_os("MATRIX_TRACE").is_some();
    loop {
        for case in ["stable", "one", "offscreen", "tick", "mixed", "scroll"] {
            for step in 0..30 {
                BUILT.set(0);
                ALLOCS.set((0, 0));
                let begin = cpu();
                let capture = source.capture(step, case);
                rt.update_if(|s, tx| {
                    s.latest.lock().unwrap().publish((0, Ok(capture)), None);
                    if step == 0 || case == "scroll" {
                        tx.scroll_to_instant(
                            "processes",
                            0.,
                            if case == "scroll" {
                                step as f32 * 34.
                            } else {
                                0.
                            },
                        );
                    }
                    s.poll()
                });
                let _frame = std::hint::black_box(rt.frame(0.05));
                let elapsed = cpu() - begin;
                let (alloc, bytes) = ALLOCS.get();
                let state = &rt.state;
                let current = state.capture.as_ref().unwrap();
                source.check(current);
                assert_eq!(state.order.len(), 850);
                if step >= 10 && !trace {
                    use std::hash::{DefaultHasher, Hash, Hasher};
                    let mut digest = DefaultHasher::new();
                    state.order.hash(&mut digest);
                    for row in &current.rows {
                        (
                            row.start,
                            row.cpu.map(f32::to_bits),
                            row.runtime,
                            row.cpu_time,
                        )
                            .hash(&mut digest);
                    }
                    println!(
                        "{case} {elapsed} {alloc} {bytes} {} {}",
                        BUILT.get(),
                        digest.finish()
                    );
                }
            }
        }
        if !trace {
            break;
        }
    }
}
