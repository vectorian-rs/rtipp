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
use rune::{Color, ColorScheme, Cx, El, Key, KeyEvent, TextStyle, Tx, col, row, text, text_input};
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
    fn columns(&self) -> impl Iterator<Item = (Column, &'static str, f32, f32)> {
        let metrics: &[Column] = match self.metric {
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
        self.order.extend((0..rows.len()).filter(|&i| {
            query.is_empty()
                || Some(rows[i].pid) == pid
                || rows[i].name.to_lowercase().contains(&query)
        }));
        let desc = self.descending;
        let paths = &self.paths;
        let path = |r: &Row| paths.get(&(r.pid, r.start?));
        self.order.sort_unstable_by(|&i, &j| {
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
        });
        if !self.pins.is_empty() {
            self.order.sort_by_key(|&i| {
                !rows[i]
                    .start
                    .is_some_and(|start| self.pins.contains(&(rows[i].pid, start)))
            });
        }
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
            !matches!(column, Name | Status | Path)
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

fn titlebar(p: &Palette, s: &State, inset: f32, width: f32) -> El {
    let (status, color) = if s.error.is_some() {
        (
            if s.capture.is_some() {
                "Stale"
            } else {
                "Unavailable"
            },
            p.warning,
        )
    } else if s.paused {
        ("Paused", p.muted)
    } else if s.capture.is_none() {
        ("Loading…", p.muted)
    } else {
        ("Live", p.ok)
    };
    let action = if s.paused { "Resume" } else { "Pause" };
    let available = width - inset;
    let mut views = row().center_y().grow(1.0);
    if available >= 725.0 {
        for name in METRICS {
            let active = s.metric == name;
            let tab = row()
                .center()
                .h(26.0)
                .px(8.0)
                .radius(6.0)
                .fill(Color::srgb(if active { p.selected } else { p.surface }))
                .child(small(name, if active { p.text } else { p.muted }));
            views = views.child(metric_button(tab, name, active, "selector"));
        }
    } else {
        views = views.child(
            row()
                .key("cycle-metric")
                .role("button")
                .label(format!("{} selected. Cycle metric", s.metric))
                .focusable(true)
                .center()
                .h(26.0)
                .px(8.0)
                .radius(6.0)
                .fill(Color::srgb(p.selected))
                .child(small(format!("{} ↻", s.metric), p.text))
                .on_press(|s: &mut State, tx: &mut Tx| {
                    let i = METRICS.iter().position(|&m| m == s.metric).unwrap();
                    s.select_metric(METRICS[(i + 1) % METRICS.len()], tx);
                }),
        );
    }
    let mut bar = row()
        .key("titlebar")
        .w_full()
        .h(TITLE_HEIGHT)
        .center_y()
        .window_drag()
        .pl(inset + 12.0)
        .pr(12.0)
        .gap(7.0)
        .fill(Color::srgb(p.surface))
        .border_sides([0.0, 0.0, 1.0, 0.0], Color::srgb(p.border));
    if available >= 540.0 {
        bar = bar.child(
            text("rtipp")
                .font(TextStyle::new(16.0, 650.0))
                .color(Color::srgb(p.text)),
        );
    }
    bar.child(views)
        .child(row().w(7.0).h(7.0).radius(3.5).fill(Color::srgb(color)))
        .child(label(status, p.secondary))
        .child(
            row()
                .key("interval")
                .role("button")
                .focusable(true)
                .label(format!(
                    "Refresh every {} seconds. Cycle interval",
                    s.interval_secs
                ))
                .center()
                .w(60.0)
                .h(30.0)
                .radius(7.0)
                .fill(Color::srgb(p.elevated))
                .hover(Color::srgb(p.hover))
                .child(small(format!("{}s ↻", s.interval_secs), p.accent))
                .on_press(State::cycle_interval),
        )
        .child(theme::switcher(p, s.theme, available < 930.0))
        .child(
            row()
                .key("pause")
                .role("button")
                .label(action)
                .focusable(true)
                .center()
                .w(74.0)
                .h(30.0)
                .radius(7.0)
                .fill(Color::srgb(p.elevated))
                .hover(Color::srgb(p.hover))
                .child(label(action, p.accent))
                .on_press(State::toggle),
        )
}

fn small(value: impl Into<String>, color: u32) -> El {
    text(value.into())
        .font(TextStyle::new(13.0, 450.0).features("'tnum' 1"))
        .color(Color::srgb(color))
}

fn toggle(p: &Palette, title: &'static str, label: &str, enabled: bool) -> El {
    row()
        .key(format!("show-{title}"))
        .role("button")
        .focusable(true)
        .label(format!("{} {label}", if enabled { "Hide" } else { "Show" }))
        .h(30.0)
        .px(9.0)
        .center()
        .radius(7.0)
        .gap(5.0)
        .fill(Color::srgb(if enabled { p.selected } else { p.elevated }))
        .hover(Color::srgb(p.hover))
        .child(small(
            if enabled { "✓" } else { "+" },
            if enabled { p.selection_edge } else { p.accent },
        ))
        .child(small(title, p.secondary))
}

fn search_field(p: &Palette, state: &State, width: f32) -> El {
    let search = text_input(&state.query, TextStyle::new(15.0, 400.0).lh(22.0))
        .key(SEARCH)
        .label("Search by process name or exact PID")
        .placeholder(
            if width < 650.0 {
                "Search"
            } else {
                "Search by name or PID"
            },
            Color::srgb(p.muted),
        )
        .single_line()
        .grow(1.0)
        .shrink()
        .h(22.0)
        .px(12.0)
        .color(Color::srgb(p.text))
        .selection_color(Color::srgb(p.selected))
        .caret_color(Color::srgb(p.accent))
        .no_focus_ring()
        .on_edit(|state: &mut State| &mut state.query)
        .on_input_change(filter)
        .on_input_key(shortcut);
    let hint = if state.query.text.trim().is_empty() {
        "⌘F".into()
    } else {
        format!("{} found", state.order.len())
    };
    row()
        .w(320.0)
        .shrink()
        .min_w(0.0)
        .h(36.0)
        .center_y()
        .radius(8.0)
        .fill(Color::srgb(p.surface))
        .border(1.0, Color::srgb(p.outline))
        .focus_within_ring(2.0, -1.0, Color::srgb(p.accent))
        .child(search)
        .child(label(hint, p.muted).px(12.0))
}

fn toolbar(p: &Palette, state: &State, width: f32) -> El {
    let mut tools = row()
        .w_full()
        .px(16.0)
        .h(56.0)
        .gap(12.0)
        .center_y()
        .child(search_field(p, state, width));
    if state.metric == "CPU" {
        let mut switch = row()
            .h(30.0)
            .center_y()
            .radius(7.0)
            .fill(Color::srgb(p.elevated));
        for (name, tree) in [("List", false), ("Tree", true)] {
            let active = state.tree.enabled == tree;
            switch = switch.child(
                row()
                    .key(format!("mode-{name}"))
                    .role("button")
                    .label(format!("Process {name}"))
                    .a11y_selected(active)
                    .focusable(!active)
                    .h_full()
                    .w(48.0)
                    .center()
                    .radius(7.0)
                    .fill(Color::srgb(if active { p.selected } else { p.elevated }))
                    .child(small(name, if active { p.text } else { p.muted }))
                    .on_press(move |s: &mut State, tx: &mut Tx| {
                        if s.tree.enabled == tree {
                            return;
                        }
                        tx.instant();
                        s.tree.enabled = tree;
                        s.reorder();
                        if let Some((pid, _)) = s.selected {
                            tx.scroll_into_view(format!("pid-{pid}"));
                        }
                        tx.focus(TABLE, true);
                    }),
            );
        }
        tools = tools.child(switch);
    }
    tools = tools
        .child(
            toggle(p, "Parent PID", "Parent PID column", state.show_parent)
                .on_press(|s: &mut State| s.toggle_column(Parent)),
        )
        .child(
            toggle(p, "Full path", "Full path column", state.show_path)
                .on_press(|s: &mut State| s.toggle_column(Path)),
        )
        .child(row().grow(1.0));
    if let Some(capture) = &state.capture
        && (state.metric != "CPU" || width >= 680.0)
    {
        tools = tools.child(label(
            format!("{} processes", capture.rows.len()),
            p.secondary,
        ));
        if width >= 930.0 && (state.metric != "CPU" || width >= 1010.0) {
            let time = capture
                .at
                .duration_since(UNIX_EPOCH)
                .map_or_else(|_| "—".into(), |d| duration(d.as_secs() % 86400));
            tools = tools.child(small(format!("Updated {time} UTC"), p.muted));
        }
    }
    tools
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
        .child(titlebar(p, state, inset, width));
    let min_height = if state.selected.is_some() {
        390.0
    } else {
        340.0
    };
    if let Some(capture) = &state.capture
        && height >= min_height
    {
        root = root.child(overview::summary(p, capture, width, height, state.metric));
    }
    root = root
        .child(toolbar(p, state, width))
        .child(table::process_list(p, state, width));
    if let Some(i) = state.selection_index() {
        root = root.child(table::details(p, state, state.at(i), width, height));
    }
    root
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Capture;

    #[test]
    fn interval_cycles_without_resuming_or_resetting_the_sampler() {
        let mut s = state();
        let (tx, rx) = std::sync::mpsc::channel();
        s.control = Some(tx);
        assert_eq!(s.interval_secs, 3);
        for (paused, seconds) in [(false, 5), (true, 10), (true, 3)] {
            s.paused = paused;
            s.cycle_interval();
            assert_eq!(s.paused, paused);
            assert_eq!(s.interval_secs, seconds);
            assert!(
                matches!(rx.try_recv(), Ok(crate::Command::Interval(d)) if d.as_secs() == seconds)
            );
            assert!(rx.try_recv().is_err());
            assert_eq!(s.generation, 0);
        }
    }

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
            parent: 1,
            uid: 501,
            name: name.into(),
            start: (i != 1).then_some(123),
            cpu,
            rss: Some(100 - i as u64),
            status: "Running",
            ..Default::default()
        })
        .collect();
        Capture {
            at: UNIX_EPOCH + std::time::Duration::from_secs(tick),
            rows,
            cpu: None,
            used: 0,
            total: 0,
            overview: Default::default(),
        }
    }

    fn state() -> State {
        let mut s = State::new();
        s.apply((0, Ok(capture(0))));
        s
    }

    fn family() -> State {
        let mut c = capture(0);
        c.rows[1].parent = 320;
        c.rows[2].parent = 321;
        c.rows[3].parent = 320;
        let mut s = State::new();
        s.apply((0, Ok(c)));
        s
    }

    #[test]
    fn tree_sorts_siblings_and_detaches_pins() {
        let mut s = family();
        s.tree.enabled = true;
        let rows = &mut s.capture.as_mut().unwrap().rows;
        rows[0].parent = 321;
        rows[1].parent = 1;
        rows[3].parent = 321;
        s.reorder();
        assert_eq!(s.order, [1, 2, 3, 0]);
        s.capture.as_mut().unwrap().rows[3].cpu = Some(0.0);
        s.sort(Cpu);
        assert_eq!(s.order, [1, 3, 2, 0]);
        s.sort(Name);
        assert_eq!(s.order, [1, 2, 3, 0]);
        s.sort(Name);
        assert_eq!(s.order, [1, 0, 3, 2]);
        s.toggle_branch(0);
        s.toggle_pin((322, 123));
        s.toggle_pin((320, 123));
        assert_eq!(s.order, [0, 2, 1]);
        assert!(s.tree.visible.iter().all(|n| n.depth == 0));
        s.toggle_branch(2);
        assert_eq!(s.order, [0, 2, 1, 3]);
    }

    #[test]
    fn tree_refresh_and_search_reveal_the_selected_branch() {
        let mut s = family();
        s.tree.enabled = true;
        s.reorder();
        s.toggle_branch(0);
        let mut next = family().capture.unwrap();
        next.rows.reverse();
        s.apply((0, Ok(next)));
        assert_eq!(s.order, [3]);
        s.query.replace_text("Café");
        s.reorder();
        assert_eq!(s.order, [1]);
        assert!(s.tree.visible.is_empty());
        s.select(Some((322, Some(123))));
        s.query.replace_text("");
        filter(&mut s, &mut Tx::default());
        assert_eq!(s.order, [3, 0, 2, 1]);
        assert_eq!(s.selection_index(), Some(3));
        let mut next = family().capture.unwrap();
        next.rows[2].parent = 323;
        s.apply((0, Ok(next)));
        assert_eq!(s.order, [0, 3, 2, 1]);
        assert_eq!(s.selection_index(), Some(2));
        assert_eq!(s.tree.visible[2].parent, Some(1));
    }

    #[test]
    fn tree_forgets_unknown_and_reused_identities() {
        let mut s = family();
        s.tree.enabled = true;
        s.reorder();
        s.toggle_branch(2);
        assert_eq!(s.order, [0, 3, 1]);
        s.toggle_branch(0);
        let mut next = family().capture.unwrap();
        next.rows[0].start = Some(122);
        s.apply((0, Ok(next)));
        assert_eq!(s.order, [0, 3, 1, 2]);
    }

    #[test]
    fn tree_detaches_cycles_orphans_self_and_newer_parents() {
        let mut s = family();
        s.tree.enabled = true;
        let rows = &mut s.capture.as_mut().unwrap().rows;
        rows[0].parent = 322;
        s.reorder();
        assert_eq!(s.order, [2, 1, 0, 3]);
        assert_eq!(
            s.tree.visible.iter().map(|n| n.depth).collect::<Vec<_>>(),
            [0, 0, 0, 1]
        );
        let rows = &mut s.capture.as_mut().unwrap().rows;
        rows[0].parent = 320;
        rows[1].parent = 998;
        rows[2].parent = 999;
        rows[3].start = Some(122);
        s.reorder();
        assert_eq!(s.order, [2, 3, 1, 0]);
        assert!(s.tree.visible.iter().all(|n| n.parent.is_none()));
    }

    #[test]
    fn tree_keys_and_disclosures() {
        let mut rt =
            rune::Runtime::new(family(), window, (1160.0, 740.0), rune::Env::new(true, 1.0));
        rt.frame(0.0);
        let click = |rt: &mut rune::Runtime<State>, key: &str| {
            let [x, y, w, h] = rt
                .elements()
                .into_iter()
                .find(|e| e.key.as_deref() == Some(key))
                .unwrap()
                .rect;
            rt.pointer_down(x + w / 2., y + h / 2.);
            rt.pointer_up(x + w / 2., y + h / 2.);
            rt.frame(1. / 60.);
        };
        assert_eq!(rt.state.order, [2, 3, 1, 0]);
        click(&mut rt, SEARCH);
        for key in [Key::Tab, Key::Enter] {
            rt.key(KeyEvent {
                key,
                mods: Default::default(),
            });
            rt.frame(1. / 60.);
        }
        assert_eq!(rt.state.order, [0, 3, 1, 2]);
        for (key, pid, len) in [
            (Key::Down, 320, 4),
            (Key::Left, 320, 1),
            (Key::Right, 320, 4),
            (Key::Right, 323, 4),
            (Key::Left, 320, 4),
            (Key::Down, 323, 4),
            (Key::Down, 321, 4),
            (Key::Right, 322, 4),
        ] {
            rt.key(KeyEvent {
                key,
                mods: Default::default(),
            });
            rt.frame(1. / 60.);
            assert_eq!(rt.state.selected.unwrap().0, pid);
            assert_eq!(rt.state.order.len(), len);
        }
        rt.settle_all();
        rt.frame(0.0);
        click(&mut rt, "branch-320");
        assert_eq!(rt.state.selected, Some((320, Some(123))));
        assert_eq!(rt.state.order, [0]);
        click(&mut rt, "selector-Memory");
        assert!(
            !rt.elements()
                .iter()
                .any(|e| e.key.as_deref() == Some("mode-Tree"))
        );
        assert_eq!(rt.state.order.len(), 4);
        click(&mut rt, "selector-CPU");
        assert_eq!(rt.state.order, [0]);
        click(&mut rt, "mode-List");
        assert_eq!(rt.state.order, [2, 3, 1, 0]);
    }

    #[test]
    fn selector_and_summary_share_selection() {
        let mut rt =
            rune::Runtime::new(state(), window, (1160.0, 740.0), rune::Env::new(true, 1.0));
        rt.frame(0.0);
        assert_eq!(rt.state.metric, "CPU");
        for source in ["summary", "selector", "cycle-metric"] {
            let compact = source == "cycle-metric";
            if compact {
                rt = rune::Runtime::new(state(), window, (720.0, 480.0), rune::Env::new(true, 1.0));
                rt.frame(0.0);
            }
            for name in ["Memory", "Storage", "CPU"] {
                let key = if compact {
                    source.to_string()
                } else {
                    format!("{source}-{name}")
                };
                let [x, y, w, h] = rt
                    .elements()
                    .into_iter()
                    .find(|e| e.key.as_deref() == Some(&key))
                    .unwrap()
                    .rect;
                rt.pointer_down(x + w / 2.0, y + h / 2.0);
                rt.pointer_up(x + w / 2.0, y + h / 2.0);
                rt.frame(1.0 / 60.0);
                assert_eq!(rt.state.metric, name, "{key}");
                assert!(rt.state.descending);
                match name {
                    "Memory" => assert_eq!(rt.state.order, [0, 1, 2, 3]),
                    "Storage" => assert!(rt.state.column == ReadRate),
                    _ => assert_eq!(rt.state.order, [2, 3, 1, 0]),
                }
            }
        }
    }

    #[test]
    fn compact_keyboard_switch_preserves_frozen_selection_and_preferences() {
        let mut s = state();
        s.toggle();
        s.font_size = 20;
        s.toggle_column(Parent);
        s.toggle_column(Path);
        s.select(Some((322, Some(123))));
        s.toggle_pin((322, 123));
        s.query.replace_text("é");
        s.reorder();
        let mut rt = rune::Runtime::new(s, window, (720.0, 360.0), rune::Env::new(true, 1.0));
        rt.frame(0.0);
        for key in [Key::Tab, Key::Enter, Key::Enter] {
            rt.key(KeyEvent {
                key,
                mods: Default::default(),
            });
            rt.frame(1.0 / 60.0);
        }
        let s = &rt.state;
        assert_eq!(s.metric, "Storage");
        assert!(s.column == ReadRate && s.descending);
        assert!(s.columns().map(|c| c.0).eq([
            Name,
            Pid,
            Parent,
            Status,
            ReadRate,
            WriteRate,
            BytesRead,
            BytesWritten,
            Path
        ]));
        assert!(s.paused && s.show_parent && s.show_path);
        assert_eq!(s.query.text, "é");
        assert_eq!(s.order, [2]);
        assert_eq!(s.selected, Some((322, Some(123))));
        assert!(s.pins.contains(&(322, 123)));
        assert_eq!(s.capture.as_ref().unwrap().at, UNIX_EPOCH);
    }

    #[test]
    fn switch_resets_sort_but_reselection_and_refresh_do_not() {
        let mut s = state();
        let mut tx = Tx::default();
        assert!(
            s.columns()
                .map(|c| c.0)
                .eq([Name, Pid, Status, Cpu, CpuTime, Threads, Memory, Runtime])
        );
        s.sort(Memory);
        s.select_metric("Memory", &mut tx);
        assert!(s.columns().map(|c| c.0).eq([
            Name,
            Pid,
            Status,
            Memory,
            MemoryPercent,
            Cpu,
            Runtime
        ]));
        assert!(s.column == Memory && s.descending);
        s.sort(MemoryPercent);
        let mut next = capture(1);
        next.total = 1000;
        next.rows[1].rss = None;
        next.rows[3].rss = Some(100);
        s.apply((0, Ok(next)));
        assert_eq!(s.order, [0, 3, 2, 1]);
        s.sort(MemoryPercent);
        s.select_metric("Memory", &mut tx);
        assert_eq!(s.order, [2, 0, 3, 1]);
        s.toggle_column(Parent);
        s.sort(Parent);
        s.toggle_column(Parent);
        assert!(s.column == Memory && s.descending);
        s.select_metric("CPU", &mut tx);
        assert!(s.column == Cpu && s.descending);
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
    fn process_metrics_sort_raw_values_with_pid_ties_and_missing_last() {
        let mut s = state();
        let rows = &mut s.capture.as_mut().unwrap().rows;
        for (r, n) in rows[1..].iter_mut().zip([0, 1, 1]) {
            r.cpu_time = Some(n);
            r.threads = Some(n as u32);
            r.disk = Some((1 - n, n));
            r.disk_rates = Some((n as f64 / 10.0, 1.0 - n as f64));
        }
        let mut tx = Tx::default();
        for column in [
            CpuTime,
            Threads,
            ReadRate,
            BytesRead,
            WriteRate,
            BytesWritten,
        ] {
            if column == ReadRate {
                s.select_metric("Storage", &mut tx);
            } else {
                s.sort(column);
            }
            let (low, high) = if matches!(column, WriteRate | BytesRead) {
                ([2, 3, 1, 0], [1, 2, 3, 0])
            } else {
                ([1, 2, 3, 0], [2, 3, 1, 0])
            };
            assert_eq!(s.order, high);
            s.sort(column);
            s.select_metric(s.metric, &mut tx);
            assert_eq!(s.order, low);
        }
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
    fn path_follows_selection_not_late_replies() {
        let mut s = state();
        s.select(Some((322, Some(123))));
        let reply = (
            s.inspection,
            crate::Paths::from([((322, 123), "/Example/Studio".into())]),
        );
        s.latest.lock().unwrap().paths = Some(reply.clone());
        assert!(s.poll());
        assert_eq!(s.path(s.at(0)), Some("/Example/Studio"));
        s.select(Some((322, Some(124))));
        s.latest.lock().unwrap().paths = Some(reply);
        assert!(!s.poll());
        assert!(s.paths.is_empty());
    }

    #[test]
    fn pin_survives_filter_but_not_pid_reuse() {
        let mut s = state();
        s.toggle_pin((320, 123));
        assert_eq!(s.at(0).pid, 320);
        s.query.replace_text("Café");
        s.reorder();
        assert_eq!(s.order, [2]);
        s.query.replace_text("");
        s.sort(Name);
        assert_eq!(s.at(0).pid, 320);
        let mut next = capture(1);
        next.rows[0].start = Some(999);
        s.apply((0, Ok(next)));
        assert!(s.pins.is_empty());
        assert_ne!(s.at(0).pid, 320);
    }

    #[test]
    fn optional_columns_sort_and_hide() {
        let mut s = state();
        assert_eq!(s.columns().count(), 8);
        s.toggle_column(Parent);
        s.toggle_column(Path);
        assert_eq!(s.columns().count(), 10);
        s.sort(Path);
        s.latest.lock().unwrap().paths = Some((
            s.inspection,
            crate::Paths::from([((323, 123), "/A".into()), ((320, 123), "/B".into())]),
        ));
        assert!(s.poll());
        assert_eq!(s.order, [3, 0, 1, 2]);
        s.toggle_column(Path);
        assert!(s.column == Cpu && s.paths.is_empty() && s.show_parent);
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
