mod sample;
mod view;

use rune::{AppSpec, TextEdit};
use sample::{Capture, Row, Sampler};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};
use view::Column;

type Reading = (u64, Result<Capture, String>);

struct State {
    capture: Option<Capture>,
    error: Option<String>,
    paused: bool,
    generation: u64,
    control: Option<mpsc::Sender<Option<u64>>>,
    latest: Arc<Mutex<Option<Reading>>>,
    font_size: u8,
    query: TextEdit,
    column: Column,
    descending: bool,
    order: Vec<usize>,
    selected: Option<(u32, Option<u64>)>,
}

impl State {
    fn new() -> Self {
        Self {
            capture: None,
            error: None,
            paused: false,
            generation: 0,
            control: None,
            latest: Arc::default(),
            font_size: view::DEFAULT_SIZE,
            query: TextEdit::new(""),
            column: Column::Cpu,
            descending: true,
            order: Vec::new(),
            selected: None,
        }
    }

    fn toggle(&mut self) {
        self.paused = !self.paused;
        self.generation += 1;
        if let Some(tx) = &self.control {
            let _ = tx.send((!self.paused).then_some(self.generation));
        }
    }

    fn apply(&mut self, (generation, result): Reading) -> bool {
        if self.paused || self.generation != generation {
            return false;
        }
        match result {
            Ok(capture) => {
                if matches!(self.selected, Some((_, None))) {
                    self.selected = None;
                }
                self.error = None;
                self.capture = Some(capture);
                self.reorder();
            }
            Err(error) => self.error = Some(error),
        }
        true
    }
}

fn setup(s: &mut State, wake: rune::Waker) {
    let (tx, rx) = mpsc::channel();
    s.control = Some(tx);
    let latest = s.latest.clone();
    std::thread::spawn(move || {
        let mut generation = 0;
        let mut sampler = Sampler::new();
        let mut next = Instant::now();
        let interval = Duration::from_secs(3);
        loop {
            match rx.recv_timeout(next.saturating_duration_since(Instant::now())) {
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Ok(command) => {
                    let Some(id) = command.or_else(|| rx.recv().ok().flatten()) else {
                        break;
                    };
                    generation = id;
                    sampler = Sampler::new();
                    next = Instant::now();
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    let result = sampler.capture();
                    *latest.lock().unwrap() = Some((generation, result));
                    wake();
                    next += interval;
                    if next <= Instant::now() {
                        next = Instant::now() + interval;
                    }
                }
            }
        }
    });
}

fn main() {
    rune::run(AppSpec {
        setup: Some(setup),
        poll: Some(|s, _, _| {
            let reading = s.latest.lock().unwrap().take();
            reading.is_some_and(|r| s.apply(r))
        }),
        families: (".SF NS", "ui-monospace"),
        on_key: Some(view::shortcut),
        min_size: Some((720.0, 360.0)),
        ..AppSpec::new("topppp", (940.0, 660.0), State::new, view::window)
    });
}
