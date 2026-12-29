pub static INSTANT: AtomicBool = AtomicBool::new(false);
thread_local! {static STATS:std::cell::Cell<([usize;3],[i64;3])>=const{std::cell::Cell::new(([0;3],[0;3]))};}
fn stage(e: &rune::FrameStageEvent) {
    let i = match e.stage() {
        rune::FrameStage::Paint => 0,
        rune::FrameStage::Layout => 1,
        rune::FrameStage::Text => 2,
        _ => return,
    };
    let (mut c, mut t) = STATS.get();
    if matches!(e.boundary(), rune::StageBoundary::Begin) {
        c[i] += 1;
        t[i] -= cpu_ns();
    } else {
        t[i] += cpu_ns();
    }
    STATS.set((c, t));
}
pub fn run() {
    use rune_present::timing::stage::{HostObservability, StageRegistration, WindowObservability};
    let obs = HostObservability::new(
        WindowObservability {
            on_frame_stage: Some(StageRegistration {
                gate: None,
                hook: Box::new(stage),
            }),
            ..Default::default()
        },
        None,
    );
    let _scope = obs.scope_stages(None);
    let trace = std::env::args().nth(2).as_deref() == Some("trace");
    for case in [
        "between",
        "within",
        "no-hover",
        "hold",
        "instant",
        "hold-instant",
        "slow",
    ] {
        INSTANT.store(case.contains("instant"), Relaxed);
        NO_HOVER.store(case == "no-hover", Relaxed);
        let mut rt = rune::Runtime::new(
            state(),
            view::window,
            (1160., 740.),
            rune::Env::new(true, 2.),
        );
        rt.frame(0.);
        rt.update(|_, tx| tx.scroll_to_instant("processes", 0., 10000.));
        rt.pointer_move(500., 500.);
        for _ in 0..30 {
            rt.frame(1. / 120.);
        }
        assert_eq!(Y.load(Relaxed), 10000);
        let commits = rt.stats.commits;
        let rebuilds = rt.stats.rebuilds;
        ROWS.store(0, Relaxed);
        if trace {
            loop {
                for i in 0..5 {
                    rt.pointer_move(500., 500. + i as f32 * 34.);
                    rt.frame(1. / 120.);
                }
            }
        }
        let mut times = [[0i64; 3]; 120];
        let pre = rt.core().fast_path_paint_keep_snapshot();
        STATS.set(([0; 3], [0; 3]));
        let a = counter::counts();
        for (i, t) in times.iter_mut().enumerate() {
            let step = (i % 5) as f32;
            let paint = STATS.get().1[0];
            let start = cpu_ns();
            match case {
                "within" => rt.pointer_move(500. + step, 500.),
                "hold" | "hold-instant" => {
                    if i == 0 {
                        rt.pointer_move(500., 534.);
                    }
                }
                "slow" => rt.wheel(500., 500., -8.),
                _ => rt.pointer_move(500., 500. + step * 34.),
            }
            let split = cpu_ns();
            rt.frame(1. / 120.);
            let end = cpu_ns();
            *t = [split - start, end - split, STATS.get().1[0] - paint];
        }
        let b = counter::counts();
        let post = rt.core().fast_path_paint_keep_snapshot();
        let (calls, ns) = STATS.get();
        let alloc = std::array::from_fn::<_, 4, _>(|i| b[i] - a[i]);
        assert!(rt.state.paused);
        assert_eq!(rt.stats.rebuilds, rebuilds);
        if case != "slow" {
            assert_eq!(
                (ROWS.load(Relaxed), rt.stats.commits, Y.load(Relaxed)),
                (0, commits, 10000)
            );
        } else {
            assert!(Y.load(Relaxed) > 10000);
        }
        println!(
            r#"{{"case":"{case}","steps":{times:?},"stages":{calls:?},"ns":{ns:?},"alloc":{alloc:?},"hits":{},"misses":{},"built":{},"rows":{},"offset":{}}}"#,
            post.hits - pre.hits,
            post.misses - pre.misses,
            post.frames_built - pre.frames_built,
            ROWS.load(Relaxed),
            Y.load(Relaxed)
        );
    }
}
