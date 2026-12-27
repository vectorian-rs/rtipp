use crate::Capture;
use std::collections::VecDeque;
use std::time::{Duration, Instant, SystemTime};

// 41 points at 3s including both endpoints, with room for rapid resumes.
const LIMIT: usize = 64;
const WINDOW: Duration = Duration::from_secs(120);

#[derive(Debug, PartialEq)]
pub struct Point {
    pub sampled: Instant,
    pub at: SystemTime,
    pub gap_before: bool,
    pub cpu_percent: Option<f32>,
    pub cores: Box<[Option<f32>]>,
    pub gpu_percent: Option<f32>,
    pub used_bytes: u64,
    pub rx_tx_bytes_per_sec: Option<(f64, f64)>,
}

impl Point {
    pub fn new(sampled: Instant, c: &Capture, gap_before: bool) -> Self {
        Self {
            sampled,
            at: c.at,
            gap_before,
            cpu_percent: c.cpu,
            cores: c.overview.cores.as_slice().into(),
            gpu_percent: c.overview.gpu.usage,
            used_bytes: c.used,
            rx_tx_bytes_per_sec: c.overview.rates,
        }
    }
}

#[derive(Default)]
pub struct History {
    pub points: VecDeque<Point>,
}

impl History {
    pub fn expire(&mut self, now: Instant) {
        while self
            .points
            .front()
            .is_some_and(|p| now.duration_since(p.sampled) > WINDOW)
        {
            self.points.pop_front();
        }
    }

    pub fn push(&mut self, point: Point) {
        if self
            .points
            .back()
            .is_some_and(|p| p.sampled > point.sampled)
        {
            return;
        }
        self.expire(point.sampled);
        if self.points.len() == LIMIT {
            self.points.pop_front();
        }
        self.points.push_back(point);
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
        spike.cpu = Some(99.5);
        spike.overview.cores = vec![None, Some(99.5)];
        spike.overview.gpu.usage = Some(0.0);
        spike.overview.rates = Some((0.0, 321.5));
        let mut slot = s.latest.lock().unwrap();
        slot.publish((0, Ok(capture())), Some(start));
        slot.publish((0, Ok(spike)), Some(start + Duration::from_millis(7500)));
        slot.publish((0, Err("failed".into())), None);
        slot.publish((0, Ok(capture())), Some(end));
        drop(slot);
        assert!(s.poll());
        let points = &s.history.points;
        assert_eq!(points.len(), 3);
        assert_eq!(points[0].sampled, start);
        assert_eq!(points[0].cpu_percent, None);
        assert_eq!(points[0].gpu_percent, None);
        assert_eq!(points[0].rx_tx_bytes_per_sec, None);
        assert_eq!(
            points[1],
            Point {
                sampled: start + Duration::from_millis(7500),
                at: SystemTime::UNIX_EPOCH + Duration::from_secs(8),
                gap_before: false,
                cpu_percent: Some(99.5),
                cores: Box::new([None, Some(99.5)]),
                gpu_percent: Some(0.0),
                used_bytes: 123456,
                rx_tx_bytes_per_sec: Some((0.0, 321.5)),
            }
        );
        assert_eq!(points[2], Point::new(end, &capture(), true));
        assert!(!s.poll());
    }

    #[test]
    fn pause_freezes_resume_expires_and_late_results_never_cross_generations() {
        let mut s = State::new();
        let now = Instant::now();
        let old = now - WINDOW - Duration::from_secs(1);
        s.history.push(Point::new(old, &capture(), true));
        s.history
            .push(Point::new(now - Duration::from_secs(5), &capture(), false));
        s.toggle();
        s.latest
            .lock()
            .unwrap()
            .publish((0, Ok(capture())), Some(now));
        assert!(!s.poll());
        assert_eq!(s.history.points.len(), 2);
        s.toggle();
        assert_eq!(s.history.points.len(), 1);
        let mut slot = s.latest.lock().unwrap();
        slot.publish((0, Ok(capture())), Some(now));
        slot.publish((2, Ok(capture())), Some(now));
        drop(slot);
        assert!(s.poll());
        assert_eq!(s.history.points.len(), 2);
        assert!(s.history.points[1].gap_before);
        s.latest
            .lock()
            .unwrap()
            .publish((2, Ok(capture())), Some(old));
        assert!(s.poll());
        assert_eq!(s.history.points.len(), 2);
    }

    #[test]
    fn delivery_and_failure_age_out_old_points_without_replacing_stale_data() {
        let mut s = State::new();
        let old = Instant::now() - WINDOW - Duration::from_secs(1);
        s.latest
            .lock()
            .unwrap()
            .publish((0, Ok(capture())), Some(old));
        assert!(s.poll());
        assert!(s.history.points.is_empty());
        s.history.push(Point::new(old, &capture(), true));
        s.latest
            .lock()
            .unwrap()
            .publish((0, Err("failed".into())), None);
        assert!(s.poll());
        assert!(s.history.points.is_empty());
        assert!(s.capture.is_some() && s.error.is_some());
    }

    #[test]
    fn hard_cap_and_inclusive_monotonic_window() {
        let mut h = History::default();
        let start = Instant::now();
        let mut sample = capture();
        sample.overview.cores = vec![Some(10.); 32];
        for i in 0..=LIMIT {
            h.push(Point::new(
                start + Duration::from_millis(i as u64),
                &sample,
                false,
            ));
        }
        assert_eq!(h.points.len(), LIMIT);
        let core_bytes: usize = h.points.iter().map(|pt| size_of_val(&*pt.cores)).sum();
        assert_eq!(core_bytes, LIMIT * 32 * size_of::<Option<f32>>());
        assert!(h.points.capacity() * size_of::<Point>() + core_bytes <= 23 * 1024);
        assert_eq!(h.points[0].sampled, start + Duration::from_millis(1));
        h.expire(h.points[0].sampled + WINDOW);
        assert_eq!(h.points.len(), LIMIT);
        h.expire(h.points[0].sampled + WINDOW + Duration::from_nanos(1));
        assert_eq!(h.points.len(), LIMIT - 1);
    }
}
