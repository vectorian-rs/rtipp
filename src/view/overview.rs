use super::*;
use crate::history::{History, Point};

fn trace(
    history: &History,
    color: Color,
    max: f64,
    value: fn(&Point) -> Option<f64>,
) -> rune::Shape {
    let Some(last) = history.points.back().filter(|_| max > 0.) else {
        return rune::Shape::new();
    };
    // One horizontal unit per second, anchored to the frozen capture rather than the clock.
    let mut shape = rune::Shape::with_capacity(history.points.len()).view_box(120., 19.);
    let mut previous = None;
    for point in &history.points {
        let Some(v) = value(point) else {
            previous = None;
            continue;
        };
        let x = 120. - (last.sampled - point.sampled).as_secs_f32();
        let y = 17. - 15. * (v / max).clamp(0., 1.) as f32;
        // A short round mark keeps an isolated reading visible without implying duration.
        let start = previous
            .filter(|_| !point.gap_before)
            .unwrap_or([x, y + 0.6]);
        shape = shape.segment(start, [x, y], 1.8, rune::LineCap::Round, color);
        previous = Some([x, y]);
    }
    shape
}

fn trend(
    p: &Palette,
    history: &History,
    name: &str,
    max: f64,
    value: fn(&Point) -> Option<f64>,
) -> El {
    let description = format!("{name}, last 2 minutes");
    rune::canvas(trace(history, Color::srgb(p.accent), max, value))
        .w_full()
        .h(19.)
        .radius(3.)
        .fill(Color::srgb(p.alternate))
        .help(&description)
        .label(description)
}

fn system_color(p: &Palette, value: f32) -> u32 {
    match value {
        ..50.0 => p.ok,
        ..90.0 => p.warning,
        _ => p.critical,
    }
}

fn meter(p: &Palette, value: Option<f32>) -> El {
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
                .fill(Color::srgb(system_color(p, v))),
        ),
        None => track,
    }
}

fn meter_line(p: &Palette, usage: Option<f32>) -> El {
    row().w_full().h(19.0).center_y().child(meter(p, usage))
}

fn panel(p: &Palette, name: &str, width: f32, growth: f32, usage: Option<Option<f32>>) -> El {
    let mut heading = row()
        .w_full()
        .h(24.0)
        .center_y()
        .justify_between()
        .child(label(name, p.text));
    if let Some(value) = usage {
        heading = heading.child(small(
            percent(value),
            value.map_or(p.muted, |v| system_color(p, v)),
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
        .h(16.0)
        .gap(5.0)
        .center_y()
        .label(format!("Core {index}: {}", percent(usage)))
        .child(small(name, p.muted).w(width))
        .child(meter(p, usage));
    if columns <= 3 {
        let value = usage.map_or_else(|| "—".into(), |value| format!("{value:.0}%"));
        core = core.child(row().w(36.0).justify_end().child(small(value, p.secondary)));
    }
    core
}

fn core_grid(p: &Palette, cores: &[Option<f32>]) -> El {
    let columns = cores.len().div_ceil(6).max(2);
    let mut grid = col().w_full().gap(1.0);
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

fn capacity(p: &Palette, mut card: El, values: Option<[u64; 3]>) -> El {
    for (i, name) in ["Total", "Used", "Free"].into_iter().enumerate() {
        card = card.child(stat(
            p,
            name,
            values.map_or_else(|| "—".into(), |v| memory(v[i])),
        ));
    }
    card
}

fn system_panel(
    p: &Palette,
    info: &crate::sample::Overview,
    stacked: bool,
    detailed: bool,
    history: &History,
) -> El {
    let (rx, tx) = info
        .rates
        .map_or_else(|| ("—".into(), "—".into()), |(rx, tx)| (rate(rx), rate(tx)));
    let description = format!(
        "Network summary, system-wide. Received {rx}, sent {tx}. Per-process usage unavailable."
    );
    if stacked {
        return row()
            .w_full()
            .h(28.0)
            .center_y()
            .justify_between()
            .px(12.0)
            .radius(8.0)
            .fill(Color::srgb(p.surface))
            .label(description)
            .child(small("System & Network", p.text))
            .child(small(format!("↓ {rx}"), p.secondary))
            .child(small(format!("↑ {tx}"), p.secondary));
    }
    let panel = panel(
        p,
        "System & Network",
        if detailed { 252.0 } else { 196.0 },
        1.0,
        None,
    )
    .label(description)
    .child(stat(p, "↓ Receive", rx));
    let send = stat(p, "↑ Send", tx);
    if !detailed {
        return panel.child(send);
    }
    let peak = history
        .points
        .iter()
        .filter_map(|pt| pt.rx_tx_bytes_per_sec)
        .fold(1.0_f64, |peak, (rx, tx)| peak.max(rx).max(tx));
    let scale = rate(peak);
    let panel = panel
        .child(
            trend(
                p,
                history,
                &format!("Receive, scale 0–{scale}"),
                peak,
                |pt| Some(pt.rx_tx_bytes_per_sec?.0),
            )
            .h(14.),
        )
        .child(send)
        .child(
            trend(p, history, &format!("Send, scale 0–{scale}"), peak, |pt| {
                Some(pt.rx_tx_bytes_per_sec?.1)
            })
            .h(14.),
        );
    let minutes = info.uptime / 60;
    let uptime = format!(
        "{}d {}h {}m",
        minutes / 1440,
        minutes / 60 % 24,
        minutes % 60
    );
    let load = info.load.map_or_else(
        || "—".into(),
        |[a, b, c]| format!("{a:.2} | {b:.2} | {c:.2}"),
    );
    let title = "Load (1/5/15)";
    let load = if load.chars().count() > 21 {
        col()
            .w_full()
            .child(small(title, p.muted))
            .child(row().w_full().justify_end().child(small(load, p.text)))
    } else {
        stat(p, title, load)
    };
    panel.child(stat(p, "Uptime", uptime)).child(load)
}

fn gpu_panel(
    p: &Palette,
    info: &crate::sample::Overview,
    detailed: bool,
    width: f32,
    history: &History,
) -> El {
    let gpu = &info.gpu;
    let wide = width >= 1080.0;
    let min_width = if !detailed {
        116.0
    } else if wide {
        204.0
    } else {
        160.0
    };
    let card = metric_button(
        panel(p, "GPU", min_width, 1.0, Some(gpu.usage)),
        "GPU",
        false,
        "summary",
    )
    .child(trend(p, history, "GPU utilization", 100., |pt| {
        pt.gpu_percent.map(f64::from)
    }));
    if !detailed {
        return card;
    }
    let shared = gpu.shared.map_or_else(|| "—".into(), memory);
    let card = card
        .child(
            small(gpu.model.as_deref().unwrap_or("—"), p.text)
                .w_full()
                .truncate(),
        )
        .child(stat(
            p,
            "Cores",
            gpu.cores.map_or_else(|| "—".into(), |n| n.to_string()),
        ));
    if wide {
        card.child(stat(p, "Shared RAM", shared))
    } else {
        card.child(small("Shared RAM", p.muted))
            .child(small(shared, p.text))
    }
}

fn gpu_chart(p: &Palette, history: &History, tall: bool, empty: bool) -> El {
    let mut chart = row().w_full().h(if tall { 100. } else { 38. });
    if empty {
        return chart
            .center()
            .child(small("No GPU utilization samples", p.muted));
    }
    if tall {
        let scale = col()
            .h_full()
            .justify_between()
            .child(small("100%", p.muted))
            .child(small("50%", p.muted))
            .child(small("0%", p.muted));
        chart = chart.gap(10.).child(scale);
    }
    let line = trend(p, history, "GPU utilization, 0–100%", 100., |pt| {
        pt.gpu_percent.map(f64::from)
    });
    chart.child(line.h_full().shrink().min_w(0.))
}

fn gpu_view(p: &Palette, info: &crate::sample::Overview, history: &History, height: f32) -> El {
    let gpu = &info.gpu;
    let mut min = 100_f32;
    let mut max = 0_f32;
    let mut sum = 0.;
    let mut count = 0;
    for value in history.points.iter().filter_map(|pt| pt.gpu_percent) {
        min = min.min(value);
        max = max.max(value);
        sum += value;
        count += 1;
    }
    let model = gpu.model.as_deref().unwrap_or("—");
    let cores = gpu.cores.map_or_else(|| "—".into(), |n| n.to_string());
    let shared = gpu.shared.map_or_else(|| "—".into(), memory);
    let heading = row()
        .w_full()
        .center_y()
        .gap(14.)
        .child(label("System GPU", p.text))
        .child(
            small(model, p.secondary)
                .grow(1.)
                .shrink()
                .min_w(0.)
                .truncate()
                .help_when_truncated(model),
        )
        .child(small(format!("Cores  {cores}"), p.secondary))
        .child(small(format!("Shared RAM  {shared}"), p.secondary));
    let mut stats = row().w_full().center_y().justify_between();
    for (name, value) in [
        ("Current", gpu.usage),
        ("Min", (count > 0).then_some(min)),
        ("Max", (count > 0).then_some(max)),
        ("Avg", (count > 0).then(|| sum / count as f32)),
    ] {
        stats = stats.child(
            row()
                .gap(6.)
                .child(small(name, p.muted))
                .child(small(percent(value), p.text)),
        );
    }
    let stats = stats.child(small("Last 2 min", p.muted)).help(format!(
        "Min, max and arithmetic mean of {count} available GPU readings"
    ));
    row().w_full().px(16.).pt(8.).child(
        col()
            .key("gpu-view")
            .w_full()
            .px(12.)
            .py(8.)
            .gap(5.)
            .radius(10.)
            .fill(Color::srgb(p.surface))
            .border(1., Color::srgb(p.border))
            .child(heading)
            .child(gpu_chart(p, history, height >= 510., count == 0))
            .child(stats),
    )
}

pub(super) fn summary(
    p: &Palette,
    capture: &crate::Capture,
    width: f32,
    height: f32,
    selected: &str,
    history: &History,
) -> El {
    if selected == "GPU" {
        return gpu_view(p, &capture.overview, history, height);
    }
    let detailed = width >= 1040.0 && height >= 510.0;
    let [cpu_name, _, memory_name, storage_name] = METRICS;
    let card = |name, width, growth, usage| {
        let active = selected == name;
        let mut el = panel(p, name, width, growth, usage);
        if active {
            el = el.border(2.0, Color::srgb(p.selection_edge));
        }
        metric_button(el, name, active, "summary")
    };
    let info = &capture.overview;
    let ram = (capture.total > 0).then(|| capture.used as f32 * 100.0 / capture.total as f32);
    let stacked = width < 700.0;
    let system = system_panel(p, info, stacked, detailed, history);
    let cpu = card(cpu_name, 240.0, 4.0, Some(capture.cpu)).child(trend(
        p,
        history,
        "CPU utilization",
        100.,
        |pt| pt.cpu_percent.map(f64::from),
    ));
    let mut memory_panel = card(memory_name, 160.0, 1.0, Some(ram));
    let strip = row().w_full().px(16.0).pt(10.0).gap(8.0);
    let gpu = gpu_panel(p, info, detailed, width, history);
    if !detailed {
        let cpu = cpu.min_w(116.0);
        let memory = memory_panel.min_w(210.0).child(stat(
            p,
            "Used",
            format!(
                "{:.1} / {:.1} GiB",
                capture.used as f64 / (1 << 30) as f64,
                capture.total as f64 / (1 << 30) as f64
            ),
        ));
        let strip = strip.child(cpu).child(gpu).child(memory);
        return if stacked {
            col()
                .w_full()
                .gap(4.0)
                .child(strip)
                .child(row().w_full().px(16.0).child(system))
        } else {
            strip.child(system)
        };
    }
    let cpu = cpu.child(core_grid(p, &info.cores));
    let storage_pct = info
        .storage
        .map(|(total, free)| (total - free) as f32 * 100.0 / total as f32);
    let mut storage = card(storage_name, 160.0, 1.0, Some(storage_pct));
    memory_panel = capacity(
        p,
        memory_panel.child(trend(
            p,
            history,
            "Used physical memory",
            capture.total as f64,
            |pt| Some(pt.used_bytes as f64),
        )),
        Some([capture.total, capture.used, info.free]),
    );
    storage = capacity(
        p,
        storage.child(meter_line(p, storage_pct)),
        info.storage.map(|(t, f)| [t, t - f, f]),
    );
    strip
        .child(cpu)
        .child(gpu)
        .child(memory_panel.child(stat(p, "Available", memory(info.available))))
        .child(storage)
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
    fn trace_uses_elapsed_time_and_breaks_at_missing_and_paused_samples() {
        let mut history = History::default();
        let draw = |h: &History| trace(h, Color::WHITE, 100., |pt| pt.cpu_percent.map(f64::from));
        assert!(draw(&history).ops.is_empty());
        let start = std::time::Instant::now();
        for (sec, cpu, gap) in [
            (0, Some(0.), false),
            (3, Some(100.), false),
            (8, None, false),
            (18, Some(50.), false),
            (115, Some(25.), true),
            (120, Some(0.), false),
        ] {
            history.push(Point {
                sampled: start + std::time::Duration::from_secs(sec),
                at: UNIX_EPOCH,
                gap_before: gap,
                cpu_percent: cpu,
                gpu_percent: None,
                used_bytes: 0,
                rx_tx_bytes_per_sec: None,
            });
        }
        let shape = draw(&history);
        let segments = shape.ops.iter().map(|op| {
            let rune::shape::Op::Segment { a, b, .. } = op else {
                panic!()
            };
            (a[0], b[0], b[1])
        });
        assert!(segments.eq([
            (0., 0., 17.),
            (0., 3., 2.),
            (18., 18., 9.5),
            (115., 115., 13.25),
            (115., 120., 17.)
        ]));
    }

    #[test]
    fn history_layout() {
        for (width, height, font, count, theme) in [
            (1160., 740., 15, 5, Theme::Midnight),
            (1040., 510., 15, 5, Theme::Wheat),
            (720., 360., 15, 2, Theme::Paper),
            (720., 520., 20, 2, Theme::Graphite),
            (720., 360., 20, 0, Theme::Midnight),
        ] {
            let mut s = State::new();
            s.theme = theme;
            s.font_size = font;
            s.paused = true;
            let mut capture = crate::Capture {
                at: UNIX_EPOCH,
                cpu: Some(50.),
                used: 12 << 30,
                total: 16 << 30,
                rows: vec![],
                overview: crate::sample::Overview {
                    cores: vec![Some(50.); 12],
                    rates: Some((1536., 512.)),
                    ..Default::default()
                },
            };
            capture.overview.gpu.usage = Some(25.);
            let start = std::time::Instant::now();
            for sec in (0..=120).step_by(3) {
                capture.cpu = Some(if sec == 30 || (60..90).contains(&sec) {
                    95.
                } else {
                    50.
                });
                s.history.push(Point::new(
                    start + std::time::Duration::from_secs(sec),
                    &capture,
                    sec == 45,
                ));
            }
            s.capture = Some(capture);
            let mut rt = rune::Runtime::new(s, window, (width, height), rune::Env::new(true, 1.));
            rt.frame(0.);
            rt.frame(3.);
            let elements = rt.elements();
            let graphs = elements.iter().filter(|e| {
                e.label
                    .as_deref()
                    .is_some_and(|s| s.ends_with("last 2 minutes"))
            });
            assert_eq!(graphs.clone().count(), count, "{width}x{height}");
            for graph in graphs {
                let [x, y, w, h] = graph.rect;
                assert!(
                    w >= 80. && x + w <= width * 15. / font as f32 && y + h <= 240.,
                    "{:?}",
                    graph.rect
                );
            }
        }
    }

    fn preview(
        metric: &'static str,
        overview: crate::sample::Overview,
        size: (f32, f32),
        font: u8,
    ) -> rune::Runtime<State> {
        let mut state = State::new();
        state.paused = true;
        state.metric = metric;
        state.font_size = font;
        state.capture = Some(crate::Capture {
            at: std::time::UNIX_EPOCH,
            cpu: None,
            used: 0,
            total: 0,
            rows: vec![],
            overview,
        });
        let mut rt = rune::Runtime::new(state, window, size, rune::Env::new(true, 1.0));
        rt.frame(0.0);
        rt
    }

    #[test]
    fn gpu_shows_shared_bytes_and_keeps_usage_beside_network_at_max_zoom() {
        let mut info = crate::sample::Overview::default();
        info.gpu.shared = Some(2 << 30);
        let wide = preview("CPU", info, (1160.0, 740.0), DEFAULT_SIZE).elements();
        for value in ["GPU", "Cores", "Shared RAM", "2.00 GiB"] {
            assert!(wide.iter().any(|e| e.text.as_deref() == Some(value)));
        }
        let mut info = crate::sample::Overview::default();
        info.gpu.usage = Some(100.0);
        let narrow = preview("CPU", info, (720.0, 520.0), 20).elements();
        for value in ["GPU", "100.0%", "System & Network"] {
            let el = narrow
                .iter()
                .find(|e| e.text.as_deref() == Some(value))
                .unwrap();
            assert!(el.rect[0] + el.rect[2] <= 540.0);
        }
    }

    #[test]
    fn shared_ram_keeps_space_between_label_and_value() {
        for width in [1040., 1080., 1160.] {
            let mut info = crate::sample::Overview::default();
            info.gpu.shared = Some(128 << 30);
            let elements = preview("CPU", info, (width, 510.), DEFAULT_SIZE).elements();
            let rect = |name| {
                elements
                    .iter()
                    .find(|e| e.text.as_deref() == Some(name))
                    .unwrap()
                    .rect
            };
            let [x, y, w, h] = rect("Shared RAM");
            let [a, b, _, _] = rect("128.00 GiB");
            assert!(x + w + 12. <= a || y + h + 3. <= b, "width {width}");
        }
    }

    #[test]
    fn gpu_card_follows_cpu_without_overlap() {
        for (width, height, font) in [
            (1160., 740., 15),
            (1040., 510., 15),
            (720., 360., 15),
            (720., 520., 20),
        ] {
            for metric in ["CPU", "Memory", "Storage"] {
                let elements =
                    preview(metric, Default::default(), (width, height), font).elements();
                let rect = |key| {
                    elements
                        .iter()
                        .find(|e| e.key.as_deref() == Some(key))
                        .unwrap()
                        .rect
                };
                let cpu = rect("summary-CPU");
                let gpu = rect("summary-GPU");
                assert_eq!(cpu[1], gpu[1]);
                assert!(cpu[0] + cpu[2] <= gpu[0]);
                let last = rect("summary-Memory");
                assert!(
                    last[0] + last[2] <= width * f32::from(DEFAULT_SIZE) / f32::from(font) + 1.0
                );
            }
        }
    }

    #[test]
    fn load_values_fit_beside_or_below_the_label() {
        for (values, expected) in [
            ([1.23, 12.34, 12.34], "1.23 | 12.34 | 12.34"),
            ([88.88; 3], "88.88 | 88.88 | 88.88"),
            ([123.45; 3], "123.45 | 123.45 | 123.45"),
        ] {
            let info = crate::sample::Overview {
                load: Some(values),
                ..Default::default()
            };
            let elements = preview("CPU", info, (1040., 510.), DEFAULT_SIZE).elements();
            let rect = |name| {
                elements
                    .iter()
                    .find(|e| e.text.as_deref() == Some(name))
                    .unwrap()
                    .rect
            };
            let [x, y, w, h] = rect("Load (1/5/15)");
            let [a, b, c, _] = rect(expected);
            let [u, _, width, _] = rect("0d 0h 0m");
            assert!(a + c <= 1024.0);
            assert!((a + c - u - width).abs() < 1.0);
            if values[0] < 100.0 {
                assert_eq!(y, b);
                assert!(x + w + 8.0 <= a, "label ends at {}, value at {a}", x + w);
            } else {
                assert!(y + h <= b);
            }
        }
    }

    #[test]
    fn system_network_is_informational_and_shows_frozen_rates() {
        for (rates, expected) in [
            (None, "Received —, sent —"),
            (Some((0.0, 0.0)), "Received 0 B/s, sent 0 B/s"),
            (
                Some((1_610_612_736.0, 1536.0)),
                "Received 1.5 GiB/s, sent 1.5 KiB/s",
            ),
        ] {
            let elements = preview(
                "CPU",
                crate::sample::Overview {
                    rates,
                    ..Default::default()
                },
                (1040., 510.),
                DEFAULT_SIZE,
            )
            .elements();
            assert!(!elements.iter().any(|e| matches!(
                e.key.as_deref(),
                Some("selector-Network" | "summary-Network")
            )));
            let el = elements
                .into_iter()
                .find(|e| {
                    e.label
                        .as_deref()
                        .is_some_and(|s| s.starts_with("Network summary"))
                })
                .unwrap();
            let label = el.label.unwrap();
            assert!(label.contains("system-wide") && label.contains(expected));
            assert!(label.contains("Per-process usage unavailable"));
            assert!(el.rect[0] + el.rect[2] <= 1040.0);
        }
    }

    #[test]
    fn system_usage_thresholds() {
        let p = &MIDNIGHT;
        assert_eq!(
            [0., 50., 75., 90.].map(|v| system_color(p, v)),
            [p.ok, p.warning, p.warning, p.critical]
        );
    }
}
