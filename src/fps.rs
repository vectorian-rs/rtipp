use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use std::time::{Duration, Instant};

pub struct Fps {
    pub label: rune::LiveText,
    viewport: Rc<Cell<[f32; 2]>>,
    latest: Rc<Cell<Option<(Instant, u32)>>>,
    deadline: Option<Instant>,
}

impl Default for Fps {
    fn default() -> Self {
        Self {
            label: rune::LiveText::new("— FPS"),
            viewport: Rc::default(),
            latest: Rc::default(),
            deadline: None,
        }
    }
}

impl Fps {
    pub fn watch(&self, axis: usize) -> impl Fn(rune::ScrollPos) + use<> {
        let viewport = self.viewport.clone();
        move |pos| {
            let mut offset = viewport.get();
            offset[axis] = pos.offset[axis];
            viewport.set(offset);
        }
    }

    pub fn frames(
        &self,
    ) -> (
        impl Fn(u64) + use<>,
        impl FnMut(u64, Option<Instant>) + use<>,
    ) {
        let viewport = self.viewport.clone();
        let pending = Rc::new(RefCell::new(VecDeque::new()));
        let drawn = pending.clone();
        let encoded = move |seq| {
            // Headless Rune encodes frames but never reports presentations.
            let mut queue = drawn.borrow_mut();
            if queue.len() == 32 {
                queue.pop_front();
            }
            queue.push_back((seq, viewport.get()));
        };
        let mut visible = None;
        let mut count = self.counter();
        let presented = move |seq, at| {
            // Rune delivers drawn frames in submission order, including discarded frames.
            let mut queue = pending.borrow_mut();
            let Some(&(_, offset)) = queue.front().filter(|(id, _)| *id == seq) else {
                return;
            };
            queue.pop_front();
            if let Some(at) = at {
                let moved = visible.replace(offset).is_some_and(|old| old != offset);
                count(at, moved);
            }
        };
        (encoded, presented)
    }

    fn counter(&self) -> impl FnMut(Instant, bool) + use<> {
        let latest = self.latest.clone();
        let label = self.label.clone();
        let mut frames = VecDeque::<(Instant, u64)>::with_capacity(32);
        let mut previous = None;
        let mut total = 0;
        let mut published = None;
        let mut sparse_since = None;
        let window = Duration::from_millis(200);
        move |now, moved| {
            if previous.is_some_and(|at| now <= at) {
                return;
            }
            previous = Some(now);
            total += 1;
            // Movement bounds the window; every actual presentation inside it counts.
            if !moved {
                return;
            }
            if let Some(&(last, index)) = frames.back()
                && (now - last >= Duration::from_secs(1)
                    || (now - last > window && total > index + 1))
            {
                frames.clear();
                published = None;
                sparse_since = None;
            }
            frames.push_back((now, total));
            // Keep four intervals even when rendering is too slow to fit them in one window.
            while frames.len() > 5 && now - frames[0].0 > window {
                frames.pop_front();
            }
            if frames.len() < 5 {
                return;
            }
            let (start, first) = frames[0];
            let span = now - start;
            // One sparse window can straddle idle. Confirm slow cadence for another window.
            if span > window {
                if now - *sparse_since.get_or_insert(now) < window {
                    return;
                }
            } else if sparse_since.take().is_some() {
                published = None;
            }
            let rate = ((total - first) as f64 / span.as_secs_f64()).round() as u32;
            // Retain the final window even if the gesture ends between label updates.
            latest.set(Some((now, rate)));
            if published.is_none_or(|at| now - at >= Duration::from_millis(100)) {
                published = Some(now);
                label.set(format!("{rate} FPS"));
            }
        }
    }

    pub fn poll(&mut self, now: Instant, tx: &mut rune::Tx) {
        let Some((at, rate)) = self.latest.get() else {
            return;
        };
        if self.deadline.is_some_and(|due| now < due) {
            return;
        }
        let due = at + Duration::from_secs(1);
        if now < due {
            self.deadline = Some(due);
            tx.wake_after(due - now);
        } else {
            self.latest.set(None);
            self.deadline = None;
            self.label.set(format!("Last {rate}"));
        }
    }
}

#[test]
fn motion_bounds_presentations_but_does_not_limit_their_rate() {
    let mut fps = Fps::default();
    let (encoded, mut presented) = fps.frames();
    let start = Instant::now();
    let mut pos = rune::ScrollPos::default();
    for i in 0..40 {
        encoded(100 + i);
    }
    for i in 0..40 {
        presented(100 + i, None);
    }
    for i in 0..12 {
        fps.watch(1)(pos);
        encoded(i);
        presented(i, Some(start + Duration::from_millis(i * 8)));
    }
    assert_eq!(&*fps.label.get(), "— FPS");
    for i in 0..10 {
        pos.offset[1] = (i / 2 + 1) as f32;
        fps.watch(1)(pos);
        encoded(i + 12);
    }
    for i in 0..10 {
        presented(i + 12, Some(start + Duration::from_millis(100 + i * 10)));
    }
    assert_eq!(&*fps.label.get(), "100 FPS");
    pos.offset[0] = 4.;
    fps.watch(0)(pos);
    encoded(22);
    presented(22, None);
    pos.offset[0] = 0.;
    fps.watch(0)(pos);
    for i in 23..50 {
        encoded(i);
        presented(i, Some(start + Duration::from_millis(i * 20)));
    }
    fps.poll(
        start + Duration::from_millis(1180),
        &mut rune::Tx::default(),
    );
    assert_eq!(&*fps.label.get(), "Last 100");
}

#[test]
fn slow_motion_counts_presentations_without_inventing_missing_frames() {
    let mut fps = Fps::default();
    let mut frame = fps.counter();
    let start = Instant::now();
    for tick in 0..=24 {
        if !matches!(tick, 7 | 18 | 21) {
            let moved = matches!(tick, 0 | 3 | 4 | 6 | 11 | 12 | 15 | 24);
            frame(start + Duration::from_secs_f64(tick as f64 / 120.), moved);
        }
    }
    fps.poll(start + Duration::from_secs(2), &mut rune::Tx::default());
    assert_eq!(&*fps.label.get(), "Last 105");
}

#[test]
fn stationary_tail_cannot_turn_a_single_jump_into_a_new_measurement() {
    let fps = Fps::default();
    let mut frame = fps.counter();
    let start = Instant::now();
    for i in 0..=60 {
        frame(start + Duration::from_millis(i * 10), i <= 4 || i == 60);
    }
    assert_eq!(&*fps.label.get(), "100 FPS");
}

#[test]
fn sustained_two_fps_is_not_idle() {
    let fps = Fps::default();
    let mut frame = fps.counter();
    let start = Instant::now();
    for i in 0..=6 {
        frame(start + Duration::from_millis(i * 500), true);
    }
    assert_eq!(&*fps.label.get(), "2 FPS");
}

#[test]
fn idle_is_distinct_from_motion_even_when_the_rate_repeats() {
    let mut fps = Fps::default();
    let mut frame = fps.counter();
    let mut tx = rune::Tx::default();
    let start = Instant::now();
    for (i, hz) in [60, 60, 120].into_iter().enumerate() {
        let at = start + Duration::from_secs(i as u64 * 3);
        for n in 0..=4 {
            let t = at + Duration::from_secs_f64(n as f64 / hz as f64);
            frame(t, true);
            frame(t, true);
            fps.poll(t, &mut tx);
        }
        assert_eq!(&*fps.label.get(), format!("{hz} FPS"));
        fps.poll(at + Duration::from_secs(2), &mut tx);
        assert_eq!(&*fps.label.get(), format!("Last {hz}"));
    }
}

#[test]
fn a_refresh_before_a_short_scroll_does_not_stick_in_the_final_rate() {
    let mut fps = Fps::default();
    let mut frame = fps.counter();
    let start = Instant::now();
    for ms in [0, 180, 196, 212, 228, 244] {
        frame(start + Duration::from_millis(ms), true);
    }
    assert_eq!(&*fps.label.get(), "63 FPS");
    fps.poll(start + Duration::from_secs(2), &mut rune::Tx::default());
    assert_eq!(&*fps.label.get(), "Last 63");
}

#[test]
fn idle_gap_between_bursts_never_publishes_a_gesture_average() {
    let fps = Fps::default();
    let mut frame = fps.counter();
    let start = Instant::now();
    for ms in [0, 8, 16, 24, 32, 240, 256, 272, 288] {
        frame(start + Duration::from_millis(ms), true);
    }
    assert_eq!(&*fps.label.get(), "125 FPS");
    frame(start + Duration::from_millis(304), true);
    assert_eq!(&*fps.label.get(), "63 FPS");
}

#[test]
fn slow_frames_count_but_do_not_stick_after_recovery() {
    let fps = Fps::default();
    let mut frame = fps.counter();
    let start = Instant::now();
    for i in 0..=7 {
        frame(start + Duration::from_millis(i * 80), true);
    }
    assert_eq!(&*fps.label.get(), "13 FPS");
    for i in 1..=15 {
        frame(start + Duration::from_millis(560 + i * 16), true);
    }
    assert_eq!(&*fps.label.get(), "63 FPS");
}
