use super::*;
use crate::primitives::*;
use crate::reactive::*;

#[test]
fn dragging_again_during_overscroll_continues_from_the_band() {
    let _root = crate::reactive::RootScope::new();
    let scroll = NodeRef::new();
    let document = build_node(move || {
        view! {
            <List spacing=0.0>
                <ListItem grow=1.0>
                    <styled::Scroll @node_ref=&scroll>
                        <Frame @test_id="first" />
                        <ForEach value={indices(40)}>|_: usize|
                            <Frame padding={Sides::symmetric(0.0, 20.0)}>
                                <Frame />
                            </Frame>
                        </ForEach>
                    </styled::Scroll>
                </ListItem>
            </List>
        }
    });
    let scroll = scroll.get();
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let x = harness.rect(scroll).center().x;

    harness.touch(TouchPhase::Start, pos2(x, 20.0));
    harness.touch(TouchPhase::Move, pos2(x, 220.0));
    harness.touch(TouchPhase::End, pos2(x, 220.0));
    let released = banded(&harness, scroll);
    assert!(released < 0.0);

    harness.touch(TouchPhase::Start, pos2(x, 100.0));
    let grabbed = banded(&harness, scroll);
    assert!(grabbed < 0.0);
    harness.touch(TouchPhase::Move, pos2(x, 120.0));
    let dragged = banded(&harness, scroll);

    assert!(dragged < grabbed);
    assert_eq!(harness.document().scroll_offset(scroll), 0.0);
}
