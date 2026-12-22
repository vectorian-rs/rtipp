use crate::{Row, State};
use rune::tok::Family;
use rune::{
    Color, Cx, El, GrowthSpec, Key, KeyEvent, ScrollSpec, TextStyle, Tx, col, row, text, text_input,
};
use std::{cmp::Ordering, time::UNIX_EPOCH};

const HEIGHT: f32 = 34.0;
pub const DEFAULT_SIZE: u8 = 15;

const WINDOW: u32 = 0x171822;
const SURFACE: u32 = 0x1e202c;
const ALTERNATE: u32 = 0x222431;
const ELEVATED: u32 = 0x292c3b;
const HEADER: u32 = 0x252836;
const BORDER: u32 = 0x383c50;
const OUTLINE: u32 = 0x79849e;
const TEXT: u32 = 0xe2e6f3;
const SECONDARY: u32 = 0xb8bfd6;
const MUTED: u32 = 0xacb6cf;
const ACCENT: u32 = 0x89b4fa;
const SELECTED: u32 = 0x303f5c;
const HOVER: u32 = 0x292f42;
const RAM: u32 = 0xb4befe;
const RUNNING: u32 = 0xa6e3a1;
const WARNING: u32 = 0xf9e2af;
const HIGH: u32 = 0xfab387;
const CRITICAL: u32 = 0xf38ba8;
const TABLE: &str = "processes";
const SEARCH: &str = "search";

#[derive(Clone, Copy, PartialEq)]
pub enum Column {
    Name,
    Pid,
    Status,
    Cpu,
    Memory,
    Runtime,
}
use Column::*;

// Minimum widths and shares of the remaining space, in zoomed view points.
const COLUMNS: [(Column, &str, f32, f32); 6] = [
    (Name, "Process", 74.0, 32.0),
    (Pid, "PID", 46.0, 10.0),
    (Status, "Status", 82.0, 14.0),
    (Cpu, "CPU %", 65.0, 12.0),
    (Memory, "Memory", 88.0, 16.0),
    (Runtime, "Runtime", 104.0, 16.0),
];

fn compare<T: PartialOrd>(a: Option<T>, b: Option<T>, desc: bool) -> Ordering {
    match (&a, &b) {
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        _ => if desc {
            b.partial_cmp(&a)
        } else {
            a.partial_cmp(&b)
        }
        .unwrap_or(Ordering::Equal),
    }
}

impl State {
    fn at(&self, index: usize) -> &Row {
        &self.capture.as_ref().unwrap().rows[self.order[index]]
    }

    pub fn reorder(&mut self) {
        let query = self.query.text.trim().to_lowercase();
        let pid = query.parse::<u32>().ok();
        let Some(capture) = &self.capture else { return };
        let rows = &capture.rows;
        self.order.clear();
        self.order.extend((0..rows.len()).filter(|&i| {
            query.is_empty()
                || Some(rows[i].pid) == pid
                || rows[i].name.to_lowercase().contains(&query)
        }));
        let desc = self.descending;
        self.order.sort_unstable_by(|&i, &j| {
            let (a, b) = (&rows[i], &rows[j]);
            match self.column {
                Name => compare(Some(&a.name), Some(&b.name), desc),
                Pid => compare(Some(a.pid), Some(b.pid), desc),
                Status => compare(Some(&a.status), Some(&b.status), desc),
                Cpu => compare(a.cpu, b.cpu, desc),
                Memory => compare(a.rss, b.rss, desc),
                Runtime => compare(a.runtime, b.runtime, desc),
            }
            .then(a.pid.cmp(&b.pid))
        });
        if self.selected.is_some() && self.selection_index().is_none() {
            self.selected = None;
        }
    }

    fn selection_index(&self) -> Option<usize> {
        let id = self.selected?;
        self.order.iter().position(|&i| {
            let r = &self.capture.as_ref().unwrap().rows[i];
            (r.pid, r.start) == id
        })
    }

    fn sort(&mut self, column: Column) {
        self.descending = if self.column == column {
            !self.descending
        } else {
            !matches!(column, Name | Status)
        };
        self.column = column;
        self.reorder();
    }
}

fn filter(s: &mut State, tx: &mut Tx) {
    s.reorder();
    tx.scroll_to_instant(TABLE, 0.0, 0.0);
}

pub fn shortcut(s: &mut State, event: &KeyEvent, tx: &mut Tx) -> bool {
    let old_size = s.font_size;
    match event.key {
        Key::Command('+' | '=') => s.font_size = (s.font_size + 1).min(20),
        Key::Command('-') => s.font_size = (s.font_size - 1).max(12),
        Key::Command('0') => s.font_size = DEFAULT_SIZE,
        Key::Command('f') => tx.focus(SEARCH, true),
        Key::Escape => {
            s.query.replace_text("");
            filter(s, tx);
            tx.focus(TABLE, true);
        }
        Key::Command('q') => tx.quit(),
        Key::Up | Key::Down if tx.focused().is_none() => {
            tx.focus(TABLE, true);
            return navigate(s, event, tx);
        }
        _ => return false,
    }
    if s.font_size != old_size
        && let Some((pid, _)) = s.selected
    {
        tx.scroll_into_view(format!("pid-{pid}"));
    }
    true
}

fn navigate(s: &mut State, event: &KeyEvent, tx: &mut Tx) -> bool {
    if s.order.is_empty() {
        return false;
    }
    let last = s.order.len() - 1;
    let i = match event.key {
        Key::Up => s.selection_index().map_or(last, |i| i.saturating_sub(1)),
        Key::Down => s.selection_index().map_or(0, |i| (i + 1).min(last)),
        _ => return false,
    };
    let r = s.at(i);
    tx.scroll_into_view(format!("pid-{}", r.pid));
    s.selected = Some((r.pid, r.start));
    true
}

fn duration(seconds: u64) -> String {
    format!(
        "{:02}:{:02}:{:02}",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60
    )
}

fn memory(bytes: u64) -> String {
    if bytes >= 1 << 30 {
        format!("{:.2} GiB", bytes as f64 / (1 << 30) as f64)
    } else if bytes >= 1 << 20 {
        format!("{:.1} MiB", bytes as f64 / (1 << 20) as f64)
    } else {
        format!("{} KiB", bytes / 1024)
    }
}

fn percent(cpu: Option<f32>) -> String {
    cpu.map_or_else(|| "—".into(), |v| format!("{v:.1}%"))
}
fn system_color(value: f32, low: u32) -> u32 {
    match value {
        ..50.0 => low,
        ..75.0 => WARNING,
        ..90.0 => HIGH,
        _ => CRITICAL,
    }
}

fn cpu_color(cpu: Option<f32>) -> u32 {
    match cpu {
        None | Some(0.0) => MUTED,
        Some(..25.0) => TEXT,
        Some(..50.0) => ACCENT,
        Some(..100.0) => HIGH,
        _ => CRITICAL,
    }
}

fn status_color(status: &str) -> u32 {
    match status {
        "Running" | "Runnable" => RUNNING,
        "Starting" => ACCENT,
        "Stopped" => HIGH,
        "Zombie" => CRITICAL,
        _ => MUTED,
    }
}

fn label(value: impl Into<String>, color: u32) -> El {
    text(value.into())
        .font(TextStyle::new(14.0, 500.0))
        .color(Color::srgb(color))
}

fn summary(s: &State) -> El {
    let c = s.capture.as_ref();
    let cpu = c.and_then(|c| c.cpu);
    let ram = c.filter(|c| c.total > 0);
    let time = c
        .and_then(|c| c.at.duration_since(UNIX_EPOCH).ok())
        .map_or_else(|| "—".into(), |d| duration(d.as_secs() % 86400));
    let stale = s.error.is_some() && c.is_some();
    let updated = if stale {
        "Stale · UTC"
    } else if s.paused {
        "Paused · UTC"
    } else {
        "Updated · UTC"
    };
    let metric = |name: El, value: String, min, growth, bar: Option<(f32, u32)>| {
        let mut block = col().min_w(min).grow(growth).gap(4.0).child(name).child(
            text(value)
                .font(TextStyle::new(24.0, 600.0).features("'tnum' 1"))
                .color(Color::srgb(TEXT)),
        );
        if let Some((v, low)) = bar {
            block = block.child(
                row()
                    .w_frac(0.88)
                    .max_w(240.0)
                    .h(3.0)
                    .radius(1.5)
                    .fill(Color::srgb(BORDER))
                    .child(
                        row()
                            .w_frac((v / 100.0).clamp(0.0, 1.0))
                            .h_full()
                            .radius(1.5)
                            .fill(Color::srgb(system_color(v, low))),
                    ),
            );
        }
        block
    };
    let memory = ram.map_or_else(
        || "—".into(),
        |c| {
            format!(
                "{:.1} / {:.1}",
                c.used as f64 / (1 << 30) as f64,
                c.total as f64 / (1 << 30) as f64
            )
        },
    );
    row()
        .w_full()
        .px(20.0)
        .gap(8.0)
        .h(88.0)
        .py(12.0)
        .child(metric(
            label("System CPU", SECONDARY),
            percent(cpu),
            92.0,
            3.0,
            cpu.map(|v| (v, ACCENT)),
        ))
        .child(metric(
            label("Memory used / total · GiB", SECONDARY),
            memory,
            174.0,
            4.0,
            ram.map(|c| (c.used as f32 * 100.0 / c.total as f32, RAM)),
        ))
        .child(metric(
            label("Processes", SECONDARY),
            c.map_or_else(|| "—".into(), |c| c.rows.len().to_string()),
            82.0,
            3.0,
            None,
        ))
        .child(metric(
            label(updated, if stale { WARNING } else { SECONDARY }),
            time,
            124.0,
            1.0,
            None,
        ))
}

fn line() -> El {
    row().w_full().px(20.0).gap(8.0).center_y()
}

fn cell(column: Column, width: f32, growth: f32) -> El {
    let base = row().min_w(width).grow(growth).h_full().center_y();
    match column {
        Name | Status => base,
        _ => base.justify_end(),
    }
}

fn headers(s: &State) -> El {
    let mut bar = line()
        .h(36.0)
        .fill(Color::srgb(HEADER))
        .border_sides([1.0, 0.0, 1.0, 0.0], Color::srgb(BORDER));
    for (column, title, width, growth) in COLUMNS {
        let (arrow, direction, color) = if s.column != column {
            ("", "", SECONDARY)
        } else if s.descending {
            (" ↓", ", descending", ACCENT)
        } else {
            (" ↑", ", ascending", ACCENT)
        };
        bar = bar.child(
            cell(column, width, growth)
                .key(title)
                .role("button")
                .label(format!("Sort by {title}{direction}"))
                .focusable(true)
                .hover(Color::srgb(HOVER))
                .child(label(format!("{title}{arrow}"), color))
                .on_press(move |s: &mut State, tx: &mut Tx| {
                    s.sort(column);
                    tx.scroll_to_instant(TABLE, 0.0, 0.0);
                }),
        );
    }
    bar
}

fn process(s: &State, i: usize) -> El {
    let r = s.at(i);
    let id = (r.pid, r.start);
    let selected = s.selected == Some(id);
    let bg = if selected {
        SELECTED
    } else if i.is_multiple_of(2) {
        SURFACE
    } else {
        ALTERNATE
    };
    let cpu = percent(r.cpu);
    let rss = r.rss.map_or_else(|| "—".into(), memory);
    let runtime = r.runtime.map_or_else(|| "—".into(), duration);
    let mut item = line()
        .items_baseline()
        .label(format!(
            "{}, PID {}, {}, CPU {cpu}, resident memory {rss}, runtime {runtime}",
            r.name, r.pid, r.status
        ))
        .h(HEIGHT)
        .role("option")
        .a11y_selected(selected)
        .fill(Color::srgb(bg))
        .on_press(move |s: &mut State, tx: &mut Tx| {
            s.selected = Some(id);
            tx.focus(TABLE, false);
        });
    item = if selected {
        item.border_sides([0.0, 0.0, 0.0, 3.0], Color::srgb(ACCENT))
    } else {
        item.hover(Color::srgb(HOVER))
    };
    let values = [
        r.name.clone(),
        r.pid.to_string(),
        r.status.clone(),
        cpu,
        rss,
        runtime,
    ];
    for ((column, _, width, growth), value) in COLUMNS.into_iter().zip(values) {
        let mut slot = cell(column, width, growth).h(HEIGHT - 2.0);
        let mut content = match column {
            Name => text(value)
                .font(TextStyle::new(15.0, 450.0))
                .color(Color::srgb(TEXT)),
            Status => {
                slot = slot.gap(4.0).child(label("•", status_color(&r.status)));
                label(value, SECONDARY)
            }
            _ => {
                let color = match column {
                    Cpu => cpu_color(r.cpu),
                    Pid => MUTED,
                    _ if value == "—" => MUTED,
                    _ => TEXT,
                };
                text(value)
                    .font(TextStyle::new(14.0, 400.0).family(Family::SystemMono))
                    .color(Color::srgb(color))
            }
        };
        if matches!(column, Name | Status) {
            content = content.grow(1.0).shrink().truncate();
        }
        item = item.child(slot.child(content));
    }
    item
}

pub fn window(s: &State, cx: &mut Cx<State>) -> El {
    cx.zoom(f32::from(s.font_size) / f32::from(DEFAULT_SIZE));
    cx.focus_ring(2.0, -2.0, Color::srgb(ACCENT));
    cx.press_on_return();
    cx.web_focus();
    let action = if s.paused { "Resume" } else { "Pause" };
    let pause = row()
        .key("pause")
        .role("button")
        .label(action)
        .focusable(true)
        .center()
        .w(96.0)
        .h(36.0)
        .radius(8.0)
        .fill(Color::srgb(ELEVATED))
        .border(1.0, Color::srgb(OUTLINE))
        .hover(Color::srgb(HOVER))
        .child(label(action, ACCENT))
        .on_press(State::toggle);
    let search = text_input(&s.query, TextStyle::new(15.0, 400.0))
        .key(SEARCH)
        .label("Search by process name or exact PID")
        .placeholder("Search by name or PID", Color::srgb(MUTED))
        .single_line()
        .grow(1.0)
        .shrink()
        .h(36.0)
        .px(12.0)
        .color(Color::srgb(TEXT))
        .selection_color(Color::srgb(SELECTED))
        .caret_color(Color::srgb(ACCENT))
        .no_focus_ring()
        .on_edit(|s: &mut State| &mut s.query)
        .on_input_change(filter)
        .on_input_key(shortcut);
    let hint = if s.query.text.trim().is_empty() {
        "⌘F".into()
    } else {
        format!("{} found", s.order.len())
    };
    let search = row()
        .grow(1.0)
        .min_w(0.0)
        .h(36.0)
        .center_y()
        .radius(8.0)
        .fill(Color::srgb(SURFACE))
        .border(1.0, Color::srgb(OUTLINE))
        .focus_within_ring(2.0, -1.0, Color::srgb(ACCENT))
        .child(search)
        .child(label(hint, MUTED).px(12.0));
    let rows = if s.order.is_empty() {
        col().w_full().h(90.0).center().child(label(
            if s.capture.is_none() {
                s.error
                    .as_deref()
                    .unwrap_or(if s.paused { "Paused" } else { "Loading…" })
            } else if s.query.text.trim().is_empty() {
                "No processes"
            } else {
                "No matches"
            },
            MUTED,
        ))
    } else {
        col()
            .key("rows")
            .w_full()
            .growth(GrowthSpec::default())
            .virtual_rows(
                s.order.len(),
                HEIGHT,
                |s: &State, i| format!("pid-{}", s.at(i).pid).into(),
                process,
            )
    };
    let table = col()
        .key(TABLE)
        .role("listbox")
        .label("Processes. 100% CPU equals one logical core. Memory is resident memory.")
        .focusable(true)
        .on_key(navigate)
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .child(rows);
    col()
        .w_full()
        .h_full()
        .fill(Color::srgb(WINDOW))
        .child(summary(s))
        .child(
            row()
                .w_full()
                .px(20.0)
                .h(52.0)
                .gap(12.0)
                .child(search)
                .child(pause),
        )
        .child(headers(s))
        .child(table)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Capture;

    #[test]
    fn font_shortcuts_bound_and_reset_without_changing_selection() {
        let mut s = state();
        let id = (322, Some(123));
        s.selected = Some(id);
        for (key, count, size) in [('=', 1, 16), ('+', 6, 20), ('-', 10, 12), ('0', 1, 15)] {
            let event = KeyEvent {
                key: Key::Command(key),
                mods: Default::default(),
            };
            for _ in 0..count {
                assert!(shortcut(&mut s, &event, &mut Tx::default()));
            }
            assert_eq!(s.font_size, size);
            assert_eq!(s.selected, Some(id));
        }
    }

    #[test]
    fn midnight_contrast() {
        let light = |color| Color::srgb(color).luminance() + 0.05;
        for bg in [
            WINDOW, SURFACE, ALTERNATE, HEADER, ELEVATED, HOVER, SELECTED,
        ] {
            for fg in [
                TEXT, SECONDARY, MUTED, ACCENT, HIGH, CRITICAL, WARNING, RUNNING,
            ] {
                assert!(light(fg) / light(bg) >= 4.5, "{fg:x} on {bg:x}");
            }
        }
        for fg in [ACCENT, RAM, WARNING, HIGH, CRITICAL] {
            assert!(light(fg) / light(BORDER) >= 3.0);
        }
        assert!(light(OUTLINE) / light(HOVER) >= 3.0);
    }

    #[test]
    fn cpu_emphasis_keeps_zero_and_multicore_values() {
        assert_eq!(percent(None), "—");
        assert_eq!(percent(Some(0.0)), "0.0%");
        assert_eq!(percent(Some(325.2)), "325.2%");
        assert_eq!(
            [0., 0.1, 25., 50., 100.].map(|v| cpu_color(Some(v))),
            [MUTED, TEXT, ACCENT, HIGH, CRITICAL]
        );
        assert_eq!(
            [0., 50., 75., 90.].map(|v| system_color(v, ACCENT)),
            [ACCENT, WARNING, HIGH, CRITICAL]
        );
    }

    fn capture(tick: u64) -> Capture {
        let rows = [
            ("Studio", None),
            ("Orbit", Some(0.)),
            ("Café", Some(130.)),
            ("Notes", Some(130.)),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, (name, cpu))| Row {
            pid: 320 + i as u32,
            name: name.into(),
            start: (i != 1).then_some(123),
            cpu,
            rss: Some(100 - i as u64),
            runtime: None,
            status: "Running".into(),
        })
        .collect();
        Capture {
            at: UNIX_EPOCH + std::time::Duration::from_secs(tick),
            rows,
            cpu: None,
            used: 0,
            total: 0,
        }
    }

    fn state() -> State {
        let mut s = State::new();
        s.apply((0, Ok(capture(0))));
        s
    }

    #[test]
    fn reject_late_result_and_recover_from_failure() {
        let mut s = state();
        s.toggle();
        s.toggle();
        assert!(!s.apply((0, Ok(capture(1)))));
        assert!(s.apply((2, Err("failed".into()))));
        assert!(s.error.is_some());
        assert_eq!(s.capture.as_ref().unwrap().at, UNIX_EPOCH);
        assert!(s.apply((2, Ok(capture(2)))));
        assert!(s.error.is_none());
    }

    #[test]
    fn raw_sort_missing_last_and_stable_ties() {
        let mut s = state();
        assert_eq!(s.order, [2, 3, 1, 0]);
        s.sort(Cpu);
        assert_eq!(s.order, [1, 2, 3, 0]);
        assert_eq!(duration(90000), "25:00:00");
    }

    #[test]
    fn search_literal_name_or_exact_pid() {
        let mut s = state();
        for (query, expected) in [
            ("  cAFÉ ", Some(2)),
            ("321", Some(1)),
            ("32", None),
            (".*", None),
        ] {
            s.query.replace_text(query);
            s.reorder();
            assert_eq!(s.order, expected.as_slice());
        }
    }

    #[test]
    fn follow_identity_not_position_or_reused_pid() {
        let mut s = state();
        let r = s.at(0);
        let id = (r.pid, r.start);
        s.selected = Some(id);
        s.sort(Memory);
        s.paused = true;
        s.apply((0, Ok(capture(1))));
        assert_eq!(s.capture.as_ref().unwrap().at, UNIX_EPOCH);
        s.paused = false;
        for tick in 1..=3 {
            let mut next = capture(tick);
            next.rows.reverse();
            s.apply((0, Ok(next)));
            assert_eq!(s.selected, Some(id));
            assert_eq!(s.at(s.selection_index().unwrap()).pid, id.0);
        }
        let mut reused = capture(4);
        reused.rows[2].start = Some(42);
        s.apply((0, Ok(reused)));
        assert_eq!(s.selected, None);
        s.selected = Some((321, None));
        s.apply((0, Ok(capture(5))));
        assert_eq!(s.selected, None);
    }
}
