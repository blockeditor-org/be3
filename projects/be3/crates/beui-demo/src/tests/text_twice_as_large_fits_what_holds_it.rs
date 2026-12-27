use super::*;

#[test]
fn text_twice_as_large_fits_what_holds_it() {
    let mut test = alone(Vec2::new(900.0, 1100.0), Page::Pickers);
    test.context().preferences().set_layer(
        beui::PreferenceSource::System,
        beui::PreferenceLayer {
            text_scale: Some(beui::TextScale::new(2.0)),
            ..beui::PreferenceLayer::EMPTY
        },
    );
    test.settle();
    test.snapshot("pickers_large_text");
}
