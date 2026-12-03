use super::*;
use crate::styled::Scroll as StyledScroll;
use crate::reactive::*;

#[test]
fn a_wheel_over_a_scrolls_bar_scrolls_it() {
    let _root = crate::reactive::RootScope::new();
    let scroll = NodeRef::new();
    let document = build_node(move || {
        view! {
            <List spacing=0.0>
                <ListItem grow=1.0>
                    <StyledScroll @node_ref=&scroll>
                        <Frame height=2000.0 />
                    </StyledScroll>
                </ListItem>
            </List>
        }
    });
    let scroll = scroll.get();
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let rect = harness.rect(scroll);
    let edge = pos2(rect.right() - 3.0, rect.center().y);

    harness.scroll_at(edge, vec2(0.0, -40.0), Modifiers::NONE);
    harness.frame(Vec::new());
    assert_eq!(harness.document().scroll_offset(scroll), 40.0);
    harness.scroll_at(edge, vec2(0.0, -40.0), Modifiers::NONE);
    harness.frame(Vec::new());
    assert_eq!(
        harness.document().scroll_offset(scroll),
        80.0,
        "the bar the first wheel showed under the pointer hands the next to its scroll"
    );
}
