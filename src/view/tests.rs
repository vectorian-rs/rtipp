use super::*;
use crate::Capture;

#[test]
fn interval_cycles_without_resuming_or_resetting_the_sampler() {
    let mut s = state();
    let (tx, rx) = std::sync::mpsc::channel();
    s.control = Some(tx);
    assert_eq!(s.interval_secs, 3);
    for (paused, seconds) in [(false, 5), (true, 10), (true, 3)] {
        s.paused = paused;
        s.cycle_interval();
        assert_eq!(s.paused, paused);
        assert_eq!(s.interval_secs, seconds);
        assert!(matches!(rx.try_recv(), Ok(crate::Command::Interval(d)) if d.as_secs() == seconds));
        assert!(rx.try_recv().is_err());
        assert_eq!(s.generation, 0);
    }
}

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

pub(super) fn capture(tick: u64) -> Capture {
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
        status: "Running",
        ..Default::default()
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

fn family() -> State {
    let mut c = capture(0);
    c.rows[1].parent = 320;
    c.rows[2].parent = 321;
    c.rows[3].parent = 320;
    let mut s = State::new();
    s.apply((0, Ok(c)));
    s
}

#[test]
fn tree_sorts_siblings_and_detaches_pins() {
    let mut s = family();
    s.tree.enabled = true;
    let rows = &mut s.capture.as_mut().unwrap().rows;
    rows[0].parent = 321;
    rows[1].parent = 1;
    rows[3].parent = 321;
    s.reorder();
    assert_eq!(s.order, [1, 2, 3, 0]);
    s.capture.as_mut().unwrap().rows[3].cpu = Some(0.0);
    s.sort(Cpu);
    assert_eq!(s.order, [1, 3, 2, 0]);
    s.sort(Name);
    assert_eq!(s.order, [1, 2, 3, 0]);
    s.sort(Name);
    assert_eq!(s.order, [1, 0, 3, 2]);
    s.toggle_branch(0);
    s.toggle_pin((322, 123));
    s.toggle_pin((320, 123));
    assert_eq!(s.order, [0, 2, 1]);
    assert!(s.tree.visible.iter().all(|n| n.depth == 0));
    s.toggle_branch(2);
    assert_eq!(s.order, [0, 2, 1, 3]);
}

#[test]
fn tree_refresh_and_search_reveal_the_selected_branch() {
    let mut s = family();
    s.tree.enabled = true;
    s.reorder();
    s.toggle_branch(0);
    let mut next = family().capture.unwrap();
    next.rows.reverse();
    s.apply((0, Ok(next)));
    assert_eq!(s.order, [3]);
    s.query.replace_text("Café");
    s.reorder();
    assert_eq!(s.order, [1]);
    assert!(s.tree.visible.is_empty());
    s.select(Some((322, Some(123))));
    s.query.replace_text("");
    filter(&mut s, &mut Tx::default());
    assert_eq!(s.order, [3, 0, 2, 1]);
    assert_eq!(s.selection_index(), Some(3));
    let mut next = family().capture.unwrap();
    next.rows[2].parent = 323;
    s.apply((0, Ok(next)));
    assert_eq!(s.order, [0, 3, 2, 1]);
    assert_eq!(s.selection_index(), Some(2));
    assert_eq!(s.tree.visible[2].parent, Some(1));
}

#[test]
fn tree_forgets_unknown_and_reused_identities() {
    let mut s = family();
    s.tree.enabled = true;
    s.reorder();
    s.toggle_branch(2);
    assert_eq!(s.order, [0, 3, 1]);
    s.toggle_branch(0);
    let mut next = family().capture.unwrap();
    next.rows[0].start = Some(122);
    s.apply((0, Ok(next)));
    assert_eq!(s.order, [0, 3, 1, 2]);
}

#[test]
fn tree_detaches_cycles_orphans_self_and_newer_parents() {
    let mut s = family();
    s.tree.enabled = true;
    let rows = &mut s.capture.as_mut().unwrap().rows;
    rows[0].parent = 322;
    s.reorder();
    assert_eq!(s.order, [2, 1, 0, 3]);
    assert_eq!(
        s.tree.visible.iter().map(|n| n.depth).collect::<Vec<_>>(),
        [0, 0, 0, 1]
    );
    let rows = &mut s.capture.as_mut().unwrap().rows;
    rows[0].parent = 320;
    rows[1].parent = 998;
    rows[2].parent = 999;
    rows[3].start = Some(122);
    s.reorder();
    assert_eq!(s.order, [2, 3, 1, 0]);
    assert!(s.tree.visible.iter().all(|n| n.parent.is_none()));
}

fn click(rt: &mut rune::Runtime<State>, key: &str) {
    let [x, y, w, h] = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(key))
        .unwrap()
        .rect;
    rt.pointer_down(x + w / 2., y + h / 2.);
    rt.pointer_up(x + w / 2., y + h / 2.);
    rt.frame(1. / 60.);
}

#[test]
fn virtual_rows_settle_after_large_jumps_and_keep_selection_on_sort() {
    let mut c = capture(0);
    c.rows = (0..2000)
        .map(|pid| Row {
            pid,
            name: format!("Worker {pid}"),
            cpu: Some(pid as f32 / 20.),
            start: Some(123),
            ..Default::default()
        })
        .collect();
    let mut s = State::new();
    s.apply((0, Ok(c)));
    let mut rt = rune::Runtime::new(s, window, (1160., 740.), rune::Env::new(true, 2.));
    rt.frame(0.);
    for index in [1000, 1980, 20, 1000] {
        rt.update(|_, tx| tx.scroll_to_instant(TABLE, 0., index as f32 * table::HEIGHT));
        for _ in 0..30 {
            if !rt.frame(1. / 120.) && rt.wake_deadline().is_none() {
                break;
            }
        }
        assert!(!rt.frame(1. / 120.));
        assert_eq!(rt.wake_deadline(), None);
        let elements = rt.elements();
        let [_, top, _, height] = elements
            .iter()
            .find(|e| e.key.as_deref() == Some(TABLE))
            .unwrap()
            .rect;
        for i in 0..(height / table::HEIGHT).floor() as usize {
            let key = format!("pid-{}", rt.state.at(index + i).pid);
            let row = elements
                .iter()
                .find(|e| e.key.as_deref() == Some(&key))
                .unwrap();
            assert!((row.rect[1] - top - i as f32 * table::HEIGHT).abs() < 1.);
        }
    }
    let pid = rt.state.at(1002).pid;
    click(&mut rt, &format!("pid-{pid}"));
    assert_eq!(rt.state.selected, Some((pid, Some(123))));
    rt.update(|s, _| {
        s.descending = !s.descending;
        s.reorder();
    });
    rt.frame(1. / 120.);
    assert_eq!(rt.state.at(rt.state.selection_index().unwrap()).pid, pid);
}

#[test]
fn search_clicks_move_the_caret_within_the_query() {
    let mut s = state();
    s.query.replace_text("WWWWWWWWWWWWWWWWWWWW");
    let mut rt = rune::Runtime::new(s, window, (1160., 740.), rune::Env::new(true, 1.));
    rt.frame(0.);
    let [x, y, _, h] = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(SEARCH))
        .unwrap()
        .rect;
    let positions = [15., 65., 120.].map(|dx| {
        rt.pointer_down(x + dx, y + h / 2.);
        rt.pointer_up(x + dx, y + h / 2.);
        rt.frame(0.8);
        rt.state.query.focus
    });
    assert!(positions.windows(2).all(|p| p[0] < p[1]), "{positions:?}");
}

#[test]
fn pinned_name_marks_only_the_visible_label() {
    for tree in [false, true] {
        for pinned in [false, true] {
            let mut s = family();
            s.capture.as_mut().unwrap().rows[0].name = "★ Café".into();
            s.tree.enabled = tree;
            if pinned {
                s.toggle_pin((320, 123));
            } else {
                s.reorder();
            }
            let mut rt = rune::Runtime::new(s, window, (1160., 740.), rune::Env::new(true, 1.));
            rt.frame(0.);
            let elements = rt.elements();
            let visible = if pinned { "★ ★ Café" } else { "★ Café" };
            assert!(elements.iter().any(|e| e.text.as_deref() == Some(visible)));
            let row = elements
                .iter()
                .find(|e| e.key.as_deref() == Some("pid-320"))
                .unwrap();
            let level = if tree { ", level 1, expanded" } else { "" };
            let pin = if pinned { ", pinned" } else { "" };
            let expected = format!(
                "★ Café{level}, PID 320, status Running, CPU unavailable, CPU time unavailable, threads unavailable, resident memory 0 KiB, runtime unavailable{pin}"
            );
            assert_eq!(row.accessible_name.as_deref(), Some(expected.as_str()));
            if tree {
                let branch = elements
                    .iter()
                    .find(|e| e.key.as_deref() == Some("branch-320"))
                    .unwrap();
                assert_eq!(branch.accessible_name.as_deref(), Some("Collapse ★ Café"));
            }
        }
    }
}

#[test]
fn tree_keys_and_disclosures() {
    let mut rt = rune::Runtime::new(family(), window, (1160.0, 740.0), rune::Env::new(true, 1.0));
    rt.frame(0.0);
    assert_eq!(rt.state.order, [2, 3, 1, 0]);
    click(&mut rt, SEARCH);
    for key in [Key::Tab, Key::Enter] {
        rt.key(KeyEvent {
            key,
            mods: Default::default(),
        });
        rt.frame(1. / 60.);
    }
    assert_eq!(rt.state.order, [0, 3, 1, 2]);
    for (key, pid, len) in [
        (Key::Down, 320, 4),
        (Key::Left, 320, 1),
        (Key::Right, 320, 4),
        (Key::Right, 323, 4),
        (Key::Left, 320, 4),
        (Key::Down, 323, 4),
        (Key::Down, 321, 4),
        (Key::Right, 322, 4),
    ] {
        rt.key(KeyEvent {
            key,
            mods: Default::default(),
        });
        rt.frame(1. / 60.);
        assert_eq!(rt.state.selected.unwrap().0, pid);
        assert_eq!(rt.state.order.len(), len);
    }
    rt.settle_all();
    rt.frame(0.0);
    click(&mut rt, "branch-320");
    let parent = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("pid-320"))
        .unwrap();
    assert_eq!(
        parent.accessible_name.as_deref(),
        Some(
            "Studio, level 1, collapsed, PID 320, status Running, CPU unavailable, CPU time unavailable, threads unavailable, resident memory 0 KiB, runtime unavailable"
        )
    );
    assert_eq!(rt.state.selected, Some((320, Some(123))));
    assert_eq!(rt.state.order, [0]);
    click(&mut rt, "selector-Memory");
    assert!(
        !rt.elements()
            .iter()
            .any(|e| e.key.as_deref() == Some("mode-Tree"))
    );
    assert_eq!(rt.state.order.len(), 4);
    click(&mut rt, "selector-CPU");
    assert_eq!(rt.state.order, [0]);
    click(&mut rt, "mode-List");
    assert_eq!(rt.state.order, [2, 3, 1, 0]);
}

#[test]
fn gpu_view_shows_system_samples_and_separate_process_context() {
    for (size, font, theme) in [
        ((1160., 740.), 15, Theme::Midnight),
        ((930., 510.), 15, Theme::Wheat),
        ((720., 360.), 15, Theme::Paper),
        ((720., 360.), 20, Theme::Graphite),
    ] {
        let mut s = state();
        s.font_size = font;
        s.theme = theme;
        s.paused = true;
        s.select_metric("GPU", &mut Tx::default());
        assert!(
            s.columns()
                .map(|c| c.0)
                .eq([Name, Pid, Status, Cpu, Memory, Runtime])
        );
        let capture = s.capture.as_mut().unwrap();
        capture.overview.gpu.model = Some("Example Silicon Max".into());
        capture.overview.gpu.cores = Some(32);
        capture.overview.gpu.shared = Some(2 << 30);
        let start = std::time::Instant::now();
        for (sec, value) in [(0, Some(0.)), (3, None), (12, Some(100.)), (22, Some(20.))] {
            capture.overview.gpu.usage = value;
            s.history.record(
                start + std::time::Duration::from_secs(sec),
                capture,
                sec == 12,
            );
        }
        let mut rt = rune::Runtime::new(s, window, size, rune::Env::new(true, 1.));
        rt.frame(0.);
        let elements = rt.elements();
        let width = size.0 * f32::from(DEFAULT_SIZE) / f32::from(font);
        for text in [
            "Example Silicon Max",
            "Cores  32",
            "Shared RAM  2.00 GiB",
            "20.0%",
            "0.0%",
            "100.0%",
            "40.0%",
            "History",
        ] {
            let [x, _, w, _] = elements
                .iter()
                .find(|e| e.text.as_deref() == Some(text))
                .unwrap_or_else(|| panic!("{text} at {width}"))
                .rect;
            assert!(x >= 0. && x + w <= width, "{text} at {width}");
        }
        let chart = elements
            .iter()
            .find(|e| {
                e.label
                    .as_deref()
                    .is_some_and(|s| s.starts_with("GPU utilization"))
            })
            .unwrap();
        let [x, _, w, h] = chart.rect;
        assert!(
            w >= width - 116. && x + w <= width && h > 19.,
            "{:?}",
            chart.rect
        );
        let table = elements
            .iter()
            .find(|e| e.key.as_deref() == Some(TABLE))
            .unwrap();
        assert!(table.rect[3] >= 20., "{width}: {:?}", table.rect);
    }
}

#[test]
fn fps_fits_without_moving_titlebar_controls() {
    for width in [720., 920., 1160.] {
        let mut rt = rune::Runtime::new(state(), window, (width, 740.), rune::Env::new(true, 1.));
        let mut interval = None;
        for expected in ["— FPS", "120 FPS", "Last 120", "60 FPS"] {
            rt.state.fps.label.set(expected);
            rt.frame(0.);
            let elements = rt.elements();
            let find = |key| elements.iter().find(|e| e.key.as_deref() == Some(key));
            let [x, _, w, _] = find("pause").unwrap().rect;
            assert!(x + w <= width);
            let button = find("interval").unwrap().rect;
            assert_eq!(*interval.get_or_insert(button), button);
            if width == 720. {
                assert!(find("fps").is_none());
            } else {
                let label = find("fps").unwrap();
                assert_eq!(label.text.as_deref(), Some(expected));
                assert!(label.rect[0] + label.rect[2] < button[0]);
            }
        }
    }
}

#[test]
fn project_link_is_separate_from_the_cpu_selector() {
    let mut rt = rune::Runtime::new(state(), window, (1160., 740.), rune::Env::new(true, 1.));
    rt.frame(0.);
    let elements = rt.elements();
    let rect = |key| {
        elements
            .iter()
            .find(|e| e.key.as_deref() == Some(key))
            .unwrap()
            .rect
    };
    let [x, _, w, _] = rect("project-link");
    assert!(x + w + 12. <= rect("selector-CPU")[0]);
    assert!(rt.take_url_requests().is_empty());
    click(&mut rt, "project-link");
    assert_eq!(
        rt.take_url_requests(),
        ["https://github.com/vectorian-rs/rtipp"]
    );
}

#[test]
fn core_switch_only_changes_the_frozen_cpu_card() {
    let mut s = family();
    s.capture.as_mut().unwrap().overview.cores = vec![Some(75.); 10];
    s.toggle();
    s.select(Some((322, Some(123))));
    let mut rt = rune::Runtime::new(s, window, (1040., 510.), rune::Env::new(true, 1.));
    rt.frame(0.);
    click(&mut rt, "mode-Tree");
    click(&mut rt, "summary-Memory");
    let order = rt.state.order.clone();
    for (button, meters) in [("cores-Meters", true), ("cores-History", false)] {
        assert_ne!(rt.state.core_meters, meters);
        click(&mut rt, button);
        assert_eq!(rt.state.core_meters, meters);
        assert_eq!(rt.state.metric, "Memory");
        assert_eq!(rt.state.selected, Some((322, Some(123))));
        assert_eq!(rt.state.order, order);
        assert!(rt.state.tree.enabled && rt.state.paused);
        let plots = rt
            .elements()
            .into_iter()
            .filter(|e| e.label.as_deref() == Some("Core 0 history"))
            .count();
        assert_eq!(plots, usize::from(!meters));
    }
    click(&mut rt, "summary-CPU");
    assert_eq!(rt.state.metric, "CPU");
}

#[test]
fn selector_and_summary_share_selection() {
    let mut rt = rune::Runtime::new(state(), window, (1160.0, 740.0), rune::Env::new(true, 1.0));
    rt.frame(0.0);
    assert!(
        rt.elements()
            .iter()
            .all(|e| e.key.as_deref() != Some("selector-GPU"))
    );
    click(&mut rt, "summary-GPU");
    assert_eq!(rt.state.metric, "CPU");
    for source in ["summary", "selector", "cycle-metric"] {
        let compact = source == "cycle-metric";
        if compact {
            rt = rune::Runtime::new(state(), window, (720.0, 480.0), rune::Env::new(true, 1.0));
            rt.frame(0.0);
        }
        for name in ["Memory", "Storage", "CPU"] {
            let key = if compact {
                source.to_string()
            } else {
                format!("{source}-{name}")
            };
            click(&mut rt, &key);
            assert_eq!(rt.state.metric, name, "{key}");
            assert!(rt.state.descending);
            match name {
                "Memory" => assert_eq!(rt.state.order, [0, 1, 2, 3]),
                "Storage" => assert!(rt.state.column == ReadRate),
                _ => assert_eq!(rt.state.order, [2, 3, 1, 0]),
            }
        }
    }
}

#[test]
fn compact_keyboard_switch_preserves_frozen_selection_and_preferences() {
    let mut s = state();
    s.toggle();
    s.font_size = 20;
    s.toggle_column(Parent);
    s.toggle_column(Path);
    s.select(Some((322, Some(123))));
    s.toggle_pin((322, 123));
    s.query.replace_text("é");
    s.reorder();
    let mut rt = rune::Runtime::new(s, window, (720.0, 360.0), rune::Env::new(true, 1.0));
    rt.frame(0.0);
    for key in [Key::Tab, Key::Enter, Key::Enter] {
        rt.key(KeyEvent {
            key,
            mods: Default::default(),
        });
        rt.frame(1.0 / 60.0);
    }
    let s = &rt.state;
    assert_eq!(s.metric, "Storage");
    assert!(s.column == ReadRate && s.descending);
    assert!(s.columns().map(|c| c.0).eq([
        Name,
        Pid,
        Parent,
        Status,
        ReadRate,
        WriteRate,
        BytesRead,
        BytesWritten,
        Path
    ]));
    assert!(s.paused && s.show_parent && s.show_path);
    assert_eq!(s.query.text, "é");
    assert_eq!(s.order, [2]);
    assert_eq!(s.selected, Some((322, Some(123))));
    assert!(s.pins.contains(&(322, 123)));
    assert_eq!(s.capture.as_ref().unwrap().at, UNIX_EPOCH);
}

#[test]
fn switch_resets_sort_but_reselection_and_refresh_do_not() {
    let mut s = state();
    let mut tx = Tx::default();
    assert!(
        s.columns()
            .map(|c| c.0)
            .eq([Name, Pid, Status, Cpu, CpuTime, Threads, Memory, Runtime])
    );
    s.sort(Memory);
    s.select_metric("Memory", &mut tx);
    assert!(
        s.columns()
            .map(|c| c.0)
            .eq([Name, Pid, Status, Memory, MemoryPercent, Cpu, Runtime])
    );
    assert!(s.column == Memory && s.descending);
    s.sort(MemoryPercent);
    let mut next = capture(1);
    next.total = 1000;
    next.rows[1].rss = None;
    next.rows[3].rss = Some(100);
    s.apply((0, Ok(next)));
    assert_eq!(s.order, [0, 3, 2, 1]);
    s.sort(MemoryPercent);
    s.select_metric("Memory", &mut tx);
    assert_eq!(s.order, [2, 0, 3, 1]);
    s.toggle_column(Parent);
    s.sort(Parent);
    s.toggle_column(Parent);
    assert!(s.column == Memory && s.descending);
    s.select_metric("CPU", &mut tx);
    assert!(s.column == Cpu && s.descending);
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
fn process_metrics_sort_raw_values_with_pid_ties_and_missing_last() {
    let mut s = state();
    let rows = &mut s.capture.as_mut().unwrap().rows;
    for (r, n) in rows[1..].iter_mut().zip([0, 1, 1]) {
        r.cpu_time = Some(n);
        r.threads = Some(n as u32);
        r.disk = Some((1 - n, n));
        r.disk_rates = Some((n as f64 / 10.0, 1.0 - n as f64));
    }
    let mut tx = Tx::default();
    for column in [
        CpuTime,
        Threads,
        ReadRate,
        BytesRead,
        WriteRate,
        BytesWritten,
    ] {
        if column == ReadRate {
            s.select_metric("Storage", &mut tx);
        } else {
            s.sort(column);
        }
        let (low, high) = if matches!(column, WriteRate | BytesRead) {
            ([2, 3, 1, 0], [1, 2, 3, 0])
        } else {
            ([1, 2, 3, 0], [2, 3, 1, 0])
        };
        assert_eq!(s.order, high);
        s.sort(column);
        s.select_metric(s.metric, &mut tx);
        assert_eq!(s.order, low);
    }
}

#[test]
fn search_literal_name_or_exact_pid() {
    let mut s = state();
    for (query, expected) in [
        ("  cAFÉ ", Some(2)),
        ("uDi", Some(0)),
        ("ORBIT", Some(1)),
        ("Notes!", None),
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
fn selection_groups_actions_and_labels_the_path() {
    for (width, font) in [(1160., 15), (1040., 15), (720., 15), (720., 20)] {
        let mut s = state();
        s.font_size = font;
        s.select(Some((322, Some(123))));
        s.paths.insert((322, 123), "/Example/Café".into());
        let c = s.capture.as_mut().unwrap();
        c.cpu = Some(100.);
        c.overview.gpu.usage = Some(100.);
        let mut rt = rune::Runtime::new(s, window, (width, 740.), rune::Env::new(true, 1.));
        rt.frame(0.);
        let elements = rt.elements();
        let rect = |name| {
            elements
                .iter()
                .rev()
                .find(|e| e.text.as_deref() == Some(name))
                .unwrap()
                .rect
        };
        let [x, y, w, _] = rect("Café");
        let [pin, top, ..] = rect("Pin to top");
        if width >= 816. {
            assert!((top - y).abs() < 1. && (pin - x - w).abs() < 30.);
        } else {
            assert!(top > y && pin - x < 12.);
        }
        let [left, row, label, _] = rect("Full path");
        let [path, baseline, ..] = rect("/Example/Café");
        assert_eq!((left, row), (x, baseline));
        assert!(path > left + label);
        let [gpu, _, title, _] = rect("GPU");
        let gap = rect("100.0%")[0] - (gpu + title);
        assert!(gap >= 4., "width={width}, font={font}, gap={gap}");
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
fn both_pin_groups_follow_the_column_order() {
    let mut s = state();
    s.toggle_pin((320, 123));
    s.toggle_pin((323, 123));
    assert_eq!(s.order, [3, 0, 2, 1]);
    s.sort(Cpu);
    assert_eq!(s.order, [3, 0, 1, 2]);
    s.query.replace_text("o");
    s.reorder();
    assert_eq!(s.order, [3, 0, 1]);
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
    assert_eq!(s.columns().count(), 8);
    s.toggle_column(Parent);
    s.toggle_column(Path);
    assert_eq!(s.columns().count(), 10);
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
