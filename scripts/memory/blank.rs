use rune::{App, AppSpec};

fn main() {
    App::new(AppSpec {
        families: (".SF NS", "ui-monospace"),
        min_size: Some((720., 360.)),
        ..AppSpec::new(
            "rtipp",
            (1160., 740.),
            || (),
            |_, _| rune::col().w_full().h_full(),
        )
    })
    .color_scheme(rune::ColorScheme::Dark)
    .titlebar(rune::Titlebar::new(48.))
    .tab_visits_controls(true)
    .run();
}
