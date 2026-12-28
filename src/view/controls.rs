use super::*;
use rune::text_input;
use rune::tok::Family;

fn metric_selector(p: &Palette, s: &State, available: f32) -> El {
    let tab_base = || row().center().h(26.0).px(8.0).radius(6.0);
    let mut views = row().center_y().grow(1.0);
    if available >= 760.0 {
        for name in METRICS {
            let active = s.metric == name;
            let tab = tab_base()
                .fill(Color::srgb(if active { p.selected } else { p.surface }))
                .child(small(name, if active { p.text } else { p.muted }));
            views = views.child(metric_button(tab, name, active, "selector"));
        }
    } else {
        views = views.child(
            tab_base()
                .key("cycle-metric")
                .role("button")
                .label(format!("{} selected. Cycle metric", s.metric))
                .focusable(true)
                .fill(Color::srgb(p.selected))
                .child(small(format!("{} ↻", s.metric), p.text))
                .on_press(|s: &mut State, tx: &mut Tx| {
                    let i = METRICS.iter().position(|&m| m == s.metric).unwrap();
                    s.select_metric(METRICS[(i + 1) % METRICS.len()], tx);
                }),
        );
    }
    views
}

fn button(p: &Palette, fill: u32) -> El {
    row()
        .role("button")
        .focusable(true)
        .center()
        .h(30.0)
        .radius(7.0)
        .fill(Color::srgb(fill))
        .hover(Color::srgb(p.hover))
}

pub(super) fn titlebar(p: &Palette, s: &State, inset: f32, width: f32) -> El {
    let (status, color) = if s.error.is_some() {
        let status = if s.capture.is_some() {
            "Stale"
        } else {
            "Unavailable"
        };
        (status, p.warning)
    } else if s.paused {
        ("Paused", p.muted)
    } else if s.capture.is_none() {
        ("Loading…", p.muted)
    } else {
        ("Live", p.ok)
    };
    let action = if s.paused { "Resume" } else { "Pause" };
    let available = width - inset;
    let mut bar = row()
        .key("titlebar")
        .w_full()
        .h(TITLE_HEIGHT)
        .center_y()
        .window_drag()
        .pl(inset + 12.0)
        .pr(12.0)
        .gap(7.0)
        .fill(Color::srgb(p.surface))
        .border_sides([0.0, 0.0, 1.0, 0.0], Color::srgb(p.border));
    if available >= 575.0 {
        bar = bar
            .child(
                row()
                    .key("project-link")
                    .href("https://github.com/vectorian-rs/rtipp")
                    .label("rtipp on GitHub")
                    .help("Open rtipp on GitHub ↗")
                    .focusable(true)
                    .center()
                    .h(34.)
                    .px(5.)
                    .radius(6.)
                    .hover(Color::srgb(p.hover))
                    .child(
                        text("rtipp")
                            .font(TextStyle::new(21., 700.).family(Family::Named("Menlo")))
                            .color(Color::srgb(p.text)),
                    ),
            )
            .child(
                row()
                    .key("title-divider")
                    .w(1.)
                    .h(21.)
                    .fill(Color::srgb(p.border)),
            );
    }
    bar = bar.child(metric_selector(p, s, available));
    if available >= 830.0 {
        bar = bar.child(
            text("— FPS")
                .live_text(&s.fps.label)
                .key("fps")
                .w(57.)
                .font(TextStyle::new(12., 450.).features("'tnum' 1"))
                .color(Color::srgb(p.muted))
                .help("Presented frames per second while scrolling. Last shows the most recent rate at rest."),
        );
    }
    bar.child(row().w(7.0).h(7.0).radius(3.5).fill(Color::srgb(color)))
        .child(label(status, p.secondary))
        .child(
            button(p, p.elevated)
                .key("interval")
                .label(format!(
                    "Refresh display every {} seconds. Sample every second. Cycle interval",
                    s.interval_secs
                ))
                .w(60.0)
                .child(small(format!("{}s ↻", s.interval_secs), p.accent))
                .on_press(State::cycle_interval),
        )
        .child(theme::switcher(p, s.theme, available < 1030.0))
        .child(
            button(p, p.elevated)
                .key("pause")
                .label(action)
                .w(74.0)
                .child(label(action, p.accent))
                .on_press(State::toggle),
        )
}

fn toggle(p: &Palette, title: &'static str, label: &str, enabled: bool) -> El {
    button(p, if enabled { p.selected } else { p.elevated })
        .key(format!("show-{title}"))
        .label(format!("{} {label}", if enabled { "Hide" } else { "Show" }))
        .px(9.0)
        .gap(5.0)
        .child(small(
            if enabled { "✓" } else { "+" },
            if enabled { p.selection_edge } else { p.accent },
        ))
        .child(small(title, p.secondary))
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

pub(super) fn toolbar(p: &Palette, state: &State, width: f32) -> El {
    let mut tools = row()
        .w_full()
        .px(16.0)
        .h(56.0)
        .gap(12.0)
        .center_y()
        .child(search_field(p, state, width));
    if state.metric == "CPU" {
        let mut switch = row()
            .h(30.0)
            .center_y()
            .radius(7.0)
            .fill(Color::srgb(p.elevated));
        for (name, tree) in [("List", false), ("Tree", true)] {
            let active = state.tree.enabled == tree;
            switch = switch.child(
                row()
                    .key(format!("mode-{name}"))
                    .role("button")
                    .label(format!("Process {name}"))
                    .a11y_selected(active)
                    .focusable(!active)
                    .h_full()
                    .w(48.0)
                    .center()
                    .radius(7.0)
                    .fill(Color::srgb(if active { p.selected } else { p.elevated }))
                    .child(small(name, if active { p.text } else { p.muted }))
                    .on_press(move |s: &mut State, tx: &mut Tx| {
                        if s.tree.enabled == tree {
                            return;
                        }
                        tx.instant();
                        s.tree.enabled = tree;
                        s.reorder();
                        if let Some((pid, _)) = s.selected {
                            tx.scroll_into_view(format!("pid-{pid}"));
                        }
                        tx.focus(TABLE, true);
                    }),
            );
        }
        tools = tools.child(switch);
    }
    tools = tools
        .child(
            toggle(p, "Parent PID", "Parent PID column", state.show_parent)
                .on_press(|s: &mut State| s.toggle_column(Parent)),
        )
        .child(
            toggle(p, "Full path", "Full path column", state.show_path)
                .on_press(|s: &mut State| s.toggle_column(Path)),
        )
        .child(row().grow(1.0));
    if let Some(capture) = &state.capture
        && (state.metric != "CPU" || width >= 680.0)
    {
        let count = capture.rows.len();
        let context = match state.metric {
            "GPU" if width < 800. => "CPU and RAM only".into(),
            "GPU" => format!("{count} processes · CPU and RAM only"),
            _ => format!("{count} processes"),
        };
        tools = tools.child(label(context, p.secondary));
        if width >= 930.0 && (state.metric != "CPU" || width >= 1010.0) {
            let time = capture
                .at
                .duration_since(UNIX_EPOCH)
                .map_or_else(|_| "—".into(), |d| duration(d.as_secs() % 86400));
            tools = tools.child(small(format!("Updated {time} UTC"), p.muted));
        }
    }
    tools
}
