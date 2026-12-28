//! Compiled only in the throwaway copy built by scripts/scroll/run.ts.
use crate::State;
use rune::{App, FrameStage, StageBoundary, Tx};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::{Duration, Instant};

static START: OnceLock<Instant> = OnceLock::new();
static CASE: OnceLock<String> = OnceLock::new();
pub static ROWS: AtomicUsize = AtomicUsize::new(0);
pub static Y: AtomicUsize = AtomicUsize::new(0);

pub fn case() -> &'static str {
    CASE.get_or_init(|| std::env::args().nth(1).unwrap())
}

fn us(at: Instant) -> u64 {
    at.saturating_duration_since(*START.get().unwrap())
        .as_micros() as u64
}

pub fn poll(s: &mut State, tx: &mut Tx) -> bool {
    let now = Instant::now();
    let t = us(now);
    if t >= 12_500_000 {
        std::process::exit(0);
    }
    let changed = s.poll();
    if changed {
        println!("update {t} {} {}", now.elapsed().as_micros(), s.order.len());
    }
    if t >= 4_000_000 && case() == "paused" && !s.paused {
        s.toggle();
        tx.wake_after(Duration::from_millis(100));
        return true;
    }
    if (5_000_000..12_000_000).contains(&t) {
        tx.scroll_to_instant("processes", 0., (t - 5_000_000) as f32 / 1000.);
        tx.wake_after(Duration::ZERO);
    } else {
        tx.wake_after(Duration::from_millis(100));
    }
    changed
}

pub fn withhold() -> bool {
    let t = us(Instant::now());
    println!("capture {t}");
    case() == "collect" && t >= 4_000_000
}

pub fn observe(app: App<State>) -> App<State> {
    use FrameStage::*;
    START.set(Instant::now()).unwrap();
    let mut label_version = None;
    let mut totals = [0i64; 8];
    app.on_window_focus(|e| println!("focus {} {}", us(e.at()), u8::from(e.focused())))
        .on_frame_drawn(move |rt| {
            if let Some(label) = rt.state.fps.label.read(&mut label_version) {
                println!("label {} {label}", us(Instant::now()));
            }
        })
        .on_frame_stage(move |e| {
            let Some(seq) = e.seq() else { return };
            let index = match e.stage() {
                Redraw => 0,
                Runtime => 1,
                Commit => 2,
                Layout => 3,
                Text => 4,
                Paint => 5,
                GlyphAtlas => 6,
                Acquire => 7,
                _ => return,
            };
            let t = us(e.at()) as i64;
            if e.boundary() == StageBoundary::Begin {
                if index == 0 {
                    totals.fill(0);
                }
                totals[index] -= t;
            } else {
                totals[index] += t;
                if index == 0 {
                    let [draw, runtime, commit, layout, text, paint, atlas, acquire] = totals;
                    println!("draw {seq} {t} {} {} {draw} {runtime} {commit} {layout} {text} {paint} {atlas} {acquire}", Y.load(Relaxed), ROWS.swap(0, Relaxed));
                }
            }
        })
}

pub fn present(frame: &rune::FramePresented) {
    println!(
        "present {} {}",
        frame.seq(),
        frame.presented_at().map(us).unwrap_or_default()
    );
}
