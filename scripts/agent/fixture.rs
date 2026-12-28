use crate::{Capture, Row};
use std::time::{Duration, UNIX_EPOCH};

pub fn capture(tick: u32, shift: u32) -> Capture {
    let rows = (0..2000)
        .map(|i| Row {
            pid: 3000 + i,
            start: Some(1),
            name: format!("Worker {i}"),
            cpu: Some(((i + shift) % 2000) as f32 / 20.),
            rss: Some((i + tick) as u64 * 1024 * 1024),
            status: "Running",
            ..Default::default()
        })
        .collect();
    Capture {
        at: UNIX_EPOCH + Duration::from_secs(tick as u64 * 3),
        cpu: Some((tick % 100) as f32),
        used: 1 << 30,
        total: 4 << 30,
        rows,
        overview: Default::default(),
    }
}
