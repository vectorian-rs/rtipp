mod controls;
mod overview;
mod table;
mod theme;
mod tree;

pub(crate) use tree::Tree;

#[cfg(test)]
use theme::MIDNIGHT;
use theme::Palette;
pub(crate) use theme::Theme;

use crate::{Row, State};
use rune::{Color, ColorScheme, Cx, El, Key, KeyEvent, TextStyle, Tx, col, row, text};
use std::{cmp::Ordering, time::UNIX_EPOCH};

pub const TITLE_HEIGHT: f32 = 48.0;
pub const DEFAULT_SIZE: u8 = 15;

const TABLE: &str = "processes";
const SEARCH: &str = "search";

#[derive(Clone, Copy, PartialEq)]
pub enum Column {
    Name,
    Pid,
    Parent,
    Path,
    Status,
    Cpu,
    CpuTime,
    Threads,
    ReadRate,
    WriteRate,
    BytesRead,
    BytesWritten,
    Memory,
    MemoryPercent,
    Runtime,
}
use Column::*;

impl Column {
    fn is_text(self) -> bool {
        matches!(self, Name | Status | Path)
    }
}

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

fn matches_search(row: &Row, query: &str, pid: Option<u32>) -> bool {
    if query.is_empty() || pid == Some(row.pid) {
        return true;
    }
    if row.name.is_ascii() {
        return row
            .name
            .as_bytes()
            .windows(query.len())
            .any(|part| part.eq_ignore_ascii_case(query.as_bytes()));
    }
    row.name.to_lowercase().contains(query)
}

impl State {
    fn columns(&self) -> impl Iterator<Item = (Column, &'static str, f32, f32)> {
        let metrics: &[Column] = match self.metric {
            "GPU" => &[Cpu, Memory, Runtime],
            "Memory" => &[Memory, MemoryPercent, Cpu, Runtime],
            "Storage" => &[ReadRate, WriteRate, BytesRead, BytesWritten],
            _ => &[Cpu, CpuTime, Threads, Memory, Runtime],
        };
        let columns = [Name, Pid, Parent, Status]
            .into_iter()
            .chain(metrics.iter().copied())
            .chain([Path]);
        // Minimum widths and shares of the remaining space, in zoomed view points.
        columns.filter_map(|column| {
            let (title, width, growth) = match column {
                Parent if !self.show_parent => return None,
                Path if !self.show_path => return None,
                Name if !self.tree.visible.is_empty() => ("Process", 184.0, 50.0),
                Name => ("Process", 74.0, 50.0),
                Pid => ("PID", 46.0, 10.0),
                Parent => ("PPID", 58.0, 6.0),
                Status => ("Status", 82.0, 14.0),
                Cpu => ("CPU %", 65.0, 12.0),
                CpuTime => ("CPU Time", 140.0, 16.0),
                Threads => ("Threads", 80.0, 10.0),
                ReadRate => ("Read/s", 108.0, 14.0),
                WriteRate => ("Write/s", 108.0, 14.0),
                BytesRead => ("Bytes Read", 104.0, 14.0),
                BytesWritten => ("Bytes Written", 118.0, 14.0),
                Memory => ("Memory", 88.0, 16.0),
                MemoryPercent => ("Memory %", 96.0, 12.0),
                Runtime => ("Runtime", 104.0, 16.0),
                Path => ("Full path", 196.0, 100.0),
            };
            Some((column, title, width, growth))
        })
    }

    fn default_sort(&mut self) {
        self.column = match self.metric {
            "Memory" => Memory,
            "Storage" => ReadRate,
            _ => Cpu,
        };
        self.descending = true;
        self.reorder();
    }

    fn select_metric(&mut self, name: &'static str, tx: &mut Tx) {
        if self.metric == name {
            return;
        }
        tx.instant();
        self.metric = name;
        self.default_sort();
        tx.scroll_to_instant(TABLE, 0.0, 0.0);
        tx.scroll_to_instant("columns", 0.0, 0.0);
    }

    fn path(&self, r: &Row) -> Option<&str> {
        self.paths.get(&(r.pid, r.start?)).map(String::as_str)
    }

    fn toggle_column(&mut self, column: Column) {
        match column {
            Parent => self.show_parent = !self.show_parent,
            Path => {
                self.show_path = !self.show_path;
                self.inspect();
            }
            _ => return,
        }
        if self.column == column {
            self.default_sort();
        }
    }

    fn at(&self, index: usize) -> &Row {
        &self.capture.as_ref().unwrap().rows[self.order[index]]
    }

    pub fn reorder(&mut self) {
        let query = self.query.text.trim().to_lowercase();
        let pid = query.parse::<u32>().ok();
        let Some(capture) = &self.capture else { return };
        let rows = &capture.rows;
        self.order.clear();
        let mut pinned = 0;
        for (i, row) in rows.iter().enumerate() {
            if !matches_search(row, &query, pid) {
                continue;
            }
            let end = self.order.len();
            self.order.push(i);
            if !self.pins.is_empty()
                && row
                    .start
                    .is_some_and(|start| self.pins.contains(&(row.pid, start)))
            {
                self.order.swap(pinned, end);
                pinned += 1;
            }
        }
        let desc = self.descending;
        let paths = &self.paths;
        let path = |r: &Row| paths.get(&(r.pid, r.start?));
        let by_column = |&i: &usize, &j: &usize| {
            let (a, b) = (&rows[i], &rows[j]);
            match self.column {
                Name => compare(Some(&a.name), Some(&b.name), desc),
                Pid => compare(Some(a.pid), Some(b.pid), desc),
                Parent => compare(Some(a.parent), Some(b.parent), desc),
                Path => compare(path(a), path(b), desc),
                Status => compare(Some(a.status), Some(b.status), desc),
                Cpu => compare(a.cpu, b.cpu, desc),
                CpuTime => compare(a.cpu_time, b.cpu_time, desc),
                Threads => compare(a.threads, b.threads, desc),
                ReadRate => compare(a.disk_rates.map(|d| d.0), b.disk_rates.map(|d| d.0), desc),
                WriteRate => compare(a.disk_rates.map(|d| d.1), b.disk_rates.map(|d| d.1), desc),
                BytesRead => compare(a.disk.map(|d| d.0), b.disk.map(|d| d.0), desc),
                BytesWritten => compare(a.disk.map(|d| d.1), b.disk.map(|d| d.1), desc),
                MemoryPercent if capture.total == 0 => Ordering::Equal,
                // The denominator is shared; compare bytes before rounding.
                Memory | MemoryPercent => compare(a.rss, b.rss, desc),
                Runtime => compare(a.runtime, b.runtime, desc),
            }
            .then(a.pid.cmp(&b.pid))
        };
        let (pinned, others) = self.order.split_at_mut(pinned);
        pinned.sort_unstable_by(by_column);
        others.sort_unstable_by(by_column);
        self.tree.visible.clear();
        if self.tree.enabled && self.metric == "CPU" && query.is_empty() {
            self.tree
                .flatten(rows, &mut self.order, &self.pins, self.selected);
        }
        if self.selected.is_some() && self.selection_index().is_none() {
            self.select(None);
        }
    }

    fn toggle_pin(&mut self, id: crate::Identity) {
        if !self.pins.remove(&id) {
            self.pins.insert(id);
        }
        self.reorder();
    }

    fn selection_index(&self) -> Option<usize> {
        self.index_of(self.selected?)
    }

    fn index_of(&self, id: (u32, Option<u64>)) -> Option<usize> {
        self.order.iter().position(|&i| {
            let r = &self.capture.as_ref().unwrap().rows[i];
            (r.pid, r.start) == id
        })
    }

    fn sort(&mut self, column: Column) {
        self.descending = if self.column == column {
            !self.descending
        } else {
            !column.is_text()
        };
        self.column = column;
        self.reorder();
    }
}

fn filter(s: &mut State, tx: &mut Tx) {
    s.reorder();
    if let Some((pid, _)) = s.selected
        && !s.tree.visible.is_empty()
    {
        tx.scroll_into_view(format!("pid-{pid}"));
    } else {
        tx.scroll_to_instant(TABLE, 0.0, 0.0);
    }
}

pub fn shortcut(s: &mut State, event: &KeyEvent, tx: &mut Tx) -> bool {
    let old_size = s.font_size;
    match event.key {
        Key::Command('+' | '=') => s.font_size = (s.font_size + 1).min(20),
        Key::Command('-') => s.font_size = (s.font_size - 1).max(12),
        Key::Command('0') => s.font_size = DEFAULT_SIZE,
        Key::Command('t') => s.cycle_theme(tx),
        Key::Command('f') => tx.focus(SEARCH, true),
        Key::Escape if s.query.text.is_empty() && tx.focused() != Some(SEARCH) => s.select(None),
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
        Key::Left | Key::Right if !s.tree.visible.is_empty() => {
            let Some(i) = s.selection_index() else {
                return false;
            };
            let node = &s.tree.visible[i];
            match (&event.key, node.expanded) {
                (Key::Left, Some(true)) | (Key::Right, Some(false)) => {
                    tx.instant();
                    s.toggle_branch(i);
                    i
                }
                (Key::Right, Some(true)) => i + 1,
                (Key::Left, _) => node.parent.unwrap_or(i),
                _ => i,
            }
        }
        _ => return false,
    };
    let r = s.at(i);
    tx.scroll_into_view(format!("pid-{}", r.pid));
    s.select(Some((r.pid, r.start)));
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

fn label(value: impl Into<String>, color: u32) -> El {
    text(value.into())
        .font(TextStyle::new(14.0, 500.0))
        .color(Color::srgb(color))
}

pub(super) const METRICS: [&str; 3] = ["CPU", "Memory", "Storage"];

fn metric_button(el: El, name: &'static str, active: bool, source: &str) -> El {
    el.key(format!("{source}-{name}"))
        .role("button")
        .label(format!("{name} {source}"))
        .a11y_selected(active)
        .focusable(true)
        .on_press(move |s: &mut State, tx: &mut Tx| s.select_metric(name, tx))
}

fn small(value: impl Into<String>, color: u32) -> El {
    text(value.into())
        .font(TextStyle::new(13.0, 450.0).features("'tnum' 1"))
        .color(Color::srgb(color))
}

pub fn window(state: &State, cx: &mut Cx<State>) -> El {
    let p = state.theme.palette(cx.system_dark());
    let zoom = f32::from(state.font_size) / f32::from(DEFAULT_SIZE);
    cx.zoom(zoom);
    cx.titlebar_height(TITLE_HEIGHT * zoom);
    let (width, height) = cx.window_size();
    let inset = cx.titlebar_inset().max(80.0 / zoom);
    cx.focus_ring(2.0, -2.0, Color::srgb(p.accent));
    cx.press_on_return();
    cx.web_focus();
    let mut root = col()
        .w_full()
        .h_full()
        .fill(Color::srgb(p.window))
        .child(controls::titlebar(p, state, inset, width));
    let min_height = if state.selected.is_some() {
        390.0
    } else if state.metric == "GPU" {
        270.0
    } else {
        340.0
    };
    if let Some(capture) = &state.capture
        && height >= min_height
    {
        let version = (
            capture.at,
            state.history.iter().next().map(|p| p.sampled),
            state.history.iter().next_back().map(|p| p.sampled),
            state.history.iter().len(),
            state.metric,
            state.core_meters,
            p.surface,
            width.to_bits(),
            height.to_bits(),
        );
        root = root.child(rune::memo("overview", version, || {
            overview::summary(p, capture, width, height, state)
        }));
    }
    root = root
        .child(controls::toolbar(p, state, width))
        .child(table::process_list(p, state, width));
    if let Some(i) = state.selection_index() {
        root = root.child(table::details(p, state, state.at(i), width, height));
    }
    root
}

#[cfg(test)]
mod tests;
