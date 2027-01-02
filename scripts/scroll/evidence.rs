//! Extra observations for the native FPS investigation only.
use crate::{State, probe::us};
use rune::{App, FrameGate, FrameObservation::*, FrameStage, StageBoundary, WindowPointerKind};
use std::time::{Duration, Instant};

// Two recognizable CPU bursts outside scripted motion align Instruments' clock to Rune's.
#[inline(never)]
fn clock_anchor() {
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(16) {
        std::hint::spin_loop();
    }
    println!("anchor {} {}", us(start), us(Instant::now()));
}

pub fn poll(t: u64) {
    thread_local! { static NEXT: std::cell::Cell<u64> = const { std::cell::Cell::new(4_000_000) }; }
    NEXT.with(|next| {
        if t >= next.get() {
            clock_anchor();
            next.set(if t < 5_000_000 { 12_100_000 } else { u64::MAX });
        }
    });
}

thread_local! {
    static FIRST: std::cell::Cell<Option<u64>> = const { std::cell::Cell::new(None) };
    static PENDING: std::cell::Cell<Option<u64>> = const { std::cell::Cell::new(None) };
}

pub fn adopted(id: u64) {
    if let Some(old) = PENDING.replace(Some(id)) {
        println!("skip {old}");
    }
}

pub fn first_row() {
    FIRST.set(Some(us(Instant::now())));
}

pub fn rows(seq: u64) {
    if let Some(at) = FIRST.take() {
        println!("first_row {seq} {at}");
    }
}

pub fn observe(app: App<State>) -> App<State> {
    app.on_window_pointer(|e| {
        if matches!(e.kind(), WindowPointerKind::Scroll) {
            match e.input_time() {
                Some(t) => println!("input {} {}", us(e.at()), us(t)),
                None => println!("input {}", us(e.at())),
            }
        }
    })
    .on_frame_observation_when(FrameGate::new(true), |event| match event {
        Acquire(a) => {
            if let Some(span) = a.image_wait {
                println!("image {} {}", a.seq, span.duration.as_micros());
            }
        }
        FastPaths(f) => {
            if let Some(u) = f.upload() {
                println!(
                    "uploads {} {} {} {}",
                    f.seq(),
                    u.write_calls,
                    u.uploaded_bytes,
                    u.skipped_prefix_bytes
                );
            }
            if let Some(p) = f.pacing() {
                println!(
                    "period {} {} {}",
                    f.seq(),
                    p.hw_period_us,
                    p.effective_period_us
                );
                println!(
                    "miss {} {} {} {} {}",
                    f.seq(),
                    p.acquire_misses_timeout,
                    p.acquire_misses_slot_busy,
                    p.acquire_misses_drawable_nil,
                    p.acquire_misses_surface
                );
                println!(
                    "scan {} {} {} {}",
                    f.seq(),
                    p.scanout_on_time,
                    p.scanout_late,
                    p.scanout_dropped
                );
            }
            if let Some(s) = f.spatial() {
                println!(
                    "spatial {} {} {} {}",
                    f.seq(),
                    s.spatial_upload_bytes,
                    s.chunk_hits,
                    s.chunk_misses
                );
            }
            if let Some(d) = f.damage() {
                println!("damage {} {} {}", f.seq(), d.partial_frames, d.whole_frames);
            }
        }
        Encoded(f) => {
            if let Some(g) = f.gpu_stats() {
                println!(
                    "stats {} {} {} {} {}",
                    f.seq(),
                    g.draw_calls,
                    g.render_passes,
                    g.damage_pct,
                    g.whole_why.unwrap_or("-")
                );
            }
        }
        GpuMeta(m) => println!(
            "surface {} {} {}",
            m.backend, m.frame_latency, m.forces_whole_frames
        ),
        GpuTime(g) => println!("gpu {} {}", g.seq, g.gpu_us),
        LayerTargetAllocated(l) => println!(
            "layer {} {} {}",
            l.seq.unwrap_or_default(),
            l.bytes,
            u8::from(l.reused_pool)
        ),
        Stage(e)
            if matches!(
                e.stage(),
                FrameStage::Upload
                    | FrameStage::Encode
                    | FrameStage::Submit
                    | FrameStage::Commit
                    | FrameStage::Layout
                    | FrameStage::Paint
            ) =>
        {
            if let Some(seq) = e.seq() {
                let sign = if e.boundary() == StageBoundary::Begin {
                    -1
                } else {
                    1
                };
                println!("stage {seq} {:?} {}", e.stage(), sign * us(e.at()) as i64);
                if e.stage() == FrameStage::Submit
                    && sign == 1
                    && let Some(id) = PENDING.take()
                {
                    println!("submitted {seq} {id}");
                }
            }
        }
        _ => {}
    })
}
