use super::*;

#[test]
fn a_picture_not_measured_yet_takes_the_size_it_says() {
    let (mut editor, _) = linking(linked(ImageContent::CONTENT_TYPE, "Red.png"));
    editor.run();
    let before = shown_block(&editor).expect("the picture is placed");
    editor.report_child(before.child, |status| {
        status.state.intrinsic = Some(Vec2::new(300.0, 200.0));
    });
    editor.run();
    let after = shown_block(&editor).expect("it stays");
    assert_eq!(after.child, before.child);
    assert_eq!(after.rect.size(), Vec2::new(300.0, 200.0));
}
