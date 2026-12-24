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
            .child(small(name, if active { p.accent } else { p.secondary }))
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
    pub(super) selected: u32,
    pub(super) hover: u32,
    pub(super) ram: u32,
    pub(super) running: u32,
    pub(super) warning: u32,
    pub(super) high: u32,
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
    selected: 0x303f5c,
    hover: 0x292f42,
    ram: 0xb4befe,
    running: 0xa6e3a1,
    warning: 0xf9e2af,
    high: 0xfab387,
    critical: 0xf38ba8,
};

const WHEAT: Palette = Palette {
    window: 0xf9efc8,
    surface: 0xfffbee,
    alternate: 0xfcf5dc,
    elevated: 0xf6e8b6,
    header: 0xf4e5ac,
    border: 0xd8c99a,
    outline: 0x887451,
    text: 0x302a21,
    secondary: 0x4c4233,
    muted: 0x65583f,
    accent: 0x9b400e,
    selected: 0xffdeb0,
    hover: 0xfbecc2,
    ram: 0x6e5727,
    running: 0x465b34,
    warning: 0x795508,
    high: 0xa43a0d,
    critical: 0x982c23,
};

const GRAPHITE: Palette = Palette {
    window: 0x121416,
    surface: 0x171a1d,
    alternate: 0x1b1e21,
    elevated: 0x25292f,
    header: 0x202328,
    border: 0x353a42,
    outline: 0x858e9d,
    text: 0xe6e8ec,
    secondary: 0xc4cad3,
    muted: 0xacb4c0,
    accent: 0xdbcfa7,
    selected: 0x373630,
    hover: 0x282c32,
    ram: 0xbbc1cb,
    running: 0xc7d4ca,
    warning: 0xd9cfb4,
    high: 0xe4c5a6,
    critical: 0xf6baba,
};

const PAPER: Palette = Palette {
    window: 0xfafaf9,
    surface: 0xffffff,
    alternate: 0xf7f7f6,
    elevated: 0xececed,
    header: 0xf1f2f3,
    border: 0xcfd3db,
    outline: 0x767c88,
    text: 0x16171b,
    secondary: 0x363a43,
    muted: 0x505664,
    accent: 0x514526,
    selected: 0xfef5cc,
    hover: 0xedeeef,
    ram: 0x494d56,
    running: 0x344f45,
    warning: 0x6a5217,
    high: 0x80411d,
    critical: 0x862c39,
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
                    p.high,
                    p.critical,
                    p.warning,
                    p.running,
                    p.ram,
                ] {
                    assert!(contrast(fg, bg) >= 4.5, "{fg:x} on {bg:x}");
                }
            }
            for fg in [p.accent, p.ram, p.warning, p.high, p.critical] {
                assert!(contrast(fg, p.border) >= 3.0);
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
