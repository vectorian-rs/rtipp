use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Theme {
    Midnight,
    Wheat,
    Graphite,
    Paper,
    System,
}

use Theme::*;

const OPTIONS: [(Theme, &str); 5] = [
    (Midnight, "Midnight"),
    (Wheat, "Wheat"),
    (Graphite, "Graphite"),
    (Paper, "Paper"),
    (System, "System"),
];

impl Theme {
    pub(super) fn palette(self, system_dark: bool) -> &'static Palette {
        match self {
            Midnight => &MIDNIGHT,
            Wheat => &WHEAT,
            Graphite => &GRAPHITE,
            Paper => &PAPER,
            System if system_dark => &MIDNIGHT,
            System => &WHEAT,
        }
    }
}

impl State {
    fn set_theme(&mut self, theme: Theme, tx: &mut Tx) {
        self.theme = theme;
        tx.set_color_scheme(match theme {
            Midnight | Graphite => ColorScheme::Dark,
            Wheat | Paper => ColorScheme::Light,
            System => ColorScheme::System,
        });
    }

    pub(super) fn cycle_theme(&mut self, tx: &mut Tx) {
        let index = OPTIONS
            .iter()
            .position(|&(theme, _)| theme == self.theme)
            .unwrap();
        self.set_theme(OPTIONS[(index + 1) % OPTIONS.len()].0, tx);
    }
}

pub(super) fn switcher(p: &Palette, current: Theme, compact: bool) -> El {
    let mut group = row()
        .h(30.0)
        .center_y()
        .px(2.0)
        .radius(7.0)
        .fill(Color::srgb(p.window));
    for (theme, name) in OPTIONS {
        let active = theme == current;
        if compact && !active {
            continue;
        }
        if compact {
            return row()
                .key("cycle-theme")
                .role("button")
                .focusable(true)
                .label(format!("{name} theme. Cycle appearance, Command T"))
                .center()
                .h(30.0)
                .w(132.0)
                .radius(7.0)
                .fill(Color::srgb(p.elevated))
                .hover(Color::srgb(p.hover))
                .child(small(format!("Theme: {name} ↻"), p.accent))
                .on_press(State::cycle_theme);
        }
        let mut button = row()
            .key(name)
            .role("button")
            .focusable(true)
            .label(format!("{name} theme"))
            .a11y_selected(active)
            .h(26.0)
            .px(7.0)
            .center()
            .radius(5.0)
            .child(small(
                name,
                if active {
                    p.selection_edge
                } else {
                    p.secondary
                },
            ))
            .on_press(move |s: &mut State, tx: &mut Tx| s.set_theme(theme, tx));
        button = if active {
            button.fill(Color::srgb(p.selected))
        } else {
            button.hover(Color::srgb(p.hover))
        };
        group = group.child(button);
    }
    group
}

pub(super) struct Palette {
    pub(super) window: u32,
    pub(super) surface: u32,
    pub(super) alternate: u32,
    pub(super) elevated: u32,
    pub(super) header: u32,
    pub(super) border: u32,
    pub(super) outline: u32,
    pub(super) text: u32,
    pub(super) secondary: u32,
    pub(super) muted: u32,
    pub(super) accent: u32,
    pub(super) performance: u32,
    pub(super) efficiency: u32,
    pub(super) receive: u32,
    pub(super) send: u32,
    pub(super) selected: u32,
    pub(super) selection_edge: u32,
    pub(super) hover: u32,
    pub(super) ok: u32,
    pub(super) warning: u32,
    pub(super) critical: u32,
}

pub(super) const MIDNIGHT: Palette = Palette {
    window: 0x171822,
    surface: 0x1e202c,
    alternate: 0x222431,
    elevated: 0x292c3b,
    header: 0x252836,
    border: 0x383c50,
    outline: 0x79849e,
    text: 0xe2e6f3,
    secondary: 0xb8bfd6,
    muted: 0xacb6cf,
    accent: 0x89b4fa,
    performance: 0x92beff,
    efficiency: 0x83dcba,
    receive: 0x79d9ff,
    send: 0xe1b4ff,
    selected: 0x303f5c,
    selection_edge: 0xb6cce5,
    hover: 0x292f42,
    ok: 0xa6e3a1,
    warning: 0xfab387,
    critical: 0xf0a8ad,
};

const WHEAT: Palette = Palette {
    window: 0xf9f2d9,
    surface: 0xfffcf4,
    alternate: 0xfbf6e8,
    elevated: 0xf5ebce,
    header: 0xf3e8c6,
    border: 0xdbd0b1,
    outline: 0x887451,
    text: 0x302a21,
    secondary: 0x4c4233,
    muted: 0x65583f,
    accent: 0x824a2b,
    performance: 0x275895,
    efficiency: 0x17604a,
    receive: 0x095580,
    send: 0x763788,
    selected: 0xf6e1c5,
    selection_edge: 0x796032,
    hover: 0xf8efd9,
    ok: 0x506047,
    warning: 0x89502b,
    critical: 0x873e38,
};

const GRAPHITE: Palette = Palette {
    window: 0x2c2d2f,
    surface: 0x343537,
    alternate: 0x393a3c,
    elevated: 0x424345,
    header: 0x3e3f41,
    border: 0x525457,
    outline: 0xa0a5ae,
    text: 0xf1f2f3,
    secondary: 0xd5d8de,
    muted: 0xc3c7ce,
    accent: 0xdbcfa7,
    performance: MIDNIGHT.performance,
    efficiency: MIDNIGHT.efficiency,
    receive: MIDNIGHT.receive,
    send: MIDNIGHT.send,
    selected: 0x414b56,
    selection_edge: MIDNIGHT.selection_edge,
    hover: 0x404246,
    ok: MIDNIGHT.ok,
    warning: MIDNIGHT.warning,
    critical: MIDNIGHT.critical,
};

const PAPER: Palette = Palette {
    window: 0xfffdf7,
    surface: 0xffffff,
    alternate: 0xfcfbf6,
    elevated: 0xf2f1e9,
    header: 0xf6f5ee,
    border: 0xd8d6ca,
    outline: 0x79786e,
    text: 0x20231f,
    secondary: 0x41463f,
    muted: 0x565c55,
    accent: 0x326459,
    performance: WHEAT.performance,
    efficiency: WHEAT.efficiency,
    receive: WHEAT.receive,
    send: WHEAT.send,
    selected: 0xfff2b9,
    selection_edge: WHEAT.selection_edge,
    hover: 0xeeefe9,
    ok: WHEAT.ok,
    warning: WHEAT.warning,
    critical: WHEAT.critical,
};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn palette_contrast() {
        let light = |color| Color::srgb(color).luminance() + 0.05;
        let contrast = |a, b| light(a).max(light(b)) / light(a).min(light(b));
        for p in [&MIDNIGHT, &WHEAT, &GRAPHITE, &PAPER] {
            for bg in [
                p.window,
                p.surface,
                p.alternate,
                p.header,
                p.elevated,
                p.hover,
                p.selected,
            ] {
                for fg in [
                    p.text,
                    p.secondary,
                    p.muted,
                    p.accent,
                    p.performance,
                    p.efficiency,
                    p.receive,
                    p.send,
                    p.selection_edge,
                    p.ok,
                    p.warning,
                    p.critical,
                ] {
                    assert!(contrast(fg, bg) >= 4.5, "{fg:x} on {bg:x}");
                }
            }
            for fg in [p.ok, p.warning, p.critical] {
                assert!(contrast(fg, p.border) >= 3.0);
            }
            for bg in [p.surface, p.header, p.selected] {
                assert!(contrast(p.selection_edge, bg) >= 3.0);
            }
            assert!(contrast(p.outline, p.hover) >= 3.0);
        }
    }

    #[test]
    fn theme_cycles_and_system_tracks_appearance() {
        let mut s = State::new();
        let mut tx = Tx::default();
        let key = KeyEvent {
            key: Key::Command('t'),
            mods: Default::default(),
        };
        assert_eq!(s.theme, Midnight);
        for theme in [Wheat, Graphite, Paper, System, Midnight] {
            assert!(shortcut(&mut s, &key, &mut tx));
            assert_eq!(s.theme, theme);
            let light = theme.palette(false).window;
            let dark = theme.palette(true).window;
            if theme == System {
                assert_eq!((light, dark), (WHEAT.window, MIDNIGHT.window));
            } else {
                assert_eq!(light, dark);
            }
        }
    }
}
