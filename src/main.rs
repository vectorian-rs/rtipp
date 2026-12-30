mod fps;
mod history;
mod sample;
mod view;

use history::History;
use rune::{AppSpec, TextEdit};
use sample::{Capture, Identity, Paths, Row, Sampler};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};
use view::Column;

type Reading = (u64, Result<Capture, String>);

enum Command {
    OpenMonitor,
    Run(Option<u64>),
    Interval(Duration),
    Inspect {
        version: u64,
        all: bool,
        ids: Vec<Identity>,
    },
}

#[derive(Default)]
struct Latest {
    monitor_error: Option<bool>,
    reading: Option<Reading>,
    // Preserve spikes even when the UI skips intermediate process tables.
    pending: History,
    generation: Option<u64>,
    gap: bool,
    paths: Option<(u64, Paths)>,
    paths_from_capture: bool,
}

impl Latest {
    fn publish(&mut self, reading: Reading, sampled: Option<Instant>) {
        let (generation, result) = &reading;
        if self.generation != Some(*generation) {
            self.pending.clear();
            self.generation = Some(*generation);
            self.gap = true;
        }
        if let (Ok(capture), Some(sampled)) = (result, sampled) {
            self.pending.record(sampled, capture, self.gap);
            self.gap = false;
        } else {
            self.gap = true;
        }
        self.reading = Some(reading);
    }
}

struct State {
    fps: fps::Fps,
    history: History,
    capture: Option<Capture>,
    error: Option<String>,
    paused: bool,
    interval_secs: u64,
    generation: u64,
    control: Option<mpsc::Sender<Command>>,
    latest: Arc<Mutex<Latest>>,
    paths: Paths,
    inspection: u64,
    show_path: bool,
    show_parent: bool,
    pins: std::collections::HashSet<Identity>,
    monitor_error: bool,
    theme: view::Theme,
    metric: &'static str,
    font_size: u8,
    query: TextEdit,
    column: Column,
    descending: bool,
    tree: view::Tree,
    core_meters: bool,
    order: Vec<usize>,
    selected: Option<(u32, Option<u64>)>,
}

impl State {
    fn new() -> Self {
        Self {
            fps: fps::Fps::default(),
            history: History::default(),
            capture: None,
            error: None,
            paused: false,
            interval_secs: 3,
            generation: 0,
            control: None,
            paths: Paths::new(),
            inspection: 0,
            show_path: false,
            show_parent: false,
            pins: Default::default(),
            monitor_error: false,
            latest: Arc::default(),
            theme: view::Theme::Midnight,
            metric: view::METRICS[0],
            font_size: view::DEFAULT_SIZE,
            query: TextEdit::new(""),
            column: Column::Cpu,
            descending: true,
            tree: Default::default(),
            core_meters: false,
            order: Vec::new(),
            selected: None,
        }
    }

    fn cycle_interval(&mut self) {
        self.interval_secs = match self.interval_secs {
            3 => 5,
            5 => 10,
            _ => 3,
        };
        if let Some(tx) = &self.control {
            let _ = tx.send(Command::Interval(Duration::from_secs(self.interval_secs)));
        }
    }

    fn toggle(&mut self) {
        self.paused = !self.paused;
        self.generation += 1;
        if let Some(tx) = &self.control {
            let _ = tx.send(Command::Run((!self.paused).then_some(self.generation)));
        }
    }

    fn select(&mut self, id: Option<(u32, Option<u64>)>) {
        if self.selected == id {
            return;
        }
        self.selected = id;
        if !self.show_path {
            self.inspect();
        }
    }

    fn inspect(&mut self) {
        self.inspection += 1;
        self.paths.clear();
        if let Some(tx) = &self.control {
            let ids = if self.show_path {
                self.capture
                    .as_ref()
                    .map(sample::identities)
                    .unwrap_or_default()
            } else {
                self.selected
                    .and_then(|(pid, start)| start.map(|start| (pid, start)))
                    .into_iter()
                    .collect()
            };
            let _ = tx.send(Command::Inspect {
                version: self.inspection,
                all: self.show_path,
                ids,
            });
        }
    }

    fn poll(&mut self) -> bool {
        let mut slot = self.latest.lock().unwrap();
        let reading = slot.reading.take();
        let current = reading
            .as_ref()
            .is_some_and(|(generation, _)| !self.paused && self.generation == *generation);
        if current {
            self.history.append(&mut slot.pending);
        } else if reading.is_some() {
            slot.pending.clear();
        }
        let paths = slot.paths.take();
        let paths_from_capture = std::mem::take(&mut slot.paths_from_capture);
        let monitor_error = slot.monitor_error.take();
        drop(slot);
        if let Some(error) = monitor_error {
            self.monitor_error = error;
        }
        let updated = if let Some((version, paths)) = paths
            && version == self.inspection
            && (!paths_from_capture || current)
        {
            self.paths = paths;
            true
        } else {
            false
        };
        let changed = reading.is_some_and(|r| self.apply(r));
        if updated && !changed && self.column == Column::Path {
            self.reorder();
        }
        changed || updated || monitor_error.is_some()
    }

    fn apply(&mut self, (generation, result): Reading) -> bool {
        if self.paused || self.generation != generation {
            return false;
        }
        match result {
            Ok(capture) => {
                if matches!(self.selected, Some((_, None))) {
                    self.select(None);
                }
                self.error = None;
                self.pins.retain(|&(pid, start)| {
                    capture
                        .rows
                        .iter()
                        .any(|r| r.pid == pid && r.start == Some(start))
                });
                self.tree.refresh(&capture.rows);
                self.capture = Some(capture);
                self.reorder();
            }
            Err(error) => self.error = Some(error),
        }
        true
    }
}

fn reschedule(
    next: Option<Instant>,
    old: Duration,
    new: Duration,
    now: Instant,
) -> Option<Instant> {
    next.map(|at| {
        if at <= now {
            at
        } else {
            (at - old + new).max(now)
        }
    })
}

#[test]
fn interval_change_keeps_the_last_tick_as_anchor_and_never_resumes() {
    let t = Instant::now();
    let secs = Duration::from_secs;
    assert_eq!(
        reschedule(Some(t + secs(3)), secs(3), secs(5), t + secs(1)),
        Some(t + secs(5))
    );
    assert_eq!(
        reschedule(Some(t + secs(10)), secs(10), secs(3), t + secs(6)),
        Some(t + secs(6))
    );
    assert_eq!(reschedule(None, secs(5), secs(10), t), None);
}

fn setup(s: &mut State, wake: rune::Waker) {
    let (tx, rx) = mpsc::channel();
    s.control = Some(tx);
    let latest = s.latest.clone();
    let mut interval = Duration::from_secs(s.interval_secs);
    std::thread::spawn(move || {
        let mut generation = 0;
        let mut sampler = Sampler::new();
        let mut next = Some(Instant::now());
        let mut inspection = 0;
        let mut all_paths = false;
        let mut ids = Vec::new();
        loop {
            let command = match next {
                Some(at) => rx.recv_timeout(at.saturating_duration_since(Instant::now())),
                None => rx.recv().map_err(|_| mpsc::RecvTimeoutError::Disconnected),
            };
            let (reading, paths) = match command {
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Ok(Command::OpenMonitor) => {
                    let result = std::process::Command::new("/usr/bin/open")
                        .arg("/System/Applications/Utilities/Activity Monitor.app")
                        .status();
                    latest.lock().unwrap().monitor_error = Some(!result.is_ok_and(|s| s.success()));
                    wake();
                    continue;
                }
                Ok(Command::Interval(duration)) => {
                    next = reschedule(next, interval, duration, Instant::now());
                    interval = duration;
                    continue;
                }
                Ok(Command::Run(id)) => {
                    next = id.map(|id| {
                        generation = id;
                        sampler = Sampler::new();
                        Instant::now()
                    });
                    continue;
                }
                Ok(Command::Inspect {
                    version,
                    all,
                    ids: requested,
                }) => {
                    inspection = version;
                    all_paths = all;
                    ids = requested;
                    if ids.is_empty() {
                        continue;
                    }
                    (None, Some(sample::executables(&ids)))
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    let result = sampler.capture(all_paths, &ids);
                    let at = next.unwrap() + interval;
                    let now = Instant::now();
                    next = Some(if at <= now { now + interval } else { at });
                    match result {
                        Ok((capture, paths)) => (Some(Ok(capture)), Some(paths)),
                        Err(error) => (Some(Err(error)), None),
                    }
                }
            };
            let mut slot = latest.lock().unwrap();
            slot.paths_from_capture = reading.is_some();
            if let Some(result) = reading {
                slot.publish((generation, result), sampler.last);
            }
            slot.paths = paths.map(|paths| (inspection, paths));
            drop(slot);
            wake();
        }
    });
}

#[test]
#[ignore = "uses the live macOS process table and real sampler deadlines"]
fn live_worker_lifecycle() {
    let mut state = State::new();
    let (wake, events) = mpsc::channel();
    setup(&mut state, Arc::new(move || wake.send(()).unwrap()));
    let receive = |state: &mut State| {
        events.recv_timeout(Duration::from_secs(6)).unwrap();
        assert!(state.poll() && state.error.is_none());
        state.capture.as_ref().unwrap().at
    };
    let first = receive(&mut state);
    let mut child = std::process::Command::new("/bin/sleep")
        .arg("15")
        .spawn()
        .unwrap();
    let second = receive(&mut state);
    let present = |s: &State, pid| {
        s.capture
            .as_ref()
            .unwrap()
            .rows
            .iter()
            .any(|r| r.pid == pid)
    };
    let pid = child.id();
    child.kill().unwrap();
    child.wait().unwrap();
    assert!(second > first && present(&state, pid));
    state.toggle();
    assert_eq!(
        events.recv_timeout(Duration::from_secs(4)),
        Err(mpsc::RecvTimeoutError::Timeout)
    );
    state.toggle();
    assert!(receive(&mut state) > second && !present(&state, pid));
    state.toggle();
    drop(state);
    assert_eq!(
        events.recv_timeout(Duration::from_secs(1)),
        Err(mpsc::RecvTimeoutError::Disconnected)
    );
}

fn main() {
    let state = State::new();
    let (encoded, mut presented) = state.fps.frames();
    AppSpec {
        setup: Some(setup),
        poll: Some(|s, _, tx| {
            s.fps.poll(Instant::now(), tx);
            s.poll()
        }),
        families: (".SF NS", "ui-monospace"),
        on_key: Some(view::shortcut),
        min_size: Some((720.0, 360.0)),
        ..AppSpec::new("rtipp", (1160.0, 740.0), State::new, view::window)
    }
    .with_state(state)
    .on_frame_encoded(move |frame| {
        if frame.outcome() == rune::FrameOutcome::Drawn {
            encoded(frame.seq());
        }
    })
    .on_frame_presented(move |frame| presented(frame.seq(), frame.presented_at()))
    .color_scheme(rune::ColorScheme::Dark)
    .titlebar(rune::Titlebar::new(view::TITLE_HEIGHT))
    .tab_visits_controls(true)
    .run();
}
