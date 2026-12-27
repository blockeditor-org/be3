use super::*;
use crate::primitives::*;
use crate::reactive::*;

/// A text known by a test id has a node whatever it says, so its going empty is told by that node.
#[test]
fn a_text_that_becomes_empty_is_told_so() {
    let _root = crate::reactive::RootScope::new();
    let said = create_signal("1 match".to_owned());
    let document = build_node(move || {
        view! {
            <Text @test_id="matches">{said}</Text>
        }
    });
    let mut harness = Harness::new(document);
    let mut dump = beui_core::program::accessibility_dump::AccessibilityDump::new();
    let mut shown = |harness: &mut Harness| {
        let output = harness.frame(Vec::new());
        dump.update(output.accessibility_tree("Test", VIEWPORT));
        dump.rendered().text().contains("1 match")
    };
    assert!(shown(&mut harness));
    said.set(String::new());
    assert!(!shown(&mut harness));
    said.set("1 match".to_owned());
    assert!(shown(&mut harness));
}
