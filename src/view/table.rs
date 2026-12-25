use super::*;
use rune::tok::Family;
use rune::{GrowthSpec, ScrollSpec};
use std::fmt::Write;

const HEIGHT: f32 = 34.0;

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
            .virtual_rows(
                s.order.len(),
                HEIGHT,
                |s: &State, i| format!("pid-{}", s.at(i).pid).into(),
                move |s: &State, i| process(p, s, i),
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
        .child(headers(p, s))
        .child(table);
    row()
        .key("columns")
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
        Some(..50.0) => p.accent,
        Some(..100.0) => p.high,
        _ => p.critical,
    }
}

fn status_color(p: &Palette, status: &str) -> u32 {
    match status {
        "Running" | "Runnable" => p.running,
        "Starting" => p.accent,
        "Stopped" => p.high,
        "Zombie" => p.critical,
        _ => p.muted,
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

fn headers(p: &Palette, s: &State) -> El {
    let mut bar = line()
        .gap(4.0)
        .h(36.0)
        .fill(Color::srgb(p.header))
        .border_sides([1.0, 0.0, 1.0, 0.0], Color::srgb(p.border));
    for (column, title, width, growth) in s.columns() {
        if column != Name {
            bar = bar.child(row().w(1.0).h(14.0).fill(Color::srgb(p.border)));
        }
        let (arrow, direction, color) = if s.column != column {
            ("", "", p.secondary)
        } else if s.descending {
            (" ↓", ", descending", p.accent)
        } else {
            (" ↑", ", ascending", p.accent)
        };
        let mut header = cell(column, width, growth);
        if s.column == column {
            header = header.border_sides([0.0, 0.0, 2.0, 0.0], Color::srgb(p.accent));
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

fn process(p: &Palette, s: &State, i: usize) -> El {
    let r = s.at(i);
    let id = (r.pid, r.start());
    let selected = s.selected == Some(id);
    let bg = if selected {
        p.selected
    } else if i.is_multiple_of(2) {
        p.surface
    } else {
        p.alternate
    };
    let mut cpu = percent(r.cpu);
    let mut rss = r.rss.map_or_else(|| "—".into(), memory);
    let mut runtime = r.runtime.map_or_else(|| "—".into(), duration);
    let mut description = format!(
        "{}, PID {}, {}, CPU {cpu}, resident memory {rss}, runtime {runtime}",
        r.name.as_str(),
        r.pid,
        r.status()
    );
    if s.show_parent {
        write!(description, ", parent PID {}", r.parent).unwrap();
    }
    if s.show_path {
        description.push_str(", full path ");
        description.push_str(s.path(r).unwrap_or("unavailable"));
    }
    let pinned = r
        .start()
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
        item.border_sides([0.0, 0.0, 0.0, 3.0], Color::srgb(p.accent))
    } else {
        item.hover(Color::srgb(p.hover))
    };
    for (column, _, width, growth) in s.columns() {
        let value = match column {
            Name if pinned => format!("★ {}", r.name.as_str()),
            Name => r.name.as_str().to_owned(),
            Pid => r.pid.to_string(),
            Parent => r.parent.to_string(),
            Path => s.path(r).unwrap_or("—").to_owned(),
            Status => r.status().to_owned(),
            Cpu => std::mem::take(&mut cpu),
            Memory => std::mem::take(&mut rss),
            Runtime => std::mem::take(&mut runtime),
        };
        let mut slot = cell(column, width, growth).h(HEIGHT - 2.0);
        let mut content = match column {
            Path => small(value, p.secondary),
            Name if pinned => label(value, p.accent),
            Name => text(value)
                .font(TextStyle::new(15.0, 450.0))
                .color(Color::srgb(p.text)),
            Status => {
                slot = slot.gap(4.0).child(label("•", status_color(p, r.status())));
                label(value, p.secondary)
            }
            _ => {
                let color = match column {
                    Cpu => cpu_color(p, r.cpu),
                    Pid | Parent => p.muted,
                    _ if value == "—" => p.muted,
                    _ => p.text,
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
        .fill(Color::srgb(p.selected))
        .hover(Color::srgb(p.hover))
        .child(small(title, p.accent))
}

pub(super) fn details(p: &Palette, s: &State, r: &Row) -> El {
    let path = s.path(r);
    let reported = r.name.as_str();
    let name = path
        .and_then(|p| p.rsplit('/').next())
        .filter(|file| file.starts_with(reported) && matches!(reported.len(), 15 | 16 | 31 | 32))
        .unwrap_or(reported);
    let mut heading = row().w_full().gap(16.0).center_y().child(
        label(name, p.text)
            .grow(1.0)
            .shrink()
            .wrap_anywhere()
            .selectable(true),
    );
    if let Some(start) = r.start() {
        let id = (r.pid, start);
        heading = heading.child(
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
    heading = heading.child(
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
    let stats = format!(
        "PID {}   |   Parent PID {}   |   User ID {}   |   {}   |   CPU {}   |   Memory {}   |   Runtime {}",
        r.pid,
        r.parent,
        r.uid,
        r.status(),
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
        .fill(Color::srgb(p.surface))
        .border_sides([1.0, 0.0, 0.0, 0.0], Color::srgb(p.border))
        .scroll(ScrollSpec::default())
        .child(
            col()
                .w_full()
                .px(20.0)
                .py(10.0)
                .gap(5.0)
                .child(heading)
                .child(small(stats, p.secondary).w_full().wrap_anywhere())
                .child(
                    small(path.unwrap_or("Executable path unavailable"), p.secondary)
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
        let p = &MIDNIGHT;
        assert_eq!(percent(None), "—");
        assert_eq!(percent(Some(0.0)), "0.0%");
        assert_eq!(percent(Some(325.2)), "325.2%");
        assert_eq!(
            [0., 0.1, 25., 50., 100.].map(|v| cpu_color(p, Some(v))),
            [p.muted, p.text, p.accent, p.high, p.critical]
        );
    }
}
