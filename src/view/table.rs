use super::*;
use rune::tok::Family;
use rune::{GrowthSpec, ScrollSpec};

const HEIGHT: f32 = 34.0;

pub(super) fn process_list(s: &State, width: f32) -> El {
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
    let min_width = 32.0 + s.columns().map(|(_, _, w, _)| w + 9.0).sum::<f32>() - 9.0;
    let grid = col()
        .w(width.max(min_width))
        .h_full()
        .child(headers(s))
        .child(table);
    row()
        .key("columns")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll_x()
        .child(grid)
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

pub(super) fn details(s: &State, r: &Row) -> El {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_emphasis_keeps_zero_and_multicore_values() {
        assert_eq!(percent(None), "—");
        assert_eq!(percent(Some(0.0)), "0.0%");
        assert_eq!(percent(Some(325.2)), "325.2%");
        assert_eq!(
            [0., 0.1, 25., 50., 100.].map(|v| cpu_color(Some(v))),
            [MUTED, TEXT, ACCENT, HIGH, CRITICAL]
        );
    }
}
