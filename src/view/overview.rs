use super::*;

fn system_color(value: f32, low: u32) -> u32 {
    match value {
        ..50.0 => low,
        ..75.0 => WARNING,
        ..90.0 => HIGH,
        _ => CRITICAL,
    }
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

fn core_meter(index: usize, usage: Option<f32>, columns: usize) -> El {
    let (name, width) = if columns == 2 {
        (format!("Core {index}"), 52.0)
    } else {
        (index.to_string(), 18.0)
    };
    let mut core = row()
        .grow(1.0)
        .min_w(0.0)
        .h(19.0)
        .gap(5.0)
        .center_y()
        .label(format!("Core {index}: {}", percent(usage)))
        .child(small(name, MUTED).w(width))
        .child(meter(usage, ACCENT));
    if columns <= 3 {
        let value = usage.map_or_else(|| "—".into(), |value| format!("{value:.0}%"));
        core = core.child(row().w(36.0).justify_end().child(small(value, SECONDARY)));
    }
    core
}

fn core_grid(cores: &[Option<f32>]) -> El {
    let columns = cores.len().div_ceil(6).max(2);
    let mut grid = col().w_full().gap(2.0);
    for (i, chunk) in cores.chunks(columns).enumerate() {
        let mut line = row().w_full().gap(12.0);
        for (j, &usage) in chunk.iter().enumerate() {
            line = line.child(core_meter(i * columns + j, usage, columns));
        }
        for _ in chunk.len()..columns {
            line = line.child(row().min_w(0.0).grow(1.0));
        }
        grid = grid.child(line);
    }
    grid
}

fn capacity(card: El, usage: Option<f32>, color: u32, values: Option<[u64; 3]>) -> El {
    let mut card = card.child(row().w_full().h(19.0).center_y().child(meter(usage, color)));
    for (i, name) in ["Total", "Used", "Free"].into_iter().enumerate() {
        card = card.child(stat(
            name,
            values.map_or_else(|| "—".into(), |v| memory(v[i])),
        ));
    }
    card
}

pub(super) fn summary(capture: &crate::Capture, detailed: bool) -> El {
    let info = &capture.overview;
    let ram = (capture.total > 0).then(|| capture.used as f32 * 100.0 / capture.total as f32);
    let cpu = panel("CPU usage", 240.0, 4.0, Some((capture.cpu, ACCENT)));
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
                        .child(meter(capture.cpu, ACCENT)),
                ),
            )
            .child(memory_panel.child(stat(
                "Used",
                format!(
                    "{:.1} / {:.1} GiB",
                    capture.used as f64 / (1 << 30) as f64,
                    capture.total as f64 / (1 << 30) as f64
                ),
            )));
    }
    let cpu = cpu.child(core_grid(&info.cores));
    let storage_pct = info
        .storage
        .map(|(total, free)| (total - free) as f32 * 100.0 / total as f32);
    let mut storage = panel("Storage", 160.0, 1.0, Some((storage_pct, ACCENT)));
    memory_panel = capacity(
        memory_panel,
        ram,
        RAM,
        Some([capture.total, capture.used, info.free]),
    );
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn network_rates_use_binary_units() {
        assert_eq!(rate(0.0), "0 B/s");
        assert_eq!(rate(1536.0), "1.5 KiB/s");
        assert_eq!(rate(1048576.0), "1.0 MiB/s");
    }

    #[test]
    fn system_usage_thresholds() {
        assert_eq!(
            [0., 50., 75., 90.].map(|v| system_color(v, ACCENT)),
            [ACCENT, WARNING, HIGH, CRITICAL]
        );
    }
}
