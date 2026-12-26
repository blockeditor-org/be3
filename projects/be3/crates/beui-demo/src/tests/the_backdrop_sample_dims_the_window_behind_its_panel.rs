use super::*;

#[test]
fn the_backdrop_sample_dims_the_window_behind_its_panel() {
    let mut test = demo(WIDE);
    open(&mut test, Page::Layering);
    reveal(&mut test, "demo.backdrop.trigger");

    test.click("demo.backdrop.trigger");
    test.frame(Vec::new());
    assert!(
        test.shown("demo.backdrop.panel"),
        "the button opens the panel, centred over a dimmed window"
    );
    test.snapshot("backdrop_sample_opened");

    let panel = test.rect_of("demo.backdrop.panel");
    test.click(panel.left_top() - beui::vec2(20.0, 20.0));
    test.frame(Vec::new());
    assert!(
        !test.shown("demo.backdrop.panel"),
        "a click on the backdrop dismisses it"
    );
}
