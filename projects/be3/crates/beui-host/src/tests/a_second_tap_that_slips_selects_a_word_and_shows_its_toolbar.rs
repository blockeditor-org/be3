use super::*;
use crate::primitives::Text;
use crate::reactive::*;
use crate::styled::*;

#[test]
fn a_second_tap_that_slips_selects_a_word_and_shows_its_toolbar() {
    let _root = crate::reactive::RootScope::new();
    let (text, region) = (NodeRef::new(), NodeRef::new());
    let document = build_node(move || {
        view! {
            <SelectableText @node_ref=&region>
                <Text @node_ref=&text>"hello world"</Text>
            </SelectableText>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let (rect, region) = (harness.rect(text.get()), region.get());
    let word = pos2(rect.left() + 4.0, rect.center().y);
    harness.touch(TouchPhase::Start, word);
    harness.touch(TouchPhase::End, word);
    harness.touch(TouchPhase::Start, word);
    let slipped = word + vec2(4.0, 14.0);
    harness.touch(TouchPhase::Move, slipped);
    harness.touch(TouchPhase::End, slipped);
    harness.frame(Vec::new());
    assert_eq!(selected_text(&mut harness, region), "hello");
    let document = harness.document();
    let menu = document.api::<unstyled::ContextMenuApi>(region);
    assert!(menu.toolbar(document).is_some());
}
