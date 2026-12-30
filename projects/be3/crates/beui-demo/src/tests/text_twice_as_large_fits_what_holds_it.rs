use super::*;

#[test]
fn text_twice_as_large_fits_what_holds_it() {
    let mut docks = demo(WIDE);
    open(&mut docks, Page::DockBars);
    for (mut test, name) in [
        (
            alone(Vec2::new(900.0, 1100.0), Page::Pickers),
            "pickers_large_text",
        ),
        (docks, "docks_large_text"),
    ] {
        test.context().preferences().set_layer(
            beui::PreferenceSource::System,
            beui::PreferenceLayer {
                system_text: Some(beui::TextScale::new(2.0)),
                ..beui::PreferenceLayer::EMPTY
            },
        );
        test.settle();
        test.snapshot(name);
    }
}
