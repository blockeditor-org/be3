use super::*;

#[test]
fn zooming_stops_the_view_following_its_fit_until_fit_is_pressed() {
    let mut test = editor();
    assert_eq!(test.label("editor.zoom"), "65%");

    test.click("editor.zoom_in");
    test.settle();
    assert_eq!(test.label("editor.zoom"), "82%");

    test.set_size(Vec2::new(1400.0, 900.0));
    assert_eq!(
        test.label("editor.zoom"),
        "82%",
        "a view the person moved stays where they put it when the window grows"
    );

    test.click("editor.zoom_fit");
    test.settle();
    assert_eq!(test.label("editor.zoom"), "100%");
    let origin = test.rect_of("pan_zoom.card.0").min;
    let expected = clear(&test).center() - Vec2::new(440.0, 290.0);
    assert!(
        (origin - expected).length() < 1.0,
        "Fit puts the world back in the middle, the origin card at {origin:?} rather than {expected:?}"
    );
}
