use super::*;

#[test]
fn a_texts_menu_is_away_while_the_text_scrolls() {
    let _root = crate::reactive::RootScope::new();
    let mut text = TouchedText::new(&"Hello there\n".repeat(60));
    let caret = text.at(5, 0.0);
    text.tap(caret);
    text.tap(caret);
    let paste = |text: &TouchedText| {
        let paste = find_text(text.harness.document(), text.root, "Paste", Match::Exact);
        paste.map(|paste| text.harness.rect(paste))
    };
    let before = paste(&text).expect("the menu is open");

    let from = text.at(9, 200.0);
    text.harness.touch(TouchPhase::Start, from);
    text.harness.touch(TouchPhase::Move, from - vec2(0.0, 20.0));
    text.harness.touch(TouchPhase::Move, from - vec2(0.0, 40.0));
    for further in [50.0, 60.0, 70.0] {
        text.harness.advance(Duration::from_millis(200));
        text.harness
            .touch(TouchPhase::Move, from - vec2(0.0, further));
        text.harness.frame(Vec::new());
        assert_eq!(paste(&text), None, "as long as it moves");
    }
    text.harness.touch(TouchPhase::End, from - vec2(0.0, 70.0));
    text.harness.settle();
    text.harness.advance(Duration::from_secs(1));
    text.harness.settle();
    let after = paste(&text).expect("it comes back at rest");
    assert!(
        after.top() < before.top() - 10.0,
        "{after:?} follows {before:?}"
    );
    text.harness.advance(Duration::from_secs(5));
    assert_eq!(text.handles().len(), 0, "the scroll keeps no handle");
}
