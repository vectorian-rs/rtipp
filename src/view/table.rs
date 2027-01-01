use super::*;
use rune::tok::Family;
use rune::{GrowthSpec, ScrollSpec};
use std::fmt::Write;

pub(super) const HEIGHT: f32 = 34.0;
const PADDING: f32 = 16.0;
const HEADER_GAP: f32 = 4.0;
const DIVIDER: f32 = 1.0;
const CELL_GAP: f32 = 2.0 * HEADER_GAP + DIVIDER;

fn row_key(pid: u32, emit: &mut dyn FnMut(&str)) {
    use std::io::{Cursor, Write};

    let mut key = Cursor::new([0; 14]); // "pid-" and at most ten decimal digits.
    write!(key, "pid-{pid}").unwrap();
    emit(std::str::from_utf8(&key.get_ref()[..key.position() as usize]).unwrap());
}

pub(super) fn process_list(p: &'static Palette, s: &State, width: f32) -> El {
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
            p.muted,
        ))
    } else {
        col()
            .key("rows")
            .w_full()
            .growth(GrowthSpec::default())
            .scroll_anchor_off_top()
            .virtual_rows_key_with(
                s.order.len(),
                HEIGHT,
                |s: &State, i, emit| row_key(s.at(i).pid, emit),
                move |s: &State, i| process(p, s, i),
            )
            // Keep Rune's 0.4-viewport refill step with fewer offscreen rows.
            .virtual_overscan(0.5, 0.1)
    };
    let table = col()
        .key(TABLE)
        .on_scroll_offset(s.fps.watch(1))
        .role("listbox")
        .label(match s.metric {
            "GPU" => "Processes show CPU and resident memory, not GPU usage. 100% CPU equals one logical core.",
            "Memory" => "Memory view. Processes show resident memory and its share of physical RAM. 100% CPU equals one logical core.",
            "Storage" => "Task-attributed disk I/O. Rates and cumulative bytes, not file operations, device throughput or volume space.",
            _ => "Processes. 100% CPU equals one logical core. CPU Time is cumulative user and system time. Memory is resident memory.",
        })
        .focusable(true)
        .on_key(navigate)
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .child(rows);
    let min_width =
        2.0 * PADDING + s.columns().map(|(_, _, w, _)| w + CELL_GAP).sum::<f32>() - CELL_GAP;
    let grid = col()
        .w(width.max(min_width))
        .h_full()
        .child(headers(p, s))
        .child(table);
    row()
        .key("columns")
        .on_scroll_offset(s.fps.watch(0))
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll_x()
        .child(grid)
}

fn cpu_color(p: &Palette, cpu: Option<f32>) -> u32 {
    match cpu {
        None | Some(0.0) => p.muted,
        Some(..25.0) => p.text,
        Some(..50.0) => p.ok,
        Some(..100.0) => p.warning,
        _ => p.critical,
    }
}

fn status_color(p: &Palette, status: &str) -> u32 {
    match status {
        "Running" | "Runnable" | "Starting" => p.ok,
        "Stopped" => p.warning,
        "Zombie" => p.critical,
        _ => p.muted,
    }
}

fn line() -> El {
    row().w_full().px(PADDING).center_y()
}

fn cell(column: Column, width: f32, growth: f32) -> El {
    let base = row().min_w(width).grow(growth).h_full().center_y();
    if column.is_text() {
        base
    } else {
        base.justify_end()
    }
}

fn headers(p: &Palette, s: &State) -> El {
    let mut bar = line()
        .gap(HEADER_GAP)
        .h(36.0)
        .fill(Color::srgb(p.header))
        .border_sides([1.0, 0.0, 1.0, 0.0], Color::srgb(p.border));
    for (column, title, width, growth) in s.columns() {
        if column != Name {
            bar = bar.child(row().w(DIVIDER).h(14.0).fill(Color::srgb(p.border)));
        }
        let (arrow, direction, color) = if s.column != column {
            ("", "", p.secondary)
        } else if s.descending {
            (" ↓", ", descending", p.selection_edge)
        } else {
            (" ↑", ", ascending", p.selection_edge)
        };
        let mut header = cell(column, width, growth);
        if s.column == column {
            header = header.border_sides([0.0, 0.0, 2.0, 0.0], Color::srgb(p.selection_edge));
        }
        bar = bar.child(
            header
                .key(title)
                .role("button")
                .label(format!("Sort by {title}{direction}"))
                .focusable(true)
                .hover(Color::srgb(p.hover))
                .child(label(format!("{title}{arrow}"), color))
                .on_press(move |s: &mut State, tx: &mut Tx| {
                    s.sort(column);
                    tx.scroll_to_instant(TABLE, 0.0, 0.0);
                }),
        );
    }
    bar
}

fn memory_percent(rss: Option<u64>, total: u64) -> Option<f32> {
    let bytes = rss?;
    (total > 0).then(|| bytes as f32 * 100.0 / total as f32)
}

fn cpu_time(ns: u64) -> String {
    let mut time = duration(ns / 1_000_000_000);
    write!(time, ".{:02}", ns / 10_000_000 % 100).unwrap();
    time
}

fn disk_bytes(mut bytes: f64, suffix: &str) -> String {
    if bytes > 0.0 && bytes < 1.0 {
        return format!("<1 B{suffix}");
    }
    let precision = usize::from(bytes >= 1024.0);
    let mut unit = "B";
    for next in ["KiB", "MiB", "GiB", "TiB", "PiB", "EiB"] {
        if bytes < 1024.0 {
            break;
        }
        bytes /= 1024.0;
        unit = next;
    }
    format!("{bytes:.precision$} {unit}{suffix}")
}

fn reading<T>(value: Option<T>, format: impl FnOnce(T) -> String) -> String {
    value.map_or_else(|| "—".into(), format)
}

fn field_value(
    s: &State,
    r: &Row,
    column: Column,
    pinned: bool,
    description: &mut String,
) -> String {
    let (prefix, value) = match column {
        Name => {
            let name = r.name.as_str();
            description.push_str(name);
            return if pinned {
                ["★ ", name].concat()
            } else {
                name.to_owned()
            };
        }
        Pid => (", PID ", r.pid.to_string()),
        Parent => (", parent PID ", r.parent.to_string()),
        Path => (", full path ", s.path(r).unwrap_or("—").to_owned()),
        Status => (", status ", r.status.to_owned()),
        Cpu => (", CPU ", percent(r.cpu)),
        CpuTime => (", CPU time ", reading(r.cpu_time, cpu_time)),
        Threads => (", threads ", reading(r.threads, |n| n.to_string())),
        ReadRate => (
            ", disk read rate ",
            reading(r.disk_rates, |d| disk_bytes(d.0, "/s")),
        ),
        WriteRate => (
            ", disk write rate ",
            reading(r.disk_rates, |d| disk_bytes(d.1, "/s")),
        ),
        BytesRead => (
            ", total read ",
            reading(r.disk, |d| disk_bytes(d.0 as f64, "")),
        ),
        BytesWritten => (
            ", total written ",
            reading(r.disk, |d| disk_bytes(d.1 as f64, "")),
        ),
        Memory => (", resident memory ", reading(r.rss, memory)),
        MemoryPercent => (
            ", share of physical RAM ",
            percent(memory_percent(r.rss, s.capture.as_ref().unwrap().total)),
        ),
        Runtime => (", runtime ", reading(r.runtime, duration)),
    };
    description.push_str(prefix);
    description.push_str(if value == "—" {
        "unavailable"
    } else {
        &value
    });
    value
}

fn disclosure(p: &Palette, r: &Row, node: &tree::Node, description: &mut String) -> El {
    write!(description, ", level {}", node.depth + 1).unwrap();
    let arrow = row().w(24.0).h(28.0).center();
    let Some(open) = node.expanded else {
        return arrow;
    };
    let (state, action, glyph) = if open {
        (", expanded", "Collapse", "⌄")
    } else {
        (", collapsed", "Expand", "›")
    };
    description.push_str(state);
    let id = (r.pid, r.start);
    arrow
        .key(format!("branch-{}", r.pid))
        .role("button")
        .label(format!("{action} {}", r.name))
        .hover(Color::srgb(p.hover))
        .radius(5.0)
        .child(label(glyph, p.secondary))
        .on_press(move |s: &mut State, tx: &mut Tx| {
            let Some(index) = s.index_of(id) else { return };
            if s.tree.visible.get(index).and_then(|n| n.expanded) == Some(open) {
                tx.instant();
                s.toggle_branch(index);
                tx.focus(TABLE, false);
            }
        })
}

fn process_name(p: &Palette, value: String, pinned: bool, node: Option<&tree::Node>) -> El {
    let branch = node.is_some_and(|n| n.expanded.is_some());
    text(value)
        .font(TextStyle::new(15.0, if branch { 600.0 } else { 450.0 }))
        .color(Color::srgb(if pinned { p.accent } else { p.text }))
}

fn selectable_row(p: &Palette, i: usize, id: (u32, Option<u64>), selected: bool) -> El {
    let bg = if selected {
        p.selected
    } else if i.is_multiple_of(2) {
        p.surface
    } else {
        p.alternate
    };
    let item = line()
        .gap(CELL_GAP)
        .h(HEIGHT)
        .role("option")
        .a11y_selected(selected)
        .fill(Color::srgb(bg))
        .on_press(move |s: &mut State, tx: &mut Tx| {
            s.select(Some(id));
            tx.focus(TABLE, false);
            tx.scroll_into_view(format!("pid-{}", id.0));
        });
    if selected {
        item.border_sides([0.0, 0.0, 0.0, 3.0], Color::srgb(p.selection_edge))
    } else {
        item.hover(Color::srgb(p.hover))
    }
}

fn process(p: &Palette, s: &State, i: usize) -> El {
    let r = s.at(i);
    let id = (r.pid, r.start);
    let mut item = selectable_row(p, i, id, s.selected == Some(id));
    let mut description = String::with_capacity(r.name.len() + 160);
    let pinned = r
        .start
        .is_some_and(|start| s.pins.contains(&(r.pid, start)));
    for (column, _, width, growth) in s.columns() {
        let value = field_value(s, r, column, pinned, &mut description);
        let mut slot = cell(column, width, growth).h(HEIGHT - 2.0);
        let mut content = match column {
            Path => small(value, p.secondary),
            Name => {
                let node = s.tree.visible.get(i);
                if let Some(node) = node {
                    let arrow = disclosure(p, r, node, &mut description);
                    slot = slot.pl(node.depth.min(7) as f32 * 14.0).child(arrow);
                }
                process_name(p, value, pinned, node)
            }
            Status => {
                slot = slot.gap(4.0).child(label("•", status_color(p, r.status)));
                label(value, p.secondary)
            }
            _ => {
                let color = match column {
                    Cpu => cpu_color(p, r.cpu),
                    Pid | Parent => p.muted,
                    _ if value == "—" => p.muted,
                    _ => p.text,
                };
                number(value, color)
            }
        };
        if column.is_text() {
            content = content.grow(1.0).shrink().truncate();
        }
        item = item.child(slot.child(content));
    }
    if pinned {
        description.push_str(", pinned");
    }
    item.label(description)
}

fn number(value: String, color: u32) -> El {
    text(value)
        .font(TextStyle::new(14.0, 400.0).family(Family::SystemMono))
        .color(Color::srgb(color))
}

fn fields(p: &Palette, r: &Row, width: f32, compact: bool) -> El {
    let columns = if compact { 4 } else { 7 };
    let field = |title: &str, value: El| {
        col()
            .w((width - 2.0 * PADDING) / columns as f32)
            .pr(8.0)
            .gap(2.0)
            .child(small(title, p.muted))
            .child(value.w_full().wrap_anywhere())
    };
    let rss = reading(r.rss, memory);
    let runtime = reading(r.runtime, duration);
    let mut cells = [
        field("PID", number(r.pid.to_string(), p.text)),
        field("Parent PID", number(r.parent.to_string(), p.text)),
        field("User ID", number(r.uid.to_string(), p.text)),
        field("Status", label(r.status, p.text)),
        field("CPU", number(percent(r.cpu), p.text)),
        field("Memory", number(rss, p.text)),
        field("Runtime", number(runtime, p.text)),
    ]
    .into_iter();
    let mut group = col().w_full().gap(8.0);
    while cells.len() > 0 {
        group = group.child(row().w_full().children(cells.by_ref().take(columns)));
    }
    group
}

fn action(p: &Palette, key: &'static str, title: &'static str) -> El {
    row()
        .key(key)
        .role("button")
        .label(title)
        .focusable(true)
        .h(26.0)
        .center()
        .px(9.0)
        .radius(6.0)
        .fill(Color::srgb(p.elevated))
        .hover(Color::srgb(p.hover))
        .child(small(title, p.accent))
}

pub(super) fn details(p: &Palette, s: &State, r: &Row, width: f32, height: f32) -> El {
    let path = s.path(r);
    let name = path
        .and_then(|p| p.rsplit('/').next())
        .filter(|file| file.starts_with(&r.name) && matches!(r.name.len(), 15 | 16 | 31 | 32))
        .unwrap_or(&r.name);
    let mut actions = row().gap(8.0).center_y();
    if let Some(start) = r.start {
        let id = (r.pid, start);
        actions = actions.child(
            action(
                p,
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
    actions = actions.child(
        action(
            p,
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
    let compact = width < 816.0;
    let title = label(name, p.text).wrap_anywhere().selectable(true);
    let heading = if compact {
        col().w_full().gap(4.0).child(title.w_full()).child(actions)
    } else {
        row()
            .w_full()
            .gap(16.0)
            .center_y()
            .child(title.shrink().min_w(0.0))
            .child(actions)
    };
    col()
        .key(format!("detail-{}", r.pid))
        .label("Selected process and executable path")
        .focusable(true)
        .w_full()
        .max_h((height / 3.0).clamp(96.0, 180.0))
        .fill(Color::srgb(p.surface))
        .border_sides([1.0, 0.0, 0.0, 0.0], Color::srgb(p.border))
        .scroll(ScrollSpec::default())
        .child(
            col()
                .w_full()
                .px(PADDING)
                .py(6.0)
                .gap(if compact { 4.0 } else { 8.0 })
                .child(heading)
                .child(fields(p, r, width, compact))
                .child(
                    row()
                        .w_full()
                        .gap(10.)
                        .child(small("Full path", p.muted))
                        .child(
                            small(path.unwrap_or("Unavailable"), p.secondary)
                                .grow(1.)
                                .shrink()
                                .min_w(0.)
                                .wrap_anywhere()
                                .selectable(true),
                        ),
                ),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn row_keys_match_scroll_targets() {
        for pid in [0, 7, 10000, u32::MAX] {
            let mut key = String::new();
            row_key(pid, &mut |s| key.push_str(s));
            assert_eq!(key, format!("pid-{pid}"));
        }
    }

    #[test]
    fn details_reflow_whole_fields() {
        let r = Row {
            name: "Example".into(),
            pid: 2048,
            parent: 101,
            uid: 501,
            start: None,
            status: "Sleeping",
            cpu: Some(0.0),
            ..Default::default()
        };
        for (width, compact, expected) in [(1160.0, false, &[7][..]), (540.0, true, &[4, 3][..])] {
            let grid = fields(&MIDNIGHT, &r, width, compact);
            let counts: Vec<_> = grid
                .children
                .iter()
                .map(|line| line.children.len())
                .collect();
            assert_eq!(counts, expected);
        }
    }

    #[test]
    fn cumulative_time_and_disk_units_distinguish_zero_and_missing() {
        assert_eq!(cpu_time(90_000_129_000_000), "25:00:00.12");
        assert_eq!(reading(Some(0), cpu_time), "00:00:00.00");
        assert_eq!(reading(None, cpu_time), "—");
        assert_eq!(disk_bytes(0.0, "/s"), "0 B/s");
        assert_eq!(disk_bytes(0.25, "/s"), "<1 B/s");
        assert_eq!(disk_bytes(1536.0, "/s"), "1.5 KiB/s");
        assert_eq!(disk_bytes((3_u64 << 40) as f64, ""), "3.0 TiB");
    }

    #[test]
    fn share_of_physical_ram_distinguishes_zero_from_unavailable() {
        assert_eq!(memory_percent(Some(3 << 30), 8 << 30), Some(37.5));
        assert_eq!(memory_percent(Some(0), 100), Some(0.0));
        assert_eq!(memory_percent(None, 100), None);
        assert_eq!(memory_percent(Some(10), 0), None);
    }

    #[test]
    fn cpu_emphasis_keeps_zero_and_multicore_values() {
        let p = &MIDNIGHT;
        assert_eq!(percent(None), "—");
        assert_eq!(percent(Some(0.0)), "0.0%");
        assert_eq!(percent(Some(325.2)), "325.2%");
        assert_eq!(
            [0., 0.1, 25., 50., 100.].map(|v| cpu_color(p, Some(v))),
            [p.muted, p.text, p.ok, p.warning, p.critical]
        );
    }
}
