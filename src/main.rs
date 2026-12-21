use rune::{AppSpec, col, text, tok};

fn main() {
    rune::run(AppSpec::new(
        "topppp",
        (480.0, 320.0),
        || (),
        |_, _| {
            let theme = tok::theme(true);
            col()
                .w_full()
                .h_full()
                .center()
                .fill(theme.bg)
                .child(text("topppp").color(theme.text))
        },
    ));
}
