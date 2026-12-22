mod view;

use rune::{AppSpec, TextEdit};
use sample::{Capture, Row};
use view::Column;

struct State {
    capture: Capture,
    paused: bool,
    fixture_tick: Option<u64>,
    query: TextEdit,
    column: Column,
    descending: bool,
    order: Vec<usize>,
    selected: Option<(u32, Option<u64>)>,
}

impl State {
    fn new(capture: Capture) -> Self {
        let mut state = Self {
            capture,
            paused: false,
            fixture_tick: Some(0),
            query: TextEdit::new(""),
            column: Column::Cpu,
            descending: true,
            order: Vec::new(),
            selected: None,
        };
        state.reorder();
        state
    }

    fn apply(&mut self, capture: Capture) {
        if self.paused {
            return;
        }
        if matches!(self.selected, Some((_, None))) {
            self.selected = None;
        }
        self.capture = capture;
        self.reorder();
    }
}

fn main() {
    rune::run(AppSpec {
        poll: Some(sample::advance),
        on_key: Some(view::shortcut),
        min_size: Some((720.0, 360.0)),
        ..AppSpec::new(
            "topppp",
            (940.0, 660.0),
            || State::new(sample::fixture(0)),
            view::window,
        )
    });
}

// Temporary stand-in for src/sample.rs.
mod sample {
    use std::time::{Duration, SystemTime};

    pub fn advance(s: &mut super::State, now: f64, tx: &mut rune::Tx) -> bool {
        if s.paused {
            s.fixture_tick = None;
            return false;
        }
        let tick = (now / 3.0) as u64;
        tx.wake_at((tick + 1) as f64 * 3.0);
        if s.fixture_tick.replace(tick) == Some(tick) {
            return false;
        }
        s.apply(fixture(tick));
        true
    }

    pub struct Capture {
        pub at: SystemTime,
        pub cpu: Option<f32>,
        pub used: u64,
        pub total: u64,
        pub rows: Vec<Row>,
    }
    pub struct Row {
        pub pid: u32,
        pub start: Option<u64>,
        pub name: String,
        pub status: String,
        pub cpu: Option<f32>,
        pub rss: Option<u64>,
        pub runtime: Option<u64>,
    }

    pub fn fixture(tick: u64) -> Capture {
        let names = [
            "Aurora Studio",
            "Nimbus Renderer",
            "Café Index",
            "雲のノート",
            "Lighthouse Preview — Document Synchronization Helper (Background)",
            "Orbit Audio",
            "Lantern",
            "Pebble Sync",
            "Canvas Worker",
            "Harbor Terminal",
            "Quartz Cache",
            "Atlas Search",
        ];
        let rows = (0_u64..2000)
            .map(|i| {
                let name = names[i as usize % names.len()];
                let cpu = match i {
                    0 => Some(152.4 + (tick % 7) as f32),
                    1 => Some(63.7),
                    2..=11 => Some((120 - i * 6 + tick * (i % 3)) as f32 % 120.0 / 3.0),
                    _ if i % 23 == 0 => None,
                    _ if i % 17 == 0 => Some(((i * 13 + tick) % 10) as f32 / 10.0),
                    _ => Some(0.0),
                };
                Row {
                    pid: 314 + i as u32 * 7,
                    start: (i % 37 != 13).then_some(1700000000 + i),
                    name: if i < 12 {
                        name.into()
                    } else {
                        format!("{name} {}", i / 12)
                    },
                    status: if cpu.is_some_and(|v| v > 0.0) {
                        "Running"
                    } else {
                        "Sleeping"
                    }
                    .into(),
                    cpu,
                    rss: (i % 19 != 7).then_some(if i < 12 {
                        (36 + (i * 181 + 1100) % 1200) << 20
                    } else {
                        (64 + i * 41 % 2500) << 10
                    }),
                    runtime: (i % 31 != 9).then_some((i * 317 + 7421) % 280000 + tick * 3),
                }
            })
            .collect();
        Capture {
            at: SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000 + 3 * tick),
            cpu: Some(56.0 + (tick % 9) as f32),
            used: (14410 + tick % 1024) << 20,
            total: 32 << 30,
            rows,
        }
    }
}
