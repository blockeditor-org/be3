use super::*;

#[test]
fn a_texts_menu_comes_back_with_the_text_it_is_over() {
    let _root = crate::reactive::RootScope::new();
    let mut text = TouchedText::new(&"Hello there\n".repeat(60));
    let caret = text.at(5, 0.0);
    text.tap(caret);
    text.tap(caret);
    assert!(text.paste().is_some());
    let scroll = |text: &mut TouchedText, by: f32| {
        let middle = crate::native::testing::Target::point(pos2(200.0, 150.0));
        text.harness.scroll(middle, vec2(0.0, by));
        text.harness.settle();
        text.harness.advance(Duration::from_secs(1));
        text.harness.settle();
    };
    scroll(&mut text, 4000.0);
    assert_eq!(text.paste(), None, "its caret is out of sight");
    scroll(&mut text, -4000.0);
    assert!(text.paste().is_some());
}
