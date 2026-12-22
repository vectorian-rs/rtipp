use crate::{Row, State};
use rune::{
    Color, Cx, El, GrowthSpec, Key, KeyEvent, ScrollSpec, TextStyle, Tx, col, row, text, text_input,
};
use std::{cmp::Ordering, time::UNIX_EPOCH};

const HEIGHT: f32 = 29.0;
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

const COLUMNS: [(Column, &str, f32); 6] = [
    (Name, "Process", 0.0),
    (Pid, "PID", 70.0),
    (Status, "Status", 99.0),
    (Cpu, "CPU %", 85.0),
    (Memory, "Memory", 110.0),
    (Runtime, "Runtime", 112.0),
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
    match event.key {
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
    s.selected = Some((r.pid, r.start));
    tx.read_scroll_offset(TABLE, move |_: &mut State, pos, tx| {
        if let Some(pos) = pos {
            let top = i as f32 * HEIGHT;
            let y = pos.offset[1].min(top).max(top + HEIGHT - pos.viewport[1]);
            if y != pos.offset[1] {
                tx.scroll_to_instant(TABLE, 0.0, y);
            }
        }
    });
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
fn ink() -> Color {
    Color::srgb(0xe4eaf3)
}
fn muted() -> Color {
    Color::srgb(0xa6b6cd)
}
fn accent() -> Color {
    Color::srgb(0x62dfcc)
}
fn label(value: impl Into<String>, color: Color) -> El {
    text(value.into())
        .font(TextStyle::new(13.0, 500.0))
        .color(color)
}

fn summary(s: &State) -> El {
    let c = s.capture.as_ref();
    let time = c
        .and_then(|c| c.at.duration_since(UNIX_EPOCH).ok())
        .map_or_else(|| "—".into(), |d| duration(d.as_secs() % 86400));
    let action = if s.paused { "Resume" } else { "Pause" };
    let metric = |name: &str, value: String| {
        col()
            .gap(4.0)
            .child(label(name, muted()))
            .child(text(value).font(TextStyle::new(18.0, 600.0)).color(ink()))
    };
    row()
        .w_full()
        .center_y()
        .justify_between()
        .px(20.0)
        .h(78.0)
        .child(metric("System CPU", percent(c.and_then(|c| c.cpu))))
        .child(metric(
            "Memory used / total",
            c.map_or_else(
                || "—".into(),
                |c| format!("{} / {}", memory(c.used), memory(c.total)),
            ),
        ))
        .child(metric(
            if s.error.is_some() && c.is_some() {
                "Stale · UTC"
            } else if s.paused {
                "Paused · UTC"
            } else {
                "Updated · UTC"
            },
            time,
        ))
        .child(
            row()
                .key("pause")
                .role("button")
                .label(action)
                .focusable(true)
                .center()
                .w(92.0)
                .h(33.0)
                .radius(7.0)
                .fill(accent())
                .hover(Color::srgb(0x99f4e3))
                .child(label(action, Color::srgb(0x062b2e)))
                .on_press(State::toggle),
        )
}

fn line() -> El {
    row().w_full().px(16.0).gap(10.0).center_y()
}
fn cell(column: Column, width: f32) -> El {
    let base = row().h_full().center_y();
    match column {
        Name => base.grow(1.0).min_w(0.0),
        Status => base.w(width),
        _ => base.w(width).justify_end(),
    }
}

fn headers(s: &State) -> El {
    let mut bar = line().h(34.0).fill(Color::srgb(0x202c3e));
    for (column, title, width) in COLUMNS {
        let active = s.column == column;
        let arrow = if !active {
            ""
        } else if s.descending {
            " ↓"
        } else {
            " ↑"
        };
        let direction = if !active {
            ""
        } else if s.descending {
            ", descending"
        } else {
            ", ascending"
        };
        bar = bar.child(
            cell(column, width)
                .key(title)
                .role("button")
                .label(format!("Sort by {title}{direction}"))
                .focusable(true)
                .hover(Color::srgb(0x32415a))
                .child(label(
                    format!("{title}{arrow}"),
                    if active { accent() } else { ink() },
                ))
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
        0x164956
    } else if i.is_multiple_of(2) {
        0x111a28
    } else {
        0x141f30
    };
    let cpu = percent(r.cpu);
    let rss = r.rss.map_or_else(|| "—".into(), memory);
    let runtime = r.runtime.map_or_else(|| "—".into(), duration);
    let mut item = line()
        .label(format!(
            "{}, PID {}, {}, CPU {cpu}, resident memory {rss}, runtime {runtime}",
            r.name, r.pid, r.status
        ))
        .h(HEIGHT)
        .role("option")
        .a11y_selected(selected)
        .fill(Color::srgb(bg))
        .hover(Color::srgb(if selected { 0x195767 } else { 0x233349 }))
        .on_press(move |s: &mut State, tx: &mut Tx| {
            s.selected = Some(id);
            tx.focus(TABLE, false);
        });
    let name = if selected {
        format!("✓  {}", r.name)
    } else {
        r.name.clone()
    };
    let values = [name, r.pid.to_string(), r.status.clone(), cpu, rss, runtime];
    for ((column, _, width), value) in COLUMNS.into_iter().zip(values) {
        let color = match column {
            Cpu if r.cpu.is_some_and(|v| v >= 50.0) => accent(),
            Pid | Status => muted(),
            _ => ink(),
        };
        let mut content = label(value, color);
        if matches!(column, Name | Status) {
            content = content.grow(1.0).shrink().truncate();
        }
        item = item.child(cell(column, width).child(content));
    }
    item
}

pub fn window(s: &State, cx: &mut Cx<State>) -> El {
    cx.focus_ring(2.0, -2.0, accent());
    cx.press_on_return();
    cx.web_focus();
    let search = text_input(&s.query, TextStyle::new(14.0, 400.0))
        .key(SEARCH)
        .label("Search by process name or exact PID")
        .placeholder("Search name or PID    ⌘F", muted())
        .single_line()
        .grow(1.0)
        .shrink()
        .h(34.0)
        .px(12.0)
        .color(ink())
        .radius(7.0)
        .fill(Color::srgb(0x111a28))
        .border(1.0, Color::srgb(0x42526a))
        .focus_border(accent())
        .on_edit(|s: &mut State| &mut s.query)
        .on_input_change(filter)
        .on_input_key(shortcut);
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
            muted(),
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
        .fill(Color::srgb(0x182335))
        .child(summary(s))
        .child(
            row()
                .w_full()
                .px(16.0)
                .center_y()
                .h(52.0)
                .gap(16.0)
                .child(search)
                .child(label(
                    match s.order.len() {
                        1 => "1 process".into(),
                        n => format!("{n} processes"),
                    },
                    muted(),
                )),
        )
        .child(headers(s))
        .child(table)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Capture;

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
