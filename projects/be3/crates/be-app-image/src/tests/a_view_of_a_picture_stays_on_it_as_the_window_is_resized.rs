use super::*;
use be_sdk_beui::beui::Vec2;

#[test]
fn a_view_of_a_picture_stays_on_it_as_the_window_is_resized() {
    let mut editor = editor(png(8, 4));
    editor.set_size(Vec2::new(900.0, 700.0));
    // Where the middle of the window is on the picture, and how large the picture is.
    let looked = |editor: &BeuiTest<ImageRoot>| {
        let picture = editor.rect_of("image.picture");
        let middle = editor.rect_of("image.stage").center();
        ((middle - picture.min) / picture.width(), picture.width())
    };
    editor.scroll("image.picture", Vec2::new(-60.0, -40.0));
    editor.zoom("image.picture", 1.5);
    let before = looked(&editor);

    editor.set_size(Vec2::new(700.0, 900.0));
    let after = looked(&editor);
    assert!(
        (after.0 - before.0).length() < 0.001 && (after.1 - before.1).abs() < 0.1,
        "{before:?} to {after:?}"
    );
}
