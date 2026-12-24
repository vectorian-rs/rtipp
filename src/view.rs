mod overview;
mod table;

use crate::{Row, State};
use rune::{Color, ColorScheme, Cx, El, Key, KeyEvent, TextStyle, Tx, col, row, text, text_input};
use std::{cmp::Ordering, time::UNIX_EPOCH};

pub const TITLE_HEIGHT: f32 = 48.0;
pub const DEFAULT_SIZE: u8 = 15;

struct Palette {
    window: u32,
    surface: u32,
    alternate: u32,
    elevated: u32,
    header: u32,
    border: u32,
    outline: u32,
    text: u32,
    secondary: u32,
    muted: u32,
    accent: u32,
    selected: u32,
    hover: u32,
    ram: u32,
    running: u32,
    warning: u32,
    high: u32,
    critical: u32,
}

const MIDNIGHT: Palette = Palette {
    window: 0x171822,
    surface: 0x1e202c,
    alternate: 0x222431,
    elevated: 0x292c3b,
    header: 0x252836,
    border: 0x383c50,
    outline: 0x79849e,
    text: 0xe2e6f3,
    secondary: 0xb8bfd6,
    muted: 0xacb6cf,
    accent: 0x89b4fa,
    selected: 0x303f5c,
    hover: 0x292f42,
    ram: 0xb4befe,
    running: 0xa6e3a1,
    warning: 0xf9e2af,
    high: 0xfab387,
    critical: 0xf38ba8,
};

// Catppuccin Latte with deeper accents for contrast on selected rows.
const LIGHT: Palette = Palette {
    window: 0xe6e9ef,
    surface: 0xeff1f5,
    alternate: 0xeaedf4,
    elevated: 0xe1e5f1,
    header: 0xdce0e8,
    border: 0xc3c8d6,
    outline: 0x72768e,
    text: 0x4c4f69,
    secondary: 0x555873,
    muted: 0x5c5f77,
    accent: 0x194bc5,
    selected: 0xd7e1fb,
    hover: 0xe2e8fa,
    ram: 0x7526c1,
    running: 0x286421,
    warning: 0x835006,
    high: 0xa23e06,
    critical: 0xb51446,
};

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
    fn set_theme(&mut self, theme: ColorScheme, tx: &mut Tx) {
        self.theme = theme;
        tx.set_color_scheme(theme);
    }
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
        Key::Command('t') => {
            let next = match s.theme {
                ColorScheme::Dark => ColorScheme::Light,
                ColorScheme::Light => ColorScheme::System,
                ColorScheme::System => ColorScheme::Dark,
            };
            s.set_theme(next, tx);
        }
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

fn label(value: impl Into<String>, color: u32) -> El {
    text(value.into())
        .font(TextStyle::new(14.0, 500.0))
        .color(Color::srgb(color))
}

fn palette(theme: ColorScheme, system_dark: bool) -> &'static Palette {
    if theme.is_dark(system_dark) {
        &MIDNIGHT
    } else {
        &LIGHT
    }
}

fn theme_switcher(p: &Palette, current: ColorScheme) -> El {
    let mut group = row()
        .h(30.0)
        .center_y()
        .px(2.0)
        .radius(7.0)
        .fill(Color::srgb(p.window));
    for (theme, name) in [
        (ColorScheme::Dark, "Midnight"),
        (ColorScheme::Light, "Light"),
        (ColorScheme::System, "System"),
    ] {
        let active = theme == current;
        let mut button = row()
            .key(name)
            .role("button")
            .focusable(true)
            .label(format!("{name} theme"))
            .a11y_selected(active)
            .h(26.0)
            .px(7.0)
            .center()
            .radius(5.0)
            .child(small(name, if active { p.accent } else { p.secondary }))
            .on_press(move |s: &mut State, tx: &mut Tx| s.set_theme(theme, tx));
        button = if active {
            button.fill(Color::srgb(p.selected))
        } else {
            button.hover(Color::srgb(p.hover))
        };
        group = group.child(button);
    }
    group
}

fn titlebar(p: &Palette, s: &State, inset: f32) -> El {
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
        ("Live · 3s", p.running)
    };
    let action = if s.paused { "Resume" } else { "Pause" };
    row()
        .key("titlebar")
        .w_full()
        .h(TITLE_HEIGHT)
        .center_y()
        .window_drag()
        .pl(inset + 12.0)
        .pr(12.0)
        .gap(7.0)
        .fill(Color::srgb(p.surface))
        .border_sides([0.0, 0.0, 1.0, 0.0], Color::srgb(p.border))
        .child(
            text("rtipp")
                .font(TextStyle::new(16.0, 650.0))
                .color(Color::srgb(p.text)),
        )
        .child(row().grow(1.0))
        .child(row().w(7.0).h(7.0).radius(3.5).fill(Color::srgb(color)))
        .child(label(status, p.secondary))
        .child(theme_switcher(p, s.theme))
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

fn toggle(p: &Palette, column: Column, title: &'static str, enabled: bool) -> El {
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
        .fill(Color::srgb(if enabled { p.selected } else { p.elevated }))
        .hover(Color::srgb(p.hover))
        .child(small(if enabled { "✓" } else { "+" }, p.accent))
        .child(small(title, p.secondary))
        .on_press(move |s: &mut State| s.toggle_column(column))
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
        .child(search_field(p, state, width))
        .child(toggle(p, Parent, "Parent PID", state.show_parent))
        .child(toggle(p, Path, "Full path", state.show_path))
        .child(row().grow(1.0));
    if let Some(capture) = &state.capture {
        tools = tools.child(label(
            format!("{} processes", capture.rows.len()),
            p.secondary,
        ));
        if width >= 930.0 {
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
    let p = palette(state.theme, cx.system_dark());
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
        .child(titlebar(p, state, inset));
    let min_height = if state.selected.is_some() {
        390.0
    } else {
        340.0
    };
    if let Some(capture) = &state.capture
        && height >= min_height
    {
        let detailed = width >= 1040.0 && height >= 510.0;
        root = root.child(overview::summary(p, capture, detailed));
    }
    root = root
        .child(toolbar(p, state, width))
        .child(table::process_list(p, state, width));
    if let Some(i) = state.selection_index() {
        root = root.child(table::details(p, state, state.at(i)));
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
    fn palette_contrast() {
        let light = |color| Color::srgb(color).luminance() + 0.05;
        let contrast = |a, b| light(a).max(light(b)) / light(a).min(light(b));
        for p in [&MIDNIGHT, &LIGHT] {
            for bg in [
                p.window,
                p.surface,
                p.alternate,
                p.header,
                p.elevated,
                p.hover,
                p.selected,
            ] {
                for fg in [
                    p.text,
                    p.secondary,
                    p.muted,
                    p.accent,
                    p.high,
                    p.critical,
                    p.warning,
                    p.running,
                    p.ram,
                ] {
                    assert!(contrast(fg, bg) >= 4.5, "{fg:x} on {bg:x}");
                }
            }
            for fg in [p.accent, p.ram, p.warning, p.high, p.critical] {
                assert!(contrast(fg, p.border) >= 3.0);
            }
            assert!(contrast(p.outline, p.hover) >= 3.0);
        }
    }

    #[test]
    fn theme_cycles_and_system_tracks_appearance() {
        let mut s = State::new();
        let mut tx = Tx::default();
        let key = KeyEvent {
            key: Key::Command('t'),
            mods: Default::default(),
        };
        assert_eq!(s.theme, ColorScheme::Dark);
        for theme in [ColorScheme::Light, ColorScheme::System, ColorScheme::Dark] {
            assert!(shortcut(&mut s, &key, &mut tx));
            assert_eq!(s.theme, theme);
            assert_eq!(
                palette(s.theme, false).window == LIGHT.window,
                theme != ColorScheme::Dark
            );
            assert_eq!(
                palette(s.theme, true).window == MIDNIGHT.window,
                theme != ColorScheme::Light
            );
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
