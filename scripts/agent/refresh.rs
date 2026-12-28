// Included only in the native diagnostic copy. No sampler, disk I/O or live rows.
use super::*;
use rune::{FrameStage, StageBoundary};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicBool, Ordering};

struct Count;
#[global_allocator]
static ALLOC: Count = Count;
thread_local! {
    static ALLOCS: Cell<(u64,u64)> = const { Cell::new((0,0)) };
    static DATA: RefCell<Stats> = RefCell::default();
    pub static VISIBLE: Cell<(usize,usize)> = const { Cell::new((0,0)) };
    static STEP: Cell<usize> = const { Cell::new(0) };
}

fn requested(bytes: usize) {
    let (n, b) = ALLOCS.get();
    ALLOCS.set((n + 1, b + bytes as u64));
}

unsafe impl GlobalAlloc for Count {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        requested(l.size());
        unsafe { System.alloc(l) }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        requested(l.size());
        unsafe { System.alloc_zeroed(l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, size: usize) -> *mut u8 {
        requested(size);
        unsafe { System.realloc(p, l, size) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
}

fn cpu() -> i64 {
    let mut t = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    assert_eq!(
        unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut t) },
        0
    );
    t.tv_sec * 1_000_000_000 + t.tv_nsec
}

#[derive(Default)]
struct Stats {
    start: i64,
    keys: usize,
    calls: [usize; 12],
    ns: [i64; 12],
}

pub fn key() {
    DATA.with_borrow_mut(|d| d.keys += 1);
}

pub fn stage(e: &rune::FrameStageEvent) {
    let i = match e.stage() {
        FrameStage::View => 7,
        FrameStage::Layout => 8,
        FrameStage::Text => 9,
        FrameStage::Paint => 10,
        FrameStage::Encode => 11,
        _ => return,
    };
    boundary(i, matches!(e.boundary(), StageBoundary::Begin));
}

fn boundary(i: usize, begin: bool) {
    let at = cpu();
    DATA.with_borrow_mut(|d| {
        if begin {
            d.calls[i] += 1;
            d.ns[i] -= at;
        } else {
            d.ns[i] += at;
        }
    });
}

pub struct Span(usize);
pub fn span(i: usize) -> Span {
    boundary(i, true);
    Span(i)
}
impl Drop for Span {
    fn drop(&mut self) {
        boundary(self.0, false);
    }
}

fn fixture(n: usize, case: usize) -> Capture {
    let (first, end) = VISIBLE.get();
    let mut rows = Vec::with_capacity(n);
    for i in 0..n {
        let update = match case {
            3 => i == first,
            5 => (first..end).contains(&i),
            6 | 9 => true,
            _ => false,
        };
        let id = if case == 8 && i < 4 { n + i } else { i };
        let pid = 10000 + id as u32;
        let delta = u64::from(update);
        let rank = if case == 7 { i + 1 } else { n - i };
        rows.push(Row {
            pid,
            start: Some(pid as u64),
            name: format!("fixture-{id:04}"),
            status: if update { "Running" } else { "Sleeping" },
            cpu: Some(50.0 * rank as f32 / n as f32 + 2.0 * delta as f32),
            cpu_time: Some((30 + delta) * 1_000_000_000),
            threads: Some(2 + delta as u32),
            rss: Some((60 + delta + u64::from(case == 4 && i == n - 1)) << 20),
            runtime: Some(120 + delta),
            ..Row::default()
        });
    }
    let usage = if case == 2 { 70.0 } else { 20.0 };
    Capture {
        at: std::time::UNIX_EPOCH + Duration::from_secs(3600 + u64::from(case == 1)),
        rows,
        cpu: Some(usage),
        used: 8 << 30,
        total: 32 << 30,
        overview: sample::Overview {
            cores: vec![Some(usage); 10],
            rates: Some((1024.0, 2048.0)),
            storage: Some((512 << 30, 200 << 30)),
            ..Default::default()
        },
    }
}

pub static MODE: std::sync::OnceLock<String> = std::sync::OnceLock::new();
static ROWS: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
static DUE: AtomicBool = AtomicBool::new(false);
pub fn runtime_only() -> bool {
    let mut args = std::env::args().skip(1);
    let rows = args.next().and_then(|s| s.parse::<usize>().ok());
    let mode = args.next().unwrap_or_default();
    let backend = args.next();
    let (
        Some(n @ 100..=100_000),
        "current" | "legacy" | "version",
        Some("runtime" | "native"),
        None,
    ) = (rows, mode.as_str(), backend.as_deref(), args.next())
    else {
        eprintln!("Usage: refresh <rows:100..100000> <current|legacy|version> <runtime|native>");
        std::process::exit(2);
    };
    MODE.set(mode).unwrap();
    ROWS.set(n).unwrap();
    if backend.as_deref() == Some("native") {
        return false;
    }
    let mut rt = rune::Runtime::new(
        State::new(),
        view::window,
        (1160., 740.),
        rune::Env::new(true, 1.),
    );
    rt.frame(0.);
    loop {
        DUE.store(true, Ordering::Release);
        rt.update_if(poll);
        let _frame = span(10);
        rt.frame(0.05);
    }
}

pub fn setup(_: &mut State, wake: rune::Waker) {
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_millis(50));
            DUE.store(true, Ordering::Release);
            wake();
        }
    });
}

pub fn poll(s: &mut State, tx: &mut rune::Tx) -> bool {
    if !DUE.swap(false, Ordering::Acquire) {
        return false;
    }
    let elapsed = cpu();
    let step = STEP.get();
    STEP.set(step + 1);
    // Each measured transition starts from its own baseline. Discard one warm-up lap.
    const LAP: usize = 22;
    if step >= LAP + 2 && step % 2 == 0 {
        let d = DATA.take();
        let (calls, bytes) = ALLOCS.get();
        let (first, end) = VISIBLE.get();
        println!(
            "{} {} {} {} {} {} {} {:?} {:?}",
            (step - 2) % LAP / 2,
            elapsed - d.start,
            calls,
            bytes,
            d.keys,
            first,
            end,
            d.calls,
            d.ns
        );
    }
    if step == LAP * 6 {
        std::process::exit(0);
    }
    let case = step % LAP / 2;
    let reset = step % 2 == 0;
    let n = *ROWS.get().unwrap();
    let scroll = case >= 9;
    let accept = reset || case != 10;
    if accept {
        let capture = fixture(n, if reset { 0 } else { case });
        // Only dashboard changes carry a new history point; isolate the other dimensions.
        let point = (case == 2 || (reset && case == 3) || step == 0).then(Instant::now);
        s.latest.lock().unwrap().publish((0, Ok(capture)), point, true);
    }
    DATA.set(Stats {
        start: cpu(),
        ..Default::default()
    });
    ALLOCS.set((0, 0));
    if reset || scroll {
        let y = if !scroll {
            0.0
        } else if reset {
            136.0
        } else {
            272.0
        };
        tx.scroll_to_instant("processes", 0.0, y);
    }
    if !accept {
        return false;
    }
    let _poll = span(0);
    s.poll()
}
