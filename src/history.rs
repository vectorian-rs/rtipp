use crate::Capture;
use std::collections::VecDeque;
use std::time::{Duration, Instant, SystemTime};

// One-second readings, including both endpoints.
const LIMIT: usize = 121;
const WINDOW: Duration = Duration::from_secs(120);

#[derive(Debug, PartialEq)]
pub struct Point {
    pub sampled: Instant,
    pub at: SystemTime,
    pub gap_before: bool,
    pub cores: Vec<Option<f32>>,
    pub gpu_percent: Option<f32>,
    pub rx_tx_bytes_per_sec: Option<(f64, f64)>,
}

#[derive(Default)]
pub struct History {
    // Active samples are the suffix; expired slots retain their per-core buffers.
    slots: VecDeque<Point>,
    len: usize,
}

impl History {
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = &Point> + ExactSizeIterator {
        self.slots.iter().skip(self.slots.len() - self.len)
    }

    pub fn clear(&mut self) {
        self.len = 0;
    }

    pub fn expire(&mut self, now: Instant) {
        while self.len > 0 && now.duration_since(self.slots[LIMIT - self.len].sampled) > WINDOW {
            self.len -= 1;
        }
    }

    fn next(&mut self, sampled: Instant, cores: usize) -> Option<&mut Point> {
        if self.len > 0 && self.slots.back()?.sampled > sampled {
            return None;
        }
        if self.slots.is_empty() {
            self.slots = VecDeque::with_capacity(LIMIT);
            self.slots.resize_with(LIMIT, || Point {
                sampled,
                at: SystemTime::UNIX_EPOCH,
                gap_before: false,
                cores: vec![None; cores],
                gpu_percent: None,
                rx_tx_bytes_per_sec: None,
            });
        }
        self.expire(sampled);
        self.slots.rotate_left(1);
        self.len = (self.len + 1).min(LIMIT);
        self.slots.back_mut()
    }

    pub fn record(&mut self, sampled: Instant, c: &Capture, gap_before: bool) {
        if let Some(slot) = self.next(sampled, c.overview.cores.len()) {
            slot.sampled = sampled;
            slot.at = c.at;
            slot.gap_before = gap_before;
            slot.cores.clone_from(&c.overview.cores);
            slot.gpu_percent = c.overview.gpu.usage;
            slot.rx_tx_bytes_per_sec = c.overview.rates;
        }
    }

    pub fn append(&mut self, pending: &mut Self) {
        for point in pending.slots.iter_mut().skip(LIMIT - pending.len) {
            if let Some(slot) = self.next(point.sampled, point.cores.len()) {
                std::mem::swap(slot, point);
            }
        }
        pending.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::State;

    fn capture() -> Capture {
        Capture {
            at: SystemTime::UNIX_EPOCH,
            cpu: None,
            used: 123456,
            total: 234567,
            overview: Default::default(),
            rows: vec![],
        }
    }

    #[test]
    fn irregular_captures_survive_coalescing_with_original_units_and_gaps() {
        let mut s = State::new();
        let end = Instant::now();
        let start = end - Duration::from_millis(17500);
        let mut spike = capture();
        spike.at += Duration::from_secs(8);
        spike.overview.cores = vec![None, Some(99.5)];
        spike.overview.gpu.usage = Some(0.0);
        spike.overview.rates = Some((0.0, 321.5));
        let mut slot = s.latest.lock().unwrap();
        slot.publish((0, Ok(capture())), Some(start), true);
        slot.publish(
            (0, Ok(spike)),
            Some(start + Duration::from_millis(7500)),
            true,
        );
        slot.publish((0, Err("failed".into())), None, true);
        slot.publish((0, Ok(capture())), Some(end), true);
        drop(slot);
        assert!(s.poll());
        let points: Vec<_> = s.history.iter().collect();
        assert_eq!(points.len(), 3);
        assert_eq!(points[0].sampled, start);
        assert_eq!(points[0].gpu_percent, None);
        assert_eq!(points[0].rx_tx_bytes_per_sec, None);
        assert_eq!(
            *points[1],
            Point {
                sampled: start + Duration::from_millis(7500),
                at: SystemTime::UNIX_EPOCH + Duration::from_secs(8),
                gap_before: false,
                cores: vec![None, Some(99.5)],
                gpu_percent: Some(0.0),
                rx_tx_bytes_per_sec: Some((0.0, 321.5)),
            }
        );
        assert_eq!(points[2].sampled, end);
        assert!(points[2].gap_before);
        assert!(!s.poll());
    }

    #[test]
    fn pause_freezes_resume_expires_and_late_results_never_cross_generations() {
        let mut s = State::new();
        let now = Instant::now();
        let old = now - WINDOW - Duration::from_secs(1);
        s.history.record(old, &capture(), true);
        s.history
            .record(now - Duration::from_secs(5), &capture(), false);
        s.toggle();
        s.latest
            .lock()
            .unwrap()
            .publish((0, Ok(capture())), Some(now), true);
        assert!(!s.poll());
        assert_eq!(s.history.iter().len(), 2);
        s.toggle();
        assert_eq!(s.history.iter().len(), 1);
        let mut slot = s.latest.lock().unwrap();
        slot.publish((0, Ok(capture())), Some(now), true);
        slot.publish((2, Ok(capture())), Some(now), true);
        drop(slot);
        assert!(s.poll());
        assert_eq!(s.history.iter().len(), 2);
        assert!(s.history.iter().nth(1).unwrap().gap_before);
        s.latest
            .lock()
            .unwrap()
            .publish((2, Ok(capture())), Some(old), true);
        assert!(s.poll());
        assert_eq!(s.history.iter().len(), 2);
    }

    #[test]
    fn delivery_and_failure_age_out_old_points_without_replacing_stale_data() {
        let mut s = State::new();
        let old = Instant::now() - WINDOW - Duration::from_secs(1);
        s.latest
            .lock()
            .unwrap()
            .publish((0, Ok(capture())), Some(old), true);
        assert!(s.poll());
        assert!(s.history.iter().len() == 0);
        s.history.record(old, &capture(), true);
        s.latest
            .lock()
            .unwrap()
            .publish((0, Err("failed".into())), None, true);
        assert!(s.poll());
        assert!(s.history.iter().len() == 0);
        assert!(s.capture.is_some() && s.error.is_some());
    }

    #[test]
    fn display_changes_do_not_thin_history_or_expose_partial_batches() {
        let mut s = State::new();
        let start = Instant::now() - Duration::from_secs(18);
        let mut last = None;
        let mut shown = vec![];
        for i in 0..=18 {
            let tick = start + Duration::from_secs(i);
            let seconds = if i <= 3 {
                3
            } else if i <= 8 {
                5
            } else {
                10
            };
            let due = crate::display_due(&mut last, tick, Duration::from_secs(seconds));
            let mut c = capture();
            c.used = i;
            c.overview.cores = vec![Some(i as f32)];
            assert_eq!(
                s.latest
                    .lock()
                    .unwrap()
                    .publish((0, Ok(c)), Some(tick), due),
                due
            );
            assert_eq!(s.poll(), due);
            if due {
                shown.push(s.capture.as_ref().unwrap().used);
            }
            assert_eq!(s.history.iter().len(), *shown.last().unwrap() as usize + 1);
        }
        assert_eq!(shown, [0, 3, 8, 18]);
        assert!(
            s.history
                .iter()
                .enumerate()
                .all(|(i, p)| p.cores[0] == Some(i as f32))
        );
    }

    #[test]
    fn hard_cap_and_inclusive_monotonic_window() {
        let mut h = History::default();
        let start = Instant::now();
        let mut sample = capture();
        sample.overview.cores = vec![Some(10.); 32];
        h.record(start, &sample, true);
        let first = h.iter().next().unwrap().cores.as_ptr();
        assert_eq!(h.slots.capacity(), LIMIT);
        for i in 1..=LIMIT {
            h.record(start + Duration::from_millis(i as u64), &sample, false);
        }
        assert_eq!(h.iter().len(), LIMIT);
        assert_eq!(h.iter().next_back().unwrap().cores.as_ptr(), first);
        let oldest = h.iter().next().unwrap().sampled;
        assert_eq!(oldest, start + Duration::from_millis(1));
        h.expire(oldest + WINDOW);
        assert_eq!(h.iter().len(), LIMIT);
        h.expire(oldest + WINDOW + Duration::from_nanos(1));
        assert_eq!(h.iter().len(), LIMIT - 1);
    }
}
