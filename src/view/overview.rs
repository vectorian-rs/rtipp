use super::*;

fn system_color(p: &Palette, value: f32, low: u32) -> u32 {
    match value {
        ..50.0 => low,
        ..75.0 => p.warning,
        ..90.0 => p.high,
        _ => p.critical,
    }
}

fn meter(p: &Palette, value: Option<f32>, low: u32) -> El {
    let track = row()
        .grow(1.0)
        .min_w(0.0)
        .h(5.0)
        .radius(2.5)
        .fill(Color::srgb(p.border));
    match value {
        Some(v) => track.child(
            row()
                .w_frac((v / 100.0).clamp(0.0, 1.0))
                .h_full()
                .radius(2.5)
                .fill(Color::srgb(system_color(p, v, low))),
        ),
        None => track,
    }
}

fn panel(
    p: &Palette,
    name: &str,
    width: f32,
    growth: f32,
    usage: Option<(Option<f32>, u32)>,
) -> El {
    let mut heading = row()
        .w_full()
        .h(24.0)
        .center_y()
        .justify_between()
        .child(label(name, p.text));
    if let Some((value, color)) = usage {
        heading = heading.child(small(
            percent(value),
            value.map_or(p.muted, |v| system_color(p, v, color)),
        ));
    }
    col()
        .min_w(width)
        .grow(growth)
        .px(12.0)
        .py(9.0)
        .gap(4.0)
        .radius(10.0)
        .fill(Color::srgb(p.surface))
        .border(1.0, Color::srgb(p.border))
        .child(heading)
}

fn stat(p: &Palette, name: &str, value: String) -> El {
    row()
        .w_full()
        .h(19.0)
        .center_y()
        .justify_between()
        .child(small(name, p.muted))
        .child(small(value, p.text))
}

fn rate(bytes: f64) -> String {
    if bytes >= 1_073_741_824.0 {
        format!("{:.1} GiB/s", bytes / 1_073_741_824.0)
    } else if bytes >= 1048576.0 {
        format!("{:.1} MiB/s", bytes / 1048576.0)
    } else if bytes >= 1024.0 {
        format!("{:.1} KiB/s", bytes / 1024.0)
    } else {
        format!("{bytes:.0} B/s")
    }
}

fn core_meter(p: &Palette, index: usize, usage: Option<f32>, columns: usize) -> El {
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
        .child(small(name, p.muted).w(width))
        .child(meter(p, usage, p.accent));
    if columns <= 3 {
        let value = usage.map_or_else(|| "—".into(), |value| format!("{value:.0}%"));
        core = core.child(row().w(36.0).justify_end().child(small(value, p.secondary)));
    }
    core
}

fn core_grid(p: &Palette, cores: &[Option<f32>]) -> El {
    let columns = cores.len().div_ceil(6).max(2);
    let mut grid = col().w_full().gap(2.0);
    for (i, chunk) in cores.chunks(columns).enumerate() {
        let mut line = row().w_full().gap(12.0);
        for (j, &usage) in chunk.iter().enumerate() {
            line = line.child(core_meter(p, i * columns + j, usage, columns));
        }
        for _ in chunk.len()..columns {
            line = line.child(row().min_w(0.0).grow(1.0));
        }
        grid = grid.child(line);
    }
    grid
}

fn capacity(p: &Palette, card: El, usage: Option<f32>, color: u32, values: Option<[u64; 3]>) -> El {
    let mut card = card.child(
        row()
            .w_full()
            .h(19.0)
            .center_y()
            .child(meter(p, usage, color)),
    );
    for (i, name) in ["Total", "Used", "Free"].into_iter().enumerate() {
        card = card.child(stat(
            p,
            name,
            values.map_or_else(|| "—".into(), |v| memory(v[i])),
        ));
    }
    card
}

pub(super) fn summary(p: &Palette, capture: &crate::Capture, detailed: bool, selected: &str) -> El {
    let [cpu_name, memory_name, storage_name, network_name] = METRICS;
    let card = |name, width, growth, usage| {
        let active = selected == name;
        let title = if active && name == network_name {
            "Network · System-wide"
        } else {
            name
        };
        let mut el = panel(p, title, width, growth, usage);
        if active {
            el = el.border(2.0, Color::srgb(p.accent));
        }
        metric_button(el, name, active, "summary")
    };
    let info = &capture.overview;
    let ram = (capture.total > 0).then(|| capture.used as f32 * 100.0 / capture.total as f32);
    let show_network = selected == network_name;
    let network = || {
        let (rx, tx) = info
            .rates
            .map_or_else(|| ("—".into(), "—".into()), |(rx, tx)| (rate(rx), rate(tx)));
        let width = if show_network { 232.0 } else { 184.0 };
        let mut panel = card(network_name, width, 1.0, None);
        const NOTE: &str = "Per-process usage unavailable";
        if show_network {
            panel = panel.label(format!(
                "Network summary, system-wide. Received {rx}, sent {tx}. {NOTE}."
            ));
        }
        panel = panel
            .child(stat(p, "↓ Receive", rx))
            .child(stat(p, "↑ Send", tx));
        if show_network {
            panel = panel.child(small(NOTE, p.muted));
        }
        panel
    };
    let cpu = card(cpu_name, 240.0, 4.0, Some((capture.cpu, p.accent)));
    let mut memory_panel = card(memory_name, 160.0, 1.0, Some((ram, p.ram)));
    let strip = row().w_full().px(16.0).pt(10.0).gap(8.0);
    if !detailed && show_network {
        return strip
            .child(cpu.min_w(110.0).child(meter(p, capture.cpu, p.accent)))
            .child(memory_panel.min_w(138.0).child(meter(p, ram, p.ram)))
            .child(network());
    }
    if !detailed {
        return strip
            .child(
                cpu.child(
                    row()
                        .w_full()
                        .h(20.0)
                        .center_y()
                        .child(meter(p, capture.cpu, p.accent)),
                ),
            )
            .child(memory_panel.child(stat(
                p,
                "Used",
                format!(
                    "{:.1} / {:.1} GiB",
                    capture.used as f64 / (1 << 30) as f64,
                    capture.total as f64 / (1 << 30) as f64
                ),
            )));
    }
    let cpu = cpu.child(core_grid(p, &info.cores));
    let storage_pct = info
        .storage
        .map(|(total, free)| (total - free) as f32 * 100.0 / total as f32);
    let mut storage = card(storage_name, 160.0, 1.0, Some((storage_pct, p.accent)));
    memory_panel = capacity(
        p,
        memory_panel,
        ram,
        p.ram,
        Some([capture.total, capture.used, info.free]),
    );
    storage = capacity(
        p,
        storage,
        storage_pct,
        p.accent,
        info.storage.map(|(t, f)| [t, t - f, f]),
    );
    let minutes = info.uptime / 60;
    let mut system = panel(p, "System", 164.0, 1.0, None).child(stat(
        p,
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
            p,
            name,
            info.load
                .map_or_else(|| "—".into(), |v| format!("{:.2}", v[i])),
        ));
    }
    strip
        .child(cpu)
        .child(memory_panel.child(stat(p, "Available", memory(info.available))))
        .child(storage)
        .child(network())
        .child(system)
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
    fn network_detail_follows_selection_and_frozen_rates() {
        let card = |metric, rates| {
            let mut state = State::new();
            state.paused = true;
            state.metric = metric;
            state.capture = Some(crate::Capture {
                at: std::time::UNIX_EPOCH,
                cpu: None,
                used: 0,
                total: 0,
                rows: vec![],
                overview: crate::sample::Overview {
                    rates,
                    ..Default::default()
                },
            });
            let mut rt =
                rune::Runtime::new(state, window, (720.0, 360.0), rune::Env::new(true, 1.0));
            rt.frame(0.0);
            rt.elements()
                .into_iter()
                .find(|e| e.key.as_deref() == Some("summary-Network"))
        };
        assert!(card("CPU", None).is_none());
        for (rates, expected) in [
            (None, "Received —, sent —"),
            (Some((0.0, 0.0)), "Received 0 B/s, sent 0 B/s"),
            (
                Some((1_610_612_736.0, 1536.0)),
                "Received 1.5 GiB/s, sent 1.5 KiB/s",
            ),
        ] {
            let el = card("Network", rates).unwrap();
            let label = el.label.unwrap();
            assert!(label.contains("system-wide") && label.contains(expected));
            assert!(label.contains("Per-process usage unavailable"));
            assert!(el.rect[0] + el.rect[2] <= 720.0);
        }
    }

    #[test]
    fn system_usage_thresholds() {
        let p = &MIDNIGHT;
        assert_eq!(
            [0., 50., 75., 90.].map(|v| system_color(p, v, p.accent)),
            [p.accent, p.warning, p.high, p.critical]
        );
    }
}
