use crate::{Row, State};
use rune::tok::Family;
use rune::{
    Color, Cx, El, GrowthSpec, Key, KeyEvent, ScrollSpec, TextStyle, Tx, col, row, text, text_input,
};
use std::{cmp::Ordering, time::UNIX_EPOCH};

pub const TITLE_HEIGHT: f32 = 48.0;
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
    Parent,
    Path,
    Status,
    Cpu,
    Memory,
    Runtime,
}
use Column::*;

// Minimum widths and shares of the remaining space, in zoomed view points.
const COLUMNS: [(Column, &str, f32, f32); 8] = [
    (Name, "Process", 74.0, 50.0),
    (Pid, "PID", 46.0, 10.0),
    (Parent, "PPID", 58.0, 6.0),
    (Status, "Status", 82.0, 14.0),
    (Cpu, "CPU %", 65.0, 12.0),
    (Memory, "Memory", 88.0, 16.0),
    (Runtime, "Runtime", 104.0, 16.0),
    (Path, "Full path", 196.0, 100.0),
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
    fn columns(&self) -> impl Iterator<Item = (Column, &'static str, f32, f32)> {
        COLUMNS.into_iter().filter(|(c, ..)| match c {
            Parent => self.show_parent,
            Path => self.show_path,
            _ => true,
        })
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
            self.sort(Cpu);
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
                Status => compare(Some(&a.status), Some(&b.status), desc),
                Cpu => compare(a.cpu, b.cpu, desc),
                Memory => compare(a.rss, b.rss, desc),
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
            !matches!(column, Name | Status | Path)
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

fn titlebar(s: &State, inset: f32) -> El {
    let (status, color) = if s.error.is_some() {
        (
            if s.capture.is_some() {
                "Stale"
            } else {
                "Unavailable"
            },
            WARNING,
        )
    } else if s.paused {
        ("Paused", MUTED)
    } else if s.capture.is_none() {
        ("Loading…", MUTED)
    } else {
        ("Live · 3s", RUNNING)
    };
    let action = if s.paused { "Resume" } else { "Pause" };
    row()
        .key("titlebar")
        .w_full()
        .h(TITLE_HEIGHT)
        .center_y()
        .window_drag()
        .pl(inset + 18.0)
        .pr(16.0)
        .gap(10.0)
        .fill(Color::srgb(SURFACE))
        .border_sides([0.0, 0.0, 1.0, 0.0], Color::srgb(BORDER))
        .child(
            text("topppp")
                .font(TextStyle::new(16.0, 650.0))
                .color(Color::srgb(TEXT)),
        )
        .child(row().grow(1.0))
        .child(row().w(7.0).h(7.0).radius(3.5).fill(Color::srgb(color)))
        .child(label(status, SECONDARY))
        .child(
            row()
                .key("pause")
                .role("button")
                .label(action)
                .focusable(true)
                .center()
                .w(84.0)
                .h(30.0)
                .radius(7.0)
                .fill(Color::srgb(ELEVATED))
                .hover(Color::srgb(HOVER))
                .child(label(action, ACCENT))
                .on_press(State::toggle),
        )
}

fn small(value: impl Into<String>, color: u32) -> El {
    text(value.into())
        .font(TextStyle::new(13.0, 450.0).features("'tnum' 1"))
        .color(Color::srgb(color))
}

fn meter(value: Option<f32>, low: u32) -> El {
    let track = row()
        .grow(1.0)
        .min_w(0.0)
        .h(5.0)
        .radius(2.5)
        .fill(Color::srgb(BORDER));
    match value {
        Some(v) => track.child(
            row()
                .w_frac((v / 100.0).clamp(0.0, 1.0))
                .h_full()
                .radius(2.5)
                .fill(Color::srgb(system_color(v, low))),
        ),
        None => track,
    }
}

fn panel(name: &str, width: f32, growth: f32, usage: Option<(Option<f32>, u32)>) -> El {
    let mut heading = row()
        .w_full()
        .h(24.0)
        .center_y()
        .justify_between()
        .child(label(name, TEXT));
    if let Some((value, color)) = usage {
        heading = heading.child(small(
            percent(value),
            value.map_or(MUTED, |v| system_color(v, color)),
        ));
    }
    col()
        .min_w(width)
        .grow(growth)
        .px(12.0)
        .py(9.0)
        .gap(4.0)
        .radius(10.0)
        .fill(Color::srgb(SURFACE))
        .border(1.0, Color::srgb(BORDER))
        .child(heading)
}

fn stat(name: &str, value: String) -> El {
    row()
        .w_full()
        .h(19.0)
        .center_y()
        .justify_between()
        .child(small(name, MUTED))
        .child(small(value, TEXT))
}

fn rate(bytes: f64) -> String {
    if bytes >= 1048576.0 {
        format!("{:.1} MiB/s", bytes / 1048576.0)
    } else if bytes >= 1024.0 {
        format!("{:.1} KiB/s", bytes / 1024.0)
    } else {
        format!("{bytes:.0} B/s")
    }
}

fn summary(c: &crate::Capture, detailed: bool) -> El {
    let info = &c.overview;
    let ram = (c.total > 0).then(|| c.used as f32 * 100.0 / c.total as f32);
    let mut cpu = panel("CPU usage", 240.0, 4.0, Some((c.cpu, ACCENT)));
    let mut memory_panel = panel("Memory", 160.0, 1.0, Some((ram, RAM)));
    let strip = row().w_full().px(16.0).pt(10.0).gap(8.0);
    if !detailed {
        return strip
            .child(
                cpu.child(
                    row()
                        .w_full()
                        .h(20.0)
                        .center_y()
                        .child(meter(c.cpu, ACCENT)),
                ),
            )
            .child(memory_panel.child(stat(
                "Used",
                format!(
                    "{:.1} / {:.1} GiB",
                    c.used as f64 / (1 << 30) as f64,
                    c.total as f64 / (1 << 30) as f64
                ),
            )));
    }
    let columns = info.cores.len().div_ceil(6).max(2);
    let mut grid = col().w_full().gap(2.0);
    for (i, chunk) in info.cores.chunks(columns).enumerate() {
        let mut line = row().w_full().gap(12.0);
        for (j, &v) in chunk.iter().enumerate() {
            let n = i * columns + j;
            let mut core = row()
                .grow(1.0)
                .min_w(0.0)
                .h(19.0)
                .gap(5.0)
                .center_y()
                .label(format!("Core {n}: {}", percent(v)));
            core = core.child(
                small(
                    if columns == 2 {
                        format!("Core {n}")
                    } else {
                        n.to_string()
                    },
                    MUTED,
                )
                .w(if columns == 2 { 52.0 } else { 18.0 }),
            );
            core = core.child(meter(v, ACCENT));
            if columns <= 3 {
                core = core.child(row().w(36.0).justify_end().child(small(
                    v.map_or_else(|| "—".into(), |v| format!("{v:.0}%")),
                    SECONDARY,
                )));
            }
            line = line.child(core);
        }
        for _ in chunk.len()..columns {
            line = line.child(row().min_w(0.0).grow(1.0));
        }
        grid = grid.child(line);
    }
    cpu = cpu.child(grid);
    let storage_pct = info
        .storage
        .map(|(total, free)| (total - free) as f32 * 100.0 / total as f32);
    let mut storage = panel("Storage", 160.0, 1.0, Some((storage_pct, ACCENT)));
    let capacity = |card: El, pct, color, values: Option<[u64; 3]>| {
        let mut card = card.child(row().w_full().h(19.0).center_y().child(meter(pct, color)));
        for (i, name) in ["Total", "Used", "Free"].into_iter().enumerate() {
            card = card.child(stat(
                name,
                values.map_or_else(|| "—".into(), |v| memory(v[i])),
            ));
        }
        card
    };
    memory_panel = capacity(memory_panel, ram, RAM, Some([c.total, c.used, info.free]));
    storage = capacity(
        storage,
        storage_pct,
        ACCENT,
        info.storage.map(|(t, f)| [t, t - f, f]),
    );
    let minutes = info.uptime / 60;
    let mut system = panel("System", 164.0, 1.0, None).child(stat(
        "Uptime",
        format!(
            "{}d {}h {}m",
            minutes / 1440,
            minutes / 60 % 24,
            minutes % 60
        ),
    ));
    for (i, name) in ["1m load", "5m load", "15m load"].into_iter().enumerate() {
        system = system.child(stat(
            name,
            info.load
                .map_or_else(|| "—".into(), |v| format!("{:.2}", v[i])),
        ));
    }
    let network = panel("Network I/O", 184.0, 1.0, None)
        .child(stat(
            "↓ Receive",
            info.rates.map_or_else(|| "—".into(), |(rx, _)| rate(rx)),
        ))
        .child(stat(
            "↑ Send",
            info.rates.map_or_else(|| "—".into(), |(_, tx)| rate(tx)),
        ));
    strip
        .child(cpu)
        .child(memory_panel.child(stat("Available", memory(info.available))))
        .child(storage)
        .child(system)
        .child(network)
}

fn line() -> El {
    row().w_full().px(16.0).center_y()
}

fn cell(column: Column, width: f32, growth: f32) -> El {
    let base = row().min_w(width).grow(growth).h_full().center_y();
    match column {
        Name | Status | Path => base,
        _ => base.justify_end(),
    }
}

fn headers(s: &State) -> El {
    let mut bar = line()
        .gap(4.0)
        .h(36.0)
        .fill(Color::srgb(HEADER))
        .border_sides([1.0, 0.0, 1.0, 0.0], Color::srgb(BORDER));
    for (column, title, width, growth) in s.columns() {
        if column != Name {
            bar = bar.child(row().w(1.0).h(14.0).fill(Color::srgb(BORDER)));
        }
        let (arrow, direction, color) = if s.column != column {
            ("", "", SECONDARY)
        } else if s.descending {
            (" ↓", ", descending", ACCENT)
        } else {
            (" ↑", ", ascending", ACCENT)
        };
        let mut header = cell(column, width, growth);
        if s.column == column {
            header = header.border_sides([0.0, 0.0, 2.0, 0.0], Color::srgb(ACCENT));
        }
        bar = bar.child(
            header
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
    let mut description = format!(
        "{}, PID {}, {}, CPU {cpu}, resident memory {rss}, runtime {runtime}",
        r.name, r.pid, r.status
    );
    if s.show_parent {
        description.push_str(&format!(", parent PID {}", r.parent));
    }
    if s.show_path {
        description.push_str(&format!(
            ", full path {}",
            s.path(r).unwrap_or("unavailable")
        ));
    }
    let pinned = r
        .start
        .is_some_and(|start| s.pins.contains(&(r.pid, start)));
    if pinned {
        description.push_str(", pinned");
    }
    let mut item = line()
        .gap(9.0)
        .label(description)
        .h(HEIGHT)
        .role("option")
        .a11y_selected(selected)
        .fill(Color::srgb(bg))
        .on_press(move |s: &mut State, tx: &mut Tx| {
            s.select(Some(id));
            tx.focus(TABLE, false);
            tx.scroll_into_view(format!("pid-{}", id.0));
        });
    item = if selected {
        item.border_sides([0.0, 0.0, 0.0, 3.0], Color::srgb(ACCENT))
    } else {
        item.hover(Color::srgb(HOVER))
    };
    for (column, _, width, growth) in s.columns() {
        let value = match column {
            Name => r.name.clone(),
            Pid => r.pid.to_string(),
            Parent => r.parent.to_string(),
            Path => s.path(r).unwrap_or("—").to_owned(),
            Status => r.status.clone(),
            Cpu => cpu.clone(),
            Memory => rss.clone(),
            Runtime => runtime.clone(),
        };
        let mut slot = cell(column, width, growth).h(HEIGHT - 2.0);
        let mut content = match column {
            Path => small(value, SECONDARY),
            Name if pinned => label(format!("★ {value}"), ACCENT),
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
                    Pid | Parent => MUTED,
                    _ if value == "—" => MUTED,
                    _ => TEXT,
                };
                text(value)
                    .font(TextStyle::new(14.0, 400.0).family(Family::SystemMono))
                    .color(Color::srgb(color))
            }
        };
        if matches!(column, Name | Status | Path) {
            content = content.grow(1.0).shrink().truncate();
        }
        item = item.child(slot.child(content));
    }
    item
}

fn action(key: &'static str, title: &'static str) -> El {
    row()
        .key(key)
        .role("button")
        .label(title)
        .focusable(true)
        .h(26.0)
        .center()
        .px(9.0)
        .radius(6.0)
        .fill(Color::srgb(SELECTED))
        .hover(Color::srgb(HOVER))
        .child(small(title, ACCENT))
}

fn details(s: &State, r: &Row) -> El {
    let path = s.path(r);
    let name = path
        .and_then(|p| p.rsplit('/').next())
        .filter(|file| file.starts_with(&r.name) && matches!(r.name.len(), 15 | 16 | 31 | 32))
        .unwrap_or(&r.name);
    let mut heading = row().w_full().gap(16.0).center_y().child(
        label(name, TEXT)
            .grow(1.0)
            .shrink()
            .wrap_anywhere()
            .selectable(true),
    );
    if let Some(start) = r.start {
        let id = (r.pid, start);
        heading = heading.child(
            action(
                "pin",
                if s.pins.contains(&id) {
                    "Unpin"
                } else {
                    "Pin to top"
                },
            )
            .on_press(move |s: &mut State, tx: &mut Tx| {
                s.toggle_pin(id);
                tx.scroll_to_instant(TABLE, 0.0, 0.0);
            }),
        );
    }
    heading = heading.child(
        action(
            "monitor",
            if s.monitor_error {
                "Retry Activity Monitor"
            } else {
                "Activity Monitor ↗"
            },
        )
        .on_press(|s: &mut State| {
            if let Some(tx) = &s.control {
                s.monitor_error = tx.send(crate::Command::OpenMonitor).is_err();
            }
        }),
    );
    let stats = format!(
        "PID {}   |   Parent PID {}   |   User ID {}   |   {}   |   CPU {}   |   Memory {}   |   Runtime {}",
        r.pid,
        r.parent,
        r.uid,
        r.status,
        percent(r.cpu),
        r.rss.map_or_else(|| "—".into(), memory),
        r.runtime.map_or_else(|| "—".into(), duration)
    );
    col()
        .key(format!("detail-{}", r.pid))
        .label("Selected process and executable path")
        .focusable(true)
        .w_full()
        .max_h(108.0)
        .fill(Color::srgb(SURFACE))
        .border_sides([1.0, 0.0, 0.0, 0.0], Color::srgb(BORDER))
        .scroll(ScrollSpec::default())
        .child(
            col()
                .w_full()
                .px(20.0)
                .py(10.0)
                .gap(5.0)
                .child(heading)
                .child(small(stats, SECONDARY).w_full().wrap_anywhere())
                .child(
                    small(path.unwrap_or("Executable path unavailable"), SECONDARY)
                        .w_full()
                        .wrap_anywhere()
                        .selectable(true),
                ),
        )
}

fn toggle(column: Column, title: &'static str, enabled: bool) -> El {
    row()
        .key(format!("show-{title}"))
        .role("button")
        .focusable(true)
        .label(format!(
            "{} {title} column",
            if enabled { "Hide" } else { "Show" }
        ))
        .h(30.0)
        .px(9.0)
        .center()
        .radius(7.0)
        .gap(5.0)
        .fill(Color::srgb(if enabled { SELECTED } else { ELEVATED }))
        .hover(Color::srgb(HOVER))
        .child(small(if enabled { "✓" } else { "+" }, ACCENT))
        .child(small(title, SECONDARY))
        .on_press(move |s: &mut State| s.toggle_column(column))
}

pub fn window(s: &State, cx: &mut Cx<State>) -> El {
    let zoom = f32::from(s.font_size) / f32::from(DEFAULT_SIZE);
    cx.zoom(zoom);
    cx.titlebar_height(TITLE_HEIGHT * zoom);
    let (width, height) = cx.window_size();
    let inset = cx.titlebar_inset().max(80.0 / zoom);
    cx.focus_ring(2.0, -2.0, Color::srgb(ACCENT));
    cx.press_on_return();
    cx.web_focus();
    let search = text_input(&s.query, TextStyle::new(15.0, 400.0).lh(22.0))
        .key(SEARCH)
        .label("Search by process name or exact PID")
        .placeholder(
            if width < 650.0 {
                "Search"
            } else {
                "Search by name or PID"
            },
            Color::srgb(MUTED),
        )
        .single_line()
        .grow(1.0)
        .shrink()
        .h(22.0)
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
        .w(320.0)
        .shrink()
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
            .scroll_anchor_off_top()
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
    let mut root = col()
        .w_full()
        .h_full()
        .fill(Color::srgb(WINDOW))
        .child(titlebar(s, inset));
    let mut tools = row()
        .w_full()
        .px(16.0)
        .h(56.0)
        .gap(12.0)
        .center_y()
        .child(search)
        .child(toggle(Parent, "Parent PID", s.show_parent))
        .child(toggle(Path, "Full path", s.show_path))
        .child(row().grow(1.0));
    if let Some(c) = &s.capture {
        let min_height = if s.selected.is_some() { 390.0 } else { 340.0 };
        if height >= min_height {
            root = root.child(summary(c, width >= 1040.0 && height >= 510.0));
        }
        tools = tools.child(label(format!("{} processes", c.rows.len()), SECONDARY));
        if width >= 930.0 {
            let time =
                c.at.duration_since(UNIX_EPOCH)
                    .map_or_else(|_| "—".into(), |d| duration(d.as_secs() % 86400));
            tools = tools.child(small(format!("Updated {time} UTC"), MUTED));
        }
    }
    let min_width = 32.0 + s.columns().map(|(_, _, w, _)| w + 9.0).sum::<f32>() - 9.0;
    let grid = col()
        .w(width.max(min_width))
        .h_full()
        .child(headers(s))
        .child(table);
    root = root.child(tools).child(
        row()
            .key("columns")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll_x()
            .child(grid),
    );
    if let Some(i) = s.selection_index() {
        root = root.child(details(s, s.at(i)));
    }
    root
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
    fn network_rates_use_binary_units() {
        assert_eq!(rate(0.0), "0 B/s");
        assert_eq!(rate(1536.0), "1.5 KiB/s");
        assert_eq!(rate(1048576.0), "1.0 MiB/s");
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
            parent: 1,
            uid: 501,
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
            overview: Default::default(),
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
        assert_eq!(s.columns().count(), 6);
        s.toggle_column(Parent);
        s.toggle_column(Path);
        assert_eq!(s.columns().count(), 8);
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
