use be_sdk_beui::beui::{Input, NodeId, PointerButton};
use be_sdk_beui::{BlockInfo, BlockParent, BlockQuery};

use super::*;

fn says(test: &Harness, words: &str) -> bool {
    let document = test.document();
    let mut left: Vec<NodeId> = document.root().into_iter().collect();
    while let Some(node) = left.pop() {
        if (document.node_detail(node)).is_some_and(|detail| detail.contains(words)) {
            return true;
        }
        left.extend(document.children(node));
    }
    false
}

/// The stage keeps one place for the slide shown: from the first frame a slide has not answered yet
/// it is loading, neither missing nor the last one.
#[test]
fn changing_slides_never_says_that_a_slide_is_missing() {
    let (mut test, editor) = editor(3);
    let ids = slide_ids(&test);
    let deck = editor.block_id();
    let slides: Vec<BlockInfo> = test
        .content::<PresentationContent>(None)
        .root()
        .slides
        .iter()
        .filter_map(|slide| slide.block.map(Uuid::from))
        .map(|slide| BlockInfo::new(slide, Uuid::from_u128(0x0c), BlockParent::Block(deck)))
        .collect();
    editor
        .host()
        .set_blocks(BlockQuery::References(deck), slides);
    test.run();
    test.available_children();
    test.run();
    assert!(test.document().find_test_id("editor.loading").is_none());

    let tile = test.rect_of(&format!("presentation.slide.{}", ids[2]));
    let pos = tile.center();
    let mut changed = false;
    let pressed = |pressed| Input::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
    };
    let inputs = [
        vec![Input::PointerMoved(pos)],
        vec![pressed(true)],
        vec![pressed(false)],
    ];
    for (at, events) in inputs.into_iter().chain(vec![Vec::new(); 5]).enumerate() {
        test.step(events);
        assert!(
            !says(&test, "This slide's block could not be found"),
            "frame {at}"
        );
        if !changed && detail(&test, "presentation.position") == "Slide 3 of 3" {
            changed = true;
            assert!(test.document().find_test_id("editor.loading").is_some());
        }
    }
    assert!(changed, "the slide changed");
    test.available_children();
    test.run();
    assert!(test.document().find_test_id("editor.loading").is_none());
}
