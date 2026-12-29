use rune::{FrameStage, StageBoundary};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::time::Instant;

// Diagnostic only. Constant TLS initialization must not allocate inside the allocator.
thread_local! { static COUNTS: Cell<[u64; 4]> = const { Cell::new([0; 4]) }; }
struct Count;
#[global_allocator]
static ALLOC: Count = Count;

fn add(i: usize, bytes: usize) {
    COUNTS.with(|c| {
        let mut v = c.get();
        v[i] += 1;
        v[3] += bytes as u64;
        c.set(v);
    });
}

unsafe impl GlobalAlloc for Count {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        add(0, l.size());
        unsafe { System.alloc(l) }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        add(0, l.size());
        unsafe { System.alloc_zeroed(l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        add(1, n);
        unsafe { System.realloc(p, l, n) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        add(2, 0);
        unsafe { System.dealloc(p, l) }
    }
}

pub struct Start(Instant, [u64; 4]);
impl Start {
    pub fn new() -> Self {
        Self(Instant::now(), COUNTS.get())
    }
    pub fn end(self, name: &str, units: usize) {
        let mut totals = Totals::default();
        totals.record(self);
        totals.emit(name, units);
    }
}

#[derive(Default, Copy, Clone)]
struct Totals {
    calls: usize,
    ns: u128,
    counts: [u64; 4],
}

impl Totals {
    fn record(&mut self, start: Start) {
        self.ns += start.0.elapsed().as_nanos();
        self.calls += 1;
        let mut delta = COUNTS.get();
        for (i, n) in delta.iter_mut().enumerate() {
            self.counts[i] += *n - start.1[i];
        }
    }
    fn emit(self, name: &str, units: usize) {
        let [alloc, realloc, free, bytes] = self.counts;
        let (calls, ns) = (self.calls, self.ns);
        println!("op {name} {calls} {units} {ns} {alloc} {realloc} {free} {bytes}");
    }
}

pub fn stage() -> impl FnMut(&rune::FrameStageEvent) {
    use FrameStage::*;
    let mut starts: [Option<Start>; 5] = [const { None }; 5];
    let mut totals = [Totals::default(); 5];
    move |event| {
        let i = match event.stage() {
            Redraw => 0,
            Layout => 1,
            Text => 2,
            Paint => 3,
            GlyphAtlas => 4,
            _ => return,
        };
        if event.boundary() == StageBoundary::Begin {
            starts[i] = Some(Start::new());
        } else if let Some(start) = starts[i].take() {
            totals[i].record(start);
            // No logging inside the text/layout loops.
            if i == 0 {
                for (total, name) in totals
                    .iter_mut()
                    .zip(["redraw", "layout", "text", "paint", "atlas"])
                {
                    if total.calls > 0 {
                        total.emit(name, total.calls);
                        *total = Totals::default();
                    }
                }
            }
        }
    }
}
