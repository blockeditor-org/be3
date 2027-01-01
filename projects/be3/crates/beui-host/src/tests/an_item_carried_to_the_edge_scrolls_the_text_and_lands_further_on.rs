use super::*;

#[test]
fn an_item_carried_to_the_edge_scrolls_the_text_and_lands_further_on() {
    let _root = crate::reactive::RootScope::new();
    let mut text = TouchedText::new(&"- item\n".repeat(60).replacen("item", "first", 1));
    let first = text.marker(0);
    let edge = pos2(first.x, 295.0);
    text.hold(first);
    text.harness
        .touch(TouchPhase::Move, first + vec2(0.0, 20.0));
    text.harness.touch(TouchPhase::Move, edge);
    for _ in 0..60 {
        text.harness.advance(Duration::from_millis(16));
        text.harness.frame(Vec::new());
    }
    text.harness.touch(TouchPhase::End, edge);
    text.harness.frame(Vec::new());
    let words = text.text();
    let landed = words.lines().position(|line| line == "- first");
    assert!(
        landed.is_some_and(|line| line > 15),
        "past the lines that showed: {landed:?}"
    );
}
