use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct Fps {
    latest: Rc<Cell<Option<(Instant, u32)>>>,
    expires: Option<Instant>,
    pub shown: Option<u32>,
}

impl Fps {
    pub fn counter(&self) -> impl FnMut(Instant) + use<> {
        let latest = self.latest.clone();
        let mut start = Instant::now();
        let mut last = None;
        let mut intervals = 0;
        move |now| {
            if last.is_some_and(|prev| now <= prev) {
                return;
            }
            // Isolated refreshes are not a scrolling burst.
            if last
                .replace(now)
                .is_none_or(|prev| now - prev > Duration::from_millis(250))
            {
                start = now;
                intervals = 0;
                return;
            }
            intervals += 1;
            let elapsed = now - start;
            if elapsed >= Duration::from_millis(500) {
                let rate = (f64::from(intervals) / elapsed.as_secs_f64()).round();
                latest.set(Some((now, rate as u32)));
                start = now;
                intervals = 0;
            }
        }
    }

    pub fn poll(&mut self, now: Instant, tx: &mut rune::Tx) -> bool {
        let previous = self.shown;
        if let Some((at, rate)) = self.latest.take() {
            let until = at + Duration::from_secs(1);
            self.expires = Some(until);
            if until > now {
                self.shown = Some(rate);
                tx.wake_after(until - now);
            }
        }
        if self.expires.is_some_and(|until| now >= until) {
            self.shown = None;
        }
        previous != self.shown
    }
}

#[test]
fn measured_intervals_expire_without_counting_idle_refreshes() {
    let mut fps = Fps::default();
    let mut frame = fps.counter();
    let mut tx = rune::Tx::default();
    let start = Instant::now();
    frame(start);
    for hz in [60, 120] {
        let at = start + Duration::from_secs(hz);
        for i in 0..=hz {
            let t = at + Duration::from_secs_f64(i as f64 / hz as f64);
            frame(t);
            frame(t);
            fps.poll(t, &mut tx);
        }
        assert_eq!(fps.shown, Some(hz as u32));
        assert!(!fps.poll(at + Duration::from_millis(1500), &mut tx));
        assert!(fps.poll(at + Duration::from_secs(2), &mut tx));
        assert_eq!(fps.shown, None);
        frame(at + Duration::from_secs(3));
        assert!(!fps.poll(at + Duration::from_secs(3), &mut tx));
    }
}
