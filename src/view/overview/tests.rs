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
fn cpu_history_spacing() {
    for width in [1040., 1160., 1440., 1920.] {
        let info = crate::sample::Overview {
            cores: vec![Some(50.); 10],
            ..Default::default()
        };
        let elements = preview("CPU", info, (width, 740.), DEFAULT_SIZE).elements();
        for name in ["CPU utilization, last 2 minutes", "Core 0 history"] {
            let plot = elements
                .iter()
                .find(|e| e.label.as_deref() == Some(name))
                .unwrap();
            let spacing = plot.rect[2] * 3. / 124.;
            let range = if name.starts_with("CPU") {
                5.0..=8.0
            } else {
                1.0..=2.5
            };
            assert!(
                range.contains(&spacing),
                "{width}: {name} spacing {spacing}"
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
            let elements = preview(metric, Default::default(), (width, height), font).elements();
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
