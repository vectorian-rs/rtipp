use std::cell::Cell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::time::{Duration, Instant};

pub struct Fps {
    pub label: rune::LiveText,
    latest: Rc<Cell<Option<(Instant, u32)>>>,
    deadline: Option<Instant>,
}

impl Default for Fps {
    fn default() -> Self {
        Self {
            label: rune::LiveText::new("— FPS"),
            latest: Rc::default(),
            deadline: None,
        }
    }
}

impl Fps {
    pub fn counter(&self) -> impl FnMut(Instant) + use<> {
        let latest = self.latest.clone();
        let label = self.label.clone();
        let mut frames = VecDeque::<Instant>::with_capacity(32);
        let mut published = None;
        move |now| {
            if let Some(&last) = frames.back() {
                if now <= last {
                    return;
                }
                if now - last > Duration::from_millis(250) {
                    frames.clear();
                    published = None;
                }
            }
            frames.push_back(now);
            let window = Duration::from_millis(200);
            // Wait one more frame if the first interval could include idle time.
            if frames.len() == 5 && now - frames[0] > window {
                return;
            }
            // Keep at least four intervals so slow sustained motion is still measured.
            while frames.len() > 5 && now - frames[0] > window {
                frames.pop_front();
            }
            if frames.len() < 5 {
                return;
            }
            let rate = ((frames.len() - 1) as f64 / (now - frames[0]).as_secs_f64()).round() as u32;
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
fn idle_is_distinct_from_motion_even_when_the_rate_repeats() {
    let mut fps = Fps::default();
    let mut frame = fps.counter();
    let mut tx = rune::Tx::default();
    let start = Instant::now();
    for (i, hz) in [60, 60, 120].into_iter().enumerate() {
        let at = start + Duration::from_secs(i as u64 * 3);
        for n in 0..=4 {
            let t = at + Duration::from_secs_f64(n as f64 / hz as f64);
            frame(t);
            frame(t);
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
        frame(start + Duration::from_millis(ms));
    }
    assert_eq!(&*fps.label.get(), "63 FPS");
    fps.poll(start + Duration::from_secs(2), &mut rune::Tx::default());
    assert_eq!(&*fps.label.get(), "Last 63");
}

#[test]
fn slow_frames_count_but_do_not_stick_after_recovery() {
    let fps = Fps::default();
    let mut frame = fps.counter();
    let start = Instant::now();
    for i in 0..=6 {
        frame(start + Duration::from_millis(i * 80));
    }
    assert_eq!(&*fps.label.get(), "13 FPS");
    for i in 1..=15 {
        frame(start + Duration::from_millis(480 + i * 16));
    }
    assert_eq!(&*fps.label.get(), "63 FPS");
}
