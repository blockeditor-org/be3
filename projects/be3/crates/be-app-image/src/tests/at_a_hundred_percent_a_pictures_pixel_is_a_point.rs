use super::*;
use be_sdk_beui::beui::Vec2;

/// How large it was made to show stays as the picture turns out to have more pixels.
#[test]
fn at_a_hundred_percent_a_pictures_pixel_is_a_point() {
    let mut editor = editor(png(1200, 600));
    let shown = |editor: &BeuiTest<ImageRoot>| editor.rect_of("image.picture").size();
    editor.run_action("editor.zoom-reset");
    editor.settle();
    let size = Vec2::new(1200.0, 600.0);
    assert!(
        (shown(&editor) - size).length() < 0.5,
        "{:?}",
        shown(&editor)
    );

    editor.hold(None, ImageFile::from_file("larger.png", png(2400, 1200)));
    editor.run();
    assert!(
        (shown(&editor) - size).length() < 0.5,
        "{:?}",
        shown(&editor)
    );
    editor.run_action("editor.zoom-reset");
    editor.settle();
    assert!(
        (shown(&editor) - size * 2.0).length() < 0.5,
        "{:?}",
        shown(&editor)
    );
}
