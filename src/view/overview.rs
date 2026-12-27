use super::*;
use crate::history::{History, Point};

fn trace(
    history: &History,
    color: Color,
    diameter: f32,
    max: f64,
    value: impl Fn(&Point) -> Option<f64>,
) -> rune::Shape {
    let Some(last) = history.points.back().filter(|_| max > 0.) else {
        return rune::Shape::new();
    };
    // Inset the endpoints so the first and newest dots aren't clipped.
    let mut shape = rune::Shape::with_capacity(history.points.len()).view_box(124., 19.);
    for point in &history.points {
        let Some(v) = value(point) else { continue };
        let x = 122. - (last.sampled - point.sampled).as_secs_f32();
        let y = 17. - 15. * (v / max).clamp(0., 1.) as f32;
        shape = shape.segment([x, y], [x, y], diameter, rune::LineCap::Round, color);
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
    chart(
        p,
        name,
        trace(history, Color::srgb(p.accent), 2., max, value),
    )
}

fn chart(p: &Palette, name: &str, dots: rune::Shape) -> El {
    let description = format!("{name}, last 2 minutes");
    rune::canvas(dots)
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
    stat_row(p.muted, name, value, p.text)
}

fn stat_row(label_color: u32, name: &str, value: String, value_color: u32) -> El {
    row()
        .w_full()
        .h(19.0)
        .center_y()
        .justify_between()
        .child(small(name, label_color))
        .child(small(value, value_color))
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

fn core_switch(p: &Palette, meters: bool) -> El {
    let mut switch = row().h(24.).radius(6.).fill(Color::srgb(p.elevated));
    for (name, show_meters) in [("Meters", true), ("History", false)] {
        let active = meters == show_meters;
        switch = switch.child(
            row()
                .key(format!("cores-{name}"))
                .role("button")
                .label(format!("CPU core {name}"))
                .a11y_selected(active)
                .focusable(!active)
                .w(57.)
                .h_full()
                .center()
                .radius(6.)
                .fill(Color::srgb(if active { p.selected } else { p.elevated }))
                .child(small(name, if active { p.text } else { p.muted }))
                .on_press(move |s: &mut State, tx: &mut Tx| {
                    tx.instant();
                    s.core_meters = show_meters;
                }),
        );
    }
    switch
}

fn core_cell(
    p: &Palette,
    index: usize,
    usage: Option<f32>,
    core_type: Option<&crate::sample::Core>,
    columns: usize,
    history: Option<&History>,
) -> El {
    let plot = if let Some(history) = history {
        let dots = trace(history, Color::srgb(p.accent), 1.35, 100., |pt| {
            pt.cores.get(index).copied().flatten().map(f64::from)
        });
        rune::canvas(dots)
            .grow(1.)
            .min_w(0.)
            .h(15.)
            .radius(2.)
            .fill(Color::srgb(p.alternate))
            .label(format!("Core {index} history"))
    } else {
        meter(p, usage)
    };
    let (name, color, description) = if let Some(core) = core_type {
        let (prefix, kind, color) = if core.performance {
            ("P", "Performance", p.performance)
        } else {
            ("E", "Efficiency", p.efficiency)
        };
        (
            format!("{prefix}{}", core.number),
            color,
            format!(
                "{kind} core {} · Logical CPU {index} · Cluster {} · {}",
                core.number,
                core.cluster,
                percent(usage)
            ),
        )
    } else {
        (
            format!("C{index}"),
            p.muted,
            format!("Core {index}: {}", percent(usage)),
        )
    };
    let width = if name.len() == 2 { 17. } else { 25. };
    let mut core = row()
        .grow(1.0)
        .min_w(0.0)
        .h(16.0)
        .gap(3.0)
        .center_y()
        .help(&description)
        .label(description)
        .child(small(name, color).w(width))
        .child(plot);
    if columns == 2 || (columns == 3 && history.is_none()) {
        let value = usage.map_or_else(|| "—".into(), |value| format!("{value:.0}%"));
        core = core.child(row().w(36.0).justify_end().child(small(value, p.secondary)));
    }
    core
}

fn core_grid(p: &Palette, info: &crate::sample::Overview, history: Option<&History>) -> El {
    let cores = &info.cores;
    let columns = cores.len().div_ceil(6).clamp(2, 5);
    let mut grid = col().w_full().gap(1.0);
    for (i, chunk) in cores.chunks(columns).enumerate() {
        let mut line = row().w_full().gap(if columns > 2 { 4. } else { 10. });
        for (j, &usage) in chunk.iter().enumerate() {
            let index = i * columns + j;
            line = line.child(core_cell(
                p,
                index,
                usage,
                info.topology.get(index),
                columns,
                history,
            ));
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

fn network_dots(p: &Palette, history: &History, peak: f64) -> rune::Shape {
    let mut dots = rune::Shape::with_capacity(history.points.len() * 2).view_box(124., 32.);
    let Some(last) = history.points.back() else {
        return dots;
    };
    for point in &history.points {
        let Some((rx, tx)) = point.rx_tx_bytes_per_sec else {
            continue;
        };
        let x = 122. - (last.sampled - point.sampled).as_secs_f32();
        // Leave a dot radius on either side of zero, including when both rates are idle.
        for (y, color) in [
            (14. - 12. * (rx / peak) as f32, p.receive),
            (18. + 12. * (tx / peak) as f32, p.send),
        ] {
            dots = dots.segment(
                [x, y],
                [x, y],
                2.4,
                rune::LineCap::Round,
                Color::srgb(color),
            );
        }
    }
    dots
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
    .child(stat_row(p.receive, "↓ Receive", rx, p.text))
    .child(stat_row(p.send, "↑ Send", tx, p.text));
    if !detailed {
        return panel;
    }
    let peak = history
        .points
        .iter()
        .filter_map(|pt| pt.rx_tx_bytes_per_sec)
        .fold(1.0_f64, |peak, (rx, tx)| peak.max(rx).max(tx));
    let legend = format!("Receive above, Send below, shared scale 0–{}", rate(peak));
    let panel = panel.child(chart(p, &legend, network_dots(p, history, peak)).h(32.));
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
    let card = panel(p, "GPU", min_width, 1.0, Some(gpu.usage))
        .key("summary-GPU")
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
    state: &State,
) -> El {
    let selected = state.metric;
    let history = &state.history;
    if selected == "GPU" {
        return gpu_view(p, &capture.overview, history, height);
    }
    let detailed = width >= 1040.0 && height >= 510.0;
    let [cpu_name, memory_name, storage_name] = METRICS;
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
        let strip = strip.child(cpu).child(memory).child(gpu);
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
    let plots = (!state.core_meters).then_some(history);
    let cpu = col()
        .min_w(240.)
        .grow(4.)
        .child(cpu.w_full().child(core_grid(p, info, plots)))
        .child(core_switch(p, state.core_meters).pin(Some(55.), Some(9.), None, None));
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
        .child(memory_panel.child(stat(p, "Available", memory(info.available))))
        .child(storage)
        .child(gpu)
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
    fn dots_use_elapsed_time_and_skip_missing_samples() {
        let mut history = History::default();
        let draw = |h: &History| {
            trace(h, Color::WHITE, 2., 100., |pt| {
                pt.cpu_percent.map(f64::from)
            })
        };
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
                cores: Box::default(),
                gpu_percent: None,
                used_bytes: 0,
                rx_tx_bytes_per_sec: None,
            });
        }
        let shape = draw(&history);
        let dots = shape.ops.iter().map(|op| {
            let rune::shape::Op::Segment {
                a,
                b,
                cap: rune::LineCap::Round,
                ..
            } = op
            else {
                panic!()
            };
            assert_eq!(a, b);
            *a
        });
        assert!(dots.eq([[2., 17.], [5., 2.], [20., 9.5], [117., 13.25], [122., 17.]]));
    }

    #[test]
    fn network_rates_share_one_scale_and_keep_equal_values_visible() {
        let mut history = History::default();
        let mut capture = crate::Capture {
            at: UNIX_EPOCH,
            cpu: None,
            used: 0,
            total: 0,
            rows: vec![],
            overview: Default::default(),
        };
        let start = std::time::Instant::now();
        for (i, rates) in [None, Some((0., 0.)), Some((100., 50.))]
            .into_iter()
            .enumerate()
        {
            capture.overview.rates = rates;
            history.push(Point::new(
                start + std::time::Duration::from_secs(i as u64 * 3),
                &capture,
                false,
            ));
        }
        let dots = network_dots(&MIDNIGHT, &history, 100.);
        let mut segments = dots.ops.iter().map(|op| {
            let rune::shape::Op::Segment { a, b, .. } = op else {
                panic!()
            };
            (*a, *b)
        });
        for xy in [[119., 14.], [119., 18.], [122., 2.], [122., 24.]] {
            assert_eq!(segments.next(), Some((xy, xy)));
        }
        assert!(segments.next().is_none());
    }

    #[test]
    fn labels_keep_logical_cpu_identity_in_both_modes() {
        use crate::sample::Core;
        for meters in [false, true] {
            let mut s = State::new();
            s.core_meters = meters;
            s.capture = Some(crate::Capture {
                at: UNIX_EPOCH,
                cpu: None,
                used: 0,
                total: 0,
                rows: vec![],
                overview: crate::sample::Overview {
                    cores: vec![Some(42.), None],
                    topology: &[
                        Core {
                            performance: true,
                            number: 0,
                            cluster: 2,
                        },
                        Core {
                            performance: false,
                            number: 0,
                            cluster: 0,
                        },
                    ],
                    ..Default::default()
                },
            });
            let mut rt = rune::Runtime::new(s, window, (1160., 740.), rune::Env::new(true, 1.));
            rt.frame(0.);
            let elements = rt.elements();
            for name in ["P0", "E0"] {
                assert!(elements.iter().any(|e| e.text.as_deref() == Some(name)));
            }
            for label in [
                "Performance core 0 · Logical CPU 0 · Cluster 2 · 42.0%",
                "Efficiency core 0 · Logical CPU 1 · Cluster 0 · —",
            ] {
                assert!(elements.iter().any(|e| e.label.as_deref() == Some(label)));
            }
        }
    }

    #[test]
    fn core_charts_and_switch_fit_the_detailed_card() {
        for n in [8, 10, 12, 16, 24, 32] {
            let info = crate::sample::Overview {
                cores: vec![Some(100.); n],
                ..Default::default()
            };
            let elements = preview("CPU", info, (1040., 510.), DEFAULT_SIZE).elements();
            let rect = |name| {
                elements
                    .iter()
                    .find(|e| e.key.as_deref() == Some(name))
                    .unwrap()
                    .rect
            };
            let [x, y, w, h] = rect("summary-CPU");
            let [sx, sy, sw, sh] = rect("cores-History");
            assert!(sx + sw + 60. <= x + w && sy >= y && sy + sh <= y + 34.);
            let plots = elements
                .iter()
                .filter(|e| e.label.as_deref().is_some_and(|s| s.ends_with(" history")));
            assert_eq!(plots.clone().count(), n);
            for plot in plots {
                let [a, b, pw, ph] = plot.rect;
                assert!(
                    pw >= 10. && a >= x && a + pw <= x + w && b + ph <= y + h,
                    "{n}: {:?} in {:?}",
                    plot.rect,
                    rect("summary-CPU")
                );
            }
        }
    }

    #[test]
    fn history_layout() {
        for (width, height, font, count, theme) in [
            (1160., 740., 15, 4, Theme::Midnight),
            (1040., 510., 15, 4, Theme::Wheat),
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
            assert_eq!(
                elements
                    .iter()
                    .any(|e| e.key.as_deref() == Some("cores-History")),
                count == 4
            );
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
    fn gpu_follows_the_last_process_card_without_overlap() {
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
                let last = if width >= 1040. {
                    rect("summary-Storage")
                } else {
                    rect("summary-Memory")
                };
                let gpu = rect("summary-GPU");
                assert_eq!(last[1], gpu[1]);
                assert!(last[0] + last[2] <= gpu[0]);
                assert!(gpu[0] + gpu[2] <= width * f32::from(DEFAULT_SIZE) / f32::from(font) + 1.0);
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
